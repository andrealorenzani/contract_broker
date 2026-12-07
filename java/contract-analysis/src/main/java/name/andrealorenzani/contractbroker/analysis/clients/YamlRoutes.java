// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import com.fasterxml.jackson.core.JsonParser;
import com.fasterxml.jackson.core.JsonToken;
import com.fasterxml.jackson.dataformat.yaml.YAMLFactory;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Apache Camel routes written in the YAML DSL, turned into the tree of their XML form so that both
 * are read by one set of rules. The file is read token by token into plain maps, lists and texts:
 * no tag creates an object and no alias is expanded.
 */
final class YamlRoutes {
  /** A file whose root list starts routes. */
  private static final Pattern ROUTES =
      Pattern.compile("(?m)^-\\s+(route|rest|from)\\s*:");

  private static final Set<String> ROOTS = Set.of("route", "rest", "from");
  private static final Set<String> ENDPOINT_STEPS = Set.of("to", "toD", "wireTap");
  private static final Set<String> EXPRESSIONS = Set.of("constant", "simple");
  private static final int PEEK_BYTES = 64 * 1024;

  private YamlRoutes() {}

  /** A value with the line it starts at: a text, a map or a list. */
  private record Tree(Object value, int line) {}

  static boolean isYaml(Path file) {
    String name = file.toString();
    return name.endsWith(".yaml") || name.endsWith(".yml");
  }

  /** The tree of a route file, or empty when the file is not one or cannot be read. */
  static Optional<XmlRoutes.Node> parse(Path file, String resource, List<String> warnings) {
    byte[] bytes;
    try (InputStream stream = Files.newInputStream(file)) {
      bytes = stream.readNBytes(XmlRoutes.MAX_BYTES + 1);
    } catch (IOException e) {
      warnings.add("cannot read " + resource + ": " + e.getClass().getSimpleName());
      return Optional.empty();
    }
    String peek =
        new String(bytes, 0, Math.min(bytes.length, PEEK_BYTES), StandardCharsets.UTF_8);
    if (!ROUTES.matcher(peek).find()) {
      return Optional.empty();
    }
    if (bytes.length > XmlRoutes.MAX_BYTES) {
      warnings.add("skipped, too large: " + resource);
      return Optional.empty();
    }
    try (JsonParser parser = new YAMLFactory().createParser(bytes)) {
      XmlRoutes.Node root = element("routes", 1);
      while (parser.nextToken() != null) {
        add(root, tree(parser));
      }
      return root.children.isEmpty() ? Optional.empty() : Optional.of(root);
    } catch (IOException | RuntimeException e) {
      warnings.add("cannot read the Camel routes of " + resource + ": " + e.getMessage());
      return Optional.empty();
    }
  }

  /** The value that starts at the current token. The parser limits the nesting depth. */
  private static Tree tree(JsonParser parser) throws IOException {
    int line = parser.currentTokenLocation().getLineNr();
    JsonToken token = parser.currentToken();
    if (token == JsonToken.START_OBJECT) {
      Map<String, Tree> map = new LinkedHashMap<>();
      while (parser.nextToken() == JsonToken.FIELD_NAME) {
        String name = parser.currentName();
        parser.nextToken();
        map.put(name, tree(parser));
      }
      return new Tree(map, line);
    }
    if (token == JsonToken.START_ARRAY) {
      List<Tree> list = new ArrayList<>();
      while (parser.nextToken() != null && parser.currentToken() != JsonToken.END_ARRAY) {
        list.add(tree(parser));
      }
      return new Tree(list, line);
    }
    return new Tree(token == JsonToken.VALUE_NULL ? null : parser.getText(), line);
  }

  /** The routes and REST definitions of a document: the entries of its root list. */
  private static void add(XmlRoutes.Node root, Tree document) {
    for (Tree item : list(document)) {
      map(item)
          .forEach(
              (name, value) -> {
                if (!ROOTS.contains(name)) {
                  return;
                }
                if (name.equals("from")) {
                  // A route without the route element.
                  XmlRoutes.Node route = element("route", value.line());
                  route.children.add(node("from", value));
                  root.children.add(route);
                } else {
                  root.children.add(node(name, value));
                }
              });
    }
  }

  private static XmlRoutes.Node element(String name, int line) {
    return new XmlRoutes.Node(XmlRoutes.NAMESPACE, name, line);
  }

  private static XmlRoutes.Node node(String name, Tree value) {
    XmlRoutes.Node node = element(name, value.line());
    if (value.value() instanceof String text) {
      if (ENDPOINT_STEPS.contains(name)) {
        node.attributes.put("uri", text);
      }
      node.text.append(text);
    } else {
      fill(node, map(value));
    }
    return node;
  }

  private static void fill(XmlRoutes.Node node, Map<String, Tree> entries) {
    entries.forEach(
        (name, value) -> {
          if (name.equals("steps")) {
            list(value)
                .forEach(
                    step -> map(step).forEach((k, v) -> node.children.add(node(k, v))));
          } else if (name.equals("expression")) {
            fill(node, map(value));
          } else if (name.equals("parameters")) {
            // The endpoint options, read below with the URI.
            return;
          } else if (EXPRESSIONS.contains(name)) {
            Tree text = map(value).getOrDefault("expression", value);
            node.children.add(node(name, text));
          } else if (ENDPOINT_STEPS.contains(name)) {
            node.children.add(node(name, value));
          } else if (value.value() instanceof String text) {
            node.attributes.put(name, text);
          } else if (value.value() instanceof List<?>) {
            list(value).forEach(item -> node.children.add(node(name, item)));
          } else if (value.value() != null) {
            node.children.add(node(name, value));
          }
        });
    Tree parameters = entries.get("parameters");
    String uri = node.attributes.get("uri");
    if (parameters != null && uri != null) {
      StringBuilder full = new StringBuilder(uri);
      map(parameters)
          .forEach(
              (name, value) -> {
                if (value.value() instanceof String text) {
                  full.append(full.indexOf("?") < 0 ? '?' : '&').append(name).append('=')
                      .append(text);
                }
              });
      node.attributes.put("uri", full.toString());
    }
  }

  @SuppressWarnings("unchecked")
  private static Map<String, Tree> map(Tree tree) {
    return tree.value() instanceof Map<?, ?> map ? (Map<String, Tree>) map : Map.of();
  }

  @SuppressWarnings("unchecked")
  private static List<Tree> list(Tree tree) {
    return tree.value() instanceof List<?> list ? (List<Tree>) list : List.of();
  }
}
