// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.Annotations;
import name.andrealorenzani.contractbroker.analysis.EndpointExtractor;
import name.andrealorenzani.contractbroker.analysis.Mappings;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodNode;

/** Clients declared as interfaces: OpenFeign and Spring's {@code @HttpExchange}. */
final class InterfaceClients {
  private static final String FEIGN = "org/springframework/cloud/openfeign/FeignClient";
  private static final String QUERY_MAP = "org/springframework/cloud/openfeign/SpringQueryMap";
  private static final String QUERY_MAP_CORE = "feign/QueryMap";
  private static final Set<String> WRAPPERS =
      Set.of(
          "org/springframework/http/ResponseEntity", "org/springframework/http/HttpEntity",
          "reactor/core/publisher/Mono", "java/util/concurrent/CompletableFuture",
          "java/util/Optional");

  private final Engine engine;

  InterfaceClients(Engine engine) {
    this.engine = engine;
  }

  /** Records one call for each method of each client interface. */
  void analyse() {
    Set<String> served = new HashSet<>();
    for (ClassNode node : engine.classes().project()) {
      if (EndpointExtractor.isController(node)) {
        served.addAll(node.interfaces);
      }
    }
    for (ClassNode node : engine.classes().project()) {
      if ((node.access & Opcodes.ACC_INTERFACE) == 0) {
        continue;
      }
      Optional<AnnotationNode> feign = Annotations.find(Annotations.of(node), FEIGN);
      if (feign.isPresent()) {
        node.methods.forEach(
            m -> Mappings.web(Annotations.of(m))
                .ifPresent(mapping -> feign(node, feign.get(), m, mapping)));
      } else if (!served.contains(node.name)) {
        node.methods.forEach(
            m -> Mappings.exchange(Annotations.of(m))
                .ifPresent(mapping -> exchange(node, m, mapping)));
        node.methods.stream()
            .filter(RetrofitModel::isRetrofit)
            .forEach(m -> RetrofitModel.declare(engine, node, m));
      }
    }
  }

  private Value configured(String text) {
    return engine
        .config()
        .resolve(text)
        .<Value>map(Value.Constant::new)
        .orElseGet(
            () -> new Value.Unknown("a configuration key is missing for " + text, false));
  }

  private void feign(
      ClassNode node, AnnotationNode client, MethodNode method, Mappings.Mapping mapping) {
    Obj request = Models.client("request", "feign");
    Optional<String> url = Annotations.string(client, "url");
    if (url.isPresent()) {
      Value base = configured(url.get());
      String text = Value.string(base);
      if (text != null && !text.contains("://")) {
        base = new Value.Constant("http://" + text);
      }
      request = request.with("base", base);
    }
    Mappings.Mapping type =
        Mappings.web(Annotations.of(node))
            .orElse(new Mappings.Mapping(List.of(), List.of(), List.of(), List.of()));
    String prefix = Annotations.string(client, "path").orElse("");
    declare(node, method, mapping, request, List.of(prefix, first(type.paths())), true);
  }

  private void exchange(ClassNode node, MethodNode method, Mappings.Mapping mapping) {
    Obj request = Models.client("request", "httpexchange");
    Optional<Obj> bound = engine.proxies().client(node.name);
    if (bound.isPresent()) {
      Obj client = bound.get();
      for (String field : List.of("base", "provider", "external", "severity")) {
        if (client.field(field) != null) {
          request = request.with(field, client.field(field));
        }
      }
      request = request.headersFrom(client);
    }
    Mappings.Mapping type =
        Mappings.exchange(Annotations.of(node))
            .orElse(new Mappings.Mapping(List.of(), List.of(), List.of(), List.of()));
    Mappings.Mapping effective =
        mapping.methods().isEmpty()
            ? new Mappings.Mapping(
                type.methods(), mapping.paths(), mapping.params(), mapping.headers())
            : mapping;
    declare(node, method, effective, request, List.of(first(type.paths())), false);
  }

  private static String first(List<String> paths) {
    return paths.isEmpty() ? "" : paths.get(0);
  }

  private void declare(
      ClassNode node,
      MethodNode method,
      Mappings.Mapping mapping,
      Obj request,
      List<String> prefixes,
      boolean feign) {
    Member member = new Member(node, method);
    State state = new State();
    String reason = null;
    List<String> parts = new ArrayList<>(prefixes);
    parts.add(first(mapping.paths()));
    List<Value> texts = parts.stream().map(this::configured).toList();
    String path = "";
    if (texts.stream().allMatch(v -> Value.string(v) != null)) {
      String[] segments = texts.stream().map(Value::string).toArray(String[]::new);
      String last = segments[segments.length - 1];
      path =
          last.contains("://")
              ? last
              : Mappings.join(segments);
    } else {
      reason = "a configuration key of the path is missing";
    }
    request = request.with("uri", new Value.Constant(path));
    String verb = mapping.methods().isEmpty() ? (feign ? "GET" : null) : mapping.methods().get(0);
    if (verb != null) {
      request = request.with("method", new Value.EnumValue(verb.toUpperCase(Locale.ROOT)));
    }
    for (String param : mapping.params()) {
      String[] pair = param.split("=", 2);
      if (!pair[0].startsWith("!")) {
        request = request.query(pair[0], new Value.Constant(pair.length > 1 ? pair[1] : ""));
      }
    }
    for (String header : mapping.headers()) {
      String[] pair = header.split("=", 2);
      if (!pair[0].startsWith("!")) {
        request = request.header(pair[0], new Value.Constant(pair.length > 1 ? pair[1] : ""));
      }
    }
    Obj variables = Obj.of("map", TypeRef.of("java/util/Map"));
    TypeRef.Method types = TypeRef.Method.of(method.desc, method.signature);
    for (int i = 0; i < types.parameters().size() && reason == null; i++) {
      TypeRef type = types.parameters().get(i);
      if (type.name().equals("java/util/Optional")) {
        type = type.arg(0);
      }
      List<AnnotationNode> annotations = Annotations.ofParameter(method, i);
      Value value = new Value.Typed(type, null, false);
      if (Annotations.has(annotations, QUERY_MAP, QUERY_MAP_CORE)) {
        reason = "the query parameters come from a map or object";
      } else if (type.name().equals("java/net/URI")) {
        reason = "the URL is a parameter of the method";
      } else if (type.name().equals("org/springframework/http/HttpMethod")) {
        reason = "the HTTP method is a parameter of the method";
      }
      boolean annotated = false;
      for (AnnotationNode annotation : annotations) {
        if (!annotation.desc.startsWith("L" + Mappings.WEB)) {
          continue;
        }
        annotated = true;
        String kind =
            annotation.desc.substring(Mappings.WEB.length() + 1).replace(";", "");
        String name =
            Annotations.string(annotation, "name", "value")
                .orElse(Mappings.parameterName(method, i));
        boolean map = type.name().endsWith("Map") || type.name().endsWith("HttpHeaders");
        switch (kind) {
          case "PathVariable" -> variables = variables.with(name, value);
          case "RequestParam" -> {
            if (map) {
              reason = "the query parameters come from a map";
            } else {
              request = request.query(name, value);
            }
          }
          case "RequestHeader" -> {
            if (map) {
              reason = "the headers come from a map";
            } else {
              request = request.header(name, value);
            }
          }
          case "RequestBody" -> request = request.with("body", value);
          default -> {
            // Other annotations do not change the compared contract.
          }
        }
      }
      // OpenFeign sends a parameter without annotation as the body.
      if (feign && !annotated && annotations.isEmpty()
          && !type.name().equals("java/net/URI")
          && !type.name().startsWith("org/springframework/data/")) {
        request = request.with("body", value);
      }
    }
    request = request.with("vars", state.allocate("vars:" + member.key(), variables));
    Frame frame = Frame.root(member, true);
    Invocation call =
        new Invocation(
            frame, state, 0, node.name, method.name, method.desc, null, List.of());
    if (reason != null) {
      engine.unresolved(call, request, reason);
      return;
    }
    engine.response(engine.emit(call, request), response(types.result()));
  }

  private static TypeRef response(TypeRef type) {
    while (WRAPPERS.contains(type.name())) {
      type = type.arg(0);
    }
    if (type.name().equals("reactor/core/publisher/Flux")) {
      return TypeRef.of("[]", type.arg(0));
    }
    boolean none =
        type.name().equals("void") || type.name().equals("java/lang/Void")
            || type.name().equals("feign/Response");
    return none ? null : type;
  }
}
