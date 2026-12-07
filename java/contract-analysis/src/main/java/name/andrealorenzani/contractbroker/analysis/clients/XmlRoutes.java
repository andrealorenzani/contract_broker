// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Annotations;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Location;
import name.andrealorenzani.contractbroker.core.model.Param;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.stream.Stream;
import javax.xml.XMLConstants;
import javax.xml.parsers.ParserConfigurationException;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.LdcInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.Locator;
import org.xml.sax.SAXException;
import org.xml.sax.helpers.DefaultHandler;

/**
 * Apache Camel routes written in XML or in YAML: the HTTP endpoints of {@code to} and {@code toD}
 * and the {@code rest} verbs. XML is read with a hardened parser (no DOCTYPE, no external entity,
 * no XInclude), YAML as a plain tree (see {@link YamlRoutes}), both with a size limit; a file that
 * cannot be read gives a warning and no calls.
 */
final class XmlRoutes {
  static final String NAMESPACE = "http://camel.apache.org/schema/spring";

  /** Larger files are not read. */
  static final int MAX_BYTES = 1024 * 1024;

  /** How much of a large file is looked at to tell whether it is a Camel file. */
  private static final int PEEK_BYTES = 64 * 1024;

  private static final String LIBRARY = "camel";
  private static final String CAMEL = "org/apache/camel/";
  private static final String IMPORT_RESOURCE =
      "org/springframework/context/annotation/ImportResource";
  private static final Set<String> VERBS = Set.of("get", "post", "put", "delete", "patch", "head");
  private static final Set<String> ENDPOINT_STEPS = Set.of("to", "toD", "wireTap");
  private static final Set<String> BODY_STEPS = Set.of("setBody", "transform", "marshal");
  private static final Set<String> DYNAMIC_HEADERS =
      Set.of("CamelHttpUri", "CamelHttpPath", "CamelHttpQuery");

  /** The calls, the unresolved calls and the REST operations of all the route files. */
  record Result(List<Call> calls, List<Unresolved> unresolved, List<RestOperation> rest) {}

  /** One XML element: the local name, the attributes without a namespace, children and line. */
  static final class Node {
    final String namespace;
    final String name;
    final Map<String, String> attributes = new LinkedHashMap<>();
    final List<Node> children = new ArrayList<>();
    final int line;
    final StringBuilder text = new StringBuilder();

    Node(String namespace, String name, int line) {
      this.namespace = namespace;
      this.name = name;
      this.line = line;
    }

    boolean camel(String... names) {
      return NAMESPACE.equals(namespace) && List.of(names).contains(name);
    }

    String attribute(String name) {
      return attributes.get(name);
    }
  }

  private final Engine engine;
  private final List<String> warnings;
  private final List<Call> calls = new ArrayList<>();
  private final List<Unresolved> unresolved = new ArrayList<>();
  private final List<RestOperation> rest = new ArrayList<>();

  private XmlRoutes(Engine engine, List<String> warnings) {
    this.engine = engine;
    this.warnings = warnings;
  }

  /** Reads the route files of the output directories. */
  static Result analyse(Engine engine, List<String> warnings) {
    XmlRoutes routes = new XmlRoutes(engine, warnings);
    routes.readAll(engine.classes().directories());
    return new Result(routes.calls, routes.unresolved, routes.rest);
  }

  private void readAll(List<Path> roots) {
    Map<String, Node> routeFiles = new TreeMap<>();
    for (Path root : roots) {
      List<Path> files;
      try (Stream<Path> walk = Files.walk(root)) {
        files =
            walk.filter(p -> isXml(p) || YamlRoutes.isYaml(p))
                .filter(Files::isRegularFile)
                .sorted()
                .toList();
      } catch (IOException e) {
        warnings.add("cannot list the route files: " + e.getMessage());
        continue;
      }
      for (Path file : files) {
        String resource = root.relativize(file).toString().replace('\\', '/');
        Optional<Node> parsed =
            isXml(file) ? parse(file, resource) : YamlRoutes.parse(file, resource, warnings);
        parsed.ifPresent(node -> routeFiles.put(resource, node));
      }
    }
    if (routeFiles.isEmpty()) {
      return;
    }
    Map<String, List<ClassNode>> links = links(routeFiles.keySet());
    routeFiles.forEach((resource, node) -> read(resource, node, links.getOrDefault(resource, List.of())));
  }

  private static boolean isXml(Path file) {
    return file.toString().endsWith(".xml");
  }

  /** The tree of a route file, or empty when the file is not one or cannot be read. */
  private Optional<Node> parse(Path file, String resource) {
    byte[] bytes;
    try {
      long size = Files.size(file);
      try (InputStream stream = Files.newInputStream(file)) {
        bytes = stream.readNBytes((int) Math.min(size, MAX_BYTES + 1L));
      }
    } catch (IOException e) {
      warnings.add("cannot read " + resource + ": " + e.getMessage());
      return Optional.empty();
    }
    String peek = new String(bytes, 0, Math.min(bytes.length, PEEK_BYTES), StandardCharsets.ISO_8859_1);
    if (!peek.contains(NAMESPACE)) {
      return Optional.empty();
    }
    if (bytes.length > MAX_BYTES) {
      warnings.add("skipped, too large: " + resource);
      return Optional.empty();
    }
    try {
      Node root = build(bytes);
      return hasRouteElement(root) ? Optional.of(root) : Optional.empty();
    } catch (SAXException | IOException | ParserConfigurationException e) {
      warnings.add("cannot read the Camel routes of " + resource + ": " + e.getMessage());
      return Optional.empty();
    }
  }

  private static boolean hasRouteElement(Node node) {
    if (node.camel("route", "routes", "routeContext", "camelContext", "rest", "rests")) {
      return true;
    }
    return node.children.stream().anyMatch(XmlRoutes::hasRouteElement);
  }

  /** The tree of a document; DOCTYPE, external entities and XInclude are refused. */
  static Node build(byte[] bytes) throws SAXException, IOException, ParserConfigurationException {
    SAXParserFactory factory = SAXParserFactory.newInstance();
    factory.setNamespaceAware(true);
    factory.setXIncludeAware(false);
    factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
    factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
    factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
    factory.setFeature(
        "http://apache.org/xml/features/nonvalidating/load-external-dtd", false);
    SAXParser parser = factory.newSAXParser();
    Builder builder = new Builder();
    parser.parse(new InputSource(new java.io.ByteArrayInputStream(bytes)), builder);
    return builder.root;
  }

  /** Builds the tree and keeps the line of each element. */
  private static final class Builder extends DefaultHandler {
    private final java.util.ArrayDeque<Node> open = new java.util.ArrayDeque<>();
    private Locator locator;
    Node root;

    @Override
    public void setDocumentLocator(Locator locator) {
      this.locator = locator;
    }

    @Override
    public void startElement(String uri, String local, String qName, Attributes attributes) {
      Node node =
          new Node(
              uri == null ? "" : uri,
              local.isEmpty() ? qName : local,
              locator == null ? 0 : locator.getLineNumber());
      for (int i = 0; i < attributes.getLength(); i++) {
        if (attributes.getURI(i).isEmpty()) {
          node.attributes.put(attributes.getLocalName(i), attributes.getValue(i));
        }
      }
      if (open.isEmpty()) {
        root = node;
      } else {
        open.peek().children.add(node);
      }
      open.push(node);
    }

    @Override
    public void characters(char[] chars, int start, int length) {
      if (!open.isEmpty() && open.peek().text.length() < 1024) {
        open.peek().text.append(chars, start, length);
      }
    }

    @Override
    public void endElement(String uri, String local, String qName) {
      open.pop();
    }
  }

  // Which class loads which file.

  /** The project classes that load each route file, by the path of the file. */
  private Map<String, List<ClassNode>> links(Set<String> resources) {
    Map<String, List<ClassNode>> links = new LinkedHashMap<>();
    for (ClassNode node : engine.classes().project()) {
      Set<String> linked = new LinkedHashSet<>();
      Annotations.find(Annotations.of(node), IMPORT_RESOURCE)
          .ifPresent(
              a -> {
                collect(Annotations.strings(a, "locations"), resources, linked);
                collect(Annotations.strings(a, "value"), resources, linked);
              });
      if (usesCamel(node)) {
        collect(constants(node), resources, linked);
      }
      linked.forEach(resource -> links.computeIfAbsent(resource, k -> new ArrayList<>()).add(node));
    }
    return links;
  }

  private static void collect(List<String> texts, Set<String> resources, Set<String> into) {
    for (String text : texts) {
      String path = resourcePath(text);
      if (resources.contains(path)) {
        into.add(path);
      }
    }
  }

  /** A resource location without its prefix and leading slash. */
  static String resourcePath(String text) {
    String path = text.trim();
    for (String prefix : List.of("classpath*:", "classpath:", "file:")) {
      if (path.startsWith(prefix)) {
        path = path.substring(prefix.length());
        break;
      }
    }
    return path.startsWith("/") ? path.substring(1) : path;
  }

  private static List<String> constants(ClassNode node) {
    List<String> texts = new ArrayList<>();
    for (FieldNode field : node.fields) {
      if (field.value instanceof String text) {
        texts.add(text);
      }
    }
    for (MethodNode method : node.methods) {
      for (AbstractInsnNode instruction : method.instructions) {
        if (instruction instanceof LdcInsnNode ldc && ldc.cst instanceof String text) {
          texts.add(text);
        }
      }
    }
    return texts;
  }

  private static boolean usesCamel(ClassNode node) {
    if (node.superName != null && node.superName.startsWith(CAMEL)
        || node.interfaces.stream().anyMatch(i -> i.startsWith(CAMEL))
        || node.fields.stream().anyMatch(f -> f.desc.contains("L" + CAMEL))) {
      return true;
    }
    for (MethodNode method : node.methods) {
      if (method.desc.contains("L" + CAMEL)) {
        return true;
      }
      for (AbstractInsnNode instruction : method.instructions) {
        if (instruction instanceof MethodInsnNode call && call.owner.startsWith(CAMEL)
            || instruction instanceof FieldInsnNode field && field.owner.startsWith(CAMEL)) {
          return true;
        }
      }
    }
    return false;
  }

  /** The provider of the nearest decorated loading class; its enclosing classes count too. */
  private Optional<Provider> provider(List<ClassNode> loaders) {
    List<ClassNode> sorted = new ArrayList<>(loaders);
    sorted.sort(java.util.Comparator.comparing(c -> c.name));
    for (ClassNode loader : sorted) {
      String name = loader.name;
      ClassNode current = loader;
      while (current != null) {
        Optional<Provider> found = Provider.of(Annotations.of(current));
        if (found.isPresent()) {
          return found;
        }
        int dollar = name.lastIndexOf('$');
        if (dollar < 0) {
          break;
        }
        name = name.substring(0, dollar);
        current = engine.classes().find(name).orElse(null);
      }
    }
    return Optional.empty();
  }

  // Reading a file.

  private void read(String resource, Node root, List<ClassNode> loaders) {
    Optional<Provider> provider = provider(loaders);
    walk(root, new Route(), resource, provider);
  }

  /** What the steps of a route before an endpoint say about the call. */
  private static final class Route {
    String method;
    boolean methodUnknown;
    boolean body;
    boolean dynamic;
    final Set<String> headers = new LinkedHashSet<>();
    String id;
  }

  private void walk(Node node, Route route, String resource, Optional<Provider> provider) {
    Route current = route;
    if (node.camel("route")) {
      current = new Route();
      current.id = node.attribute("id");
    } else if (node.camel("rest")) {
      readRest(node, resource, provider);
      return;
    } else if (node.camel(ENDPOINT_STEPS.toArray(String[]::new))) {
      endpoint(node, current, resource, provider);
    } else if (node.camel("setHeader")) {
      header(node, current);
    } else if (node.camel(BODY_STEPS.toArray(String[]::new))) {
      current.body = true;
    }
    for (Node child : node.children) {
      walk(child, current, resource, provider);
    }
  }

  private static void header(Node node, Route route) {
    String name = node.attribute("name");
    if (name == null) {
      return;
    }
    if (name.equals("CamelHttpMethod")) {
      String value = expression(node);
      route.method = value == null ? null : value.toUpperCase(Locale.ROOT);
      route.methodUnknown = value == null;
    } else if (DYNAMIC_HEADERS.contains(name)) {
      route.dynamic = true;
    } else if (!name.startsWith("Camel")) {
      route.headers.add(name);
    }
  }

  /** The text of a constant expression child, or null for a computed one. */
  private static String expression(Node node) {
    for (Node child : node.children) {
      if (child.camel("constant") || child.camel("simple")) {
        String text = child.text.toString().trim();
        return text.isEmpty() || text.contains("${") ? null : text;
      }
    }
    return null;
  }

  private Location location(String resource, Node node, Route route) {
    return new Location(resource, route.id == null ? node.name : route.id, node.line);
  }

  private void endpoint(Node node, Route route, String resource, Optional<Provider> provider) {
    String uri = node.attribute("uri");
    if (uri == null) {
      return;
    }
    Location place = location(resource, node, route);
    String library = CamelModel.library(uri);
    String providerName = provider.map(Provider::name).orElse(null);
    Optional<String> resolved = engine.config().resolvePlaceholders(uri);
    if (resolved.isEmpty()) {
      unresolved.add(
          new Unresolved(library, providerName, "a configuration key of the Camel URI is missing", place));
      return;
    }
    CamelModel.Reading reading = CamelModel.read(resolved.get().trim(), route.dynamic);
    if (reading.problem() != null) {
      unresolved.add(new Unresolved(library, providerName, reading.problem(), place));
      return;
    }
    if (reading.target() == null) {
      return;
    }
    String verb = reading.target().verb();
    if (verb == null) {
      verb = route.method;
    }
    if (verb == null && route.methodUnknown) {
      unresolved.add(
          new Unresolved(library, providerName, "the HTTP method is set at run time", place));
      return;
    }
    if (verb == null) {
      verb = route.body ? "POST" : "GET";
    }
    UrlResolver.Url url;
    try {
      url =
          UrlResolver.resolve(
              new State(), null, new Value.Constant(reading.target().uri()), null, Map.of());
    } catch (UrlResolver.Failure failure) {
      unresolved.add(new Unresolved(library, providerName, failure.getMessage(), place));
      return;
    }
    State state = new State();
    List<Param> headers = new ArrayList<>();
    for (String name : route.headers) {
      headers.add(new Param(name, engine.schema(state, new Value.Typed(TypeRef.STRING, null, false))));
    }
    calls.add(
        new Call(
            null,
            library,
            providerName,
            provider.map(Provider::source).orElse(null),
            verb,
            url.path(),
            engine.params(url.pathParams()),
            engine.params(url.query()),
            headers,
            route.body ? Json.mapper().createObjectNode() : null,
            null,
            place,
            provider.map(Provider::severity).orElse(null)));
  }

  // REST.

  private void readRest(Node node, String resource, Optional<Provider> provider) {
    String base = node.attribute("path");
    if (base == null) {
      base = node.attribute("uri");
    }
    for (Node child : node.children) {
      if (child.camel(VERBS.toArray(String[]::new))) {
        restVerb(node, child, base == null ? "" : base);
      }
      // A REST route may bridge to an HTTP service: that is a call.
      collectBridges(child, resource, provider);
    }
  }

  private void collectBridges(Node node, String resource, Optional<Provider> provider) {
    walk(node, new Route(), resource, provider);
  }

  private void restVerb(Node rest, Node verb, String base) {
    String path = verb.attribute("path");
    if (path == null) {
      path = verb.attribute("uri");
    }
    List<RestOperation.Parameter> params = new ArrayList<>();
    for (Node child : verb.children) {
      if (child.camel("param") && child.attribute("name") != null) {
        String kind = child.attribute("type");
        String type = child.attribute("dataType");
        params.add(
            new RestOperation.Parameter(
                kind == null ? "query" : kind,
                child.attribute("name"),
                type == null ? "string" : type,
                "true".equalsIgnoreCase(child.attribute("required"))));
      }
    }
    String consumes = first(verb.attribute("consumes"), rest.attribute("consumes"));
    String produces = first(verb.attribute("produces"), rest.attribute("produces"));
    this.rest.add(
        new RestOperation(
            CamelModel.join(engine, base, path == null ? "" : path),
            verb.name.toUpperCase(Locale.ROOT),
            List.copyOf(params),
            type(verb.attribute("type")),
            type(verb.attribute("outType")),
            split(consumes),
            split(produces)));
  }

  private static String first(String own, String general) {
    return own != null ? own : general;
  }

  /** A class name as written in the XML ({@code com.acme.Book} or {@code com.acme.Book[]}). */
  static TypeRef type(String name) {
    if (name == null || name.isBlank() || name.equals("java.lang.Void")) {
      return null;
    }
    String text = name.trim();
    if (text.endsWith("[]")) {
      TypeRef element = type(text.substring(0, text.length() - 2));
      return element == null ? null : TypeRef.of("[]", element);
    }
    return TypeRef.of(text.replace('.', '/'));
  }

  private static List<String> split(String types) {
    return types == null || types.isBlank()
        ? Collections.emptyList()
        : List.of(types.trim().split("\\s*,\\s*"));
  }
}
