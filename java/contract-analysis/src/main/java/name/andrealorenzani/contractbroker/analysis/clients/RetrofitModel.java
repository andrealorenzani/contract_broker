// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Annotations;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodNode;

/**
 * Retrofit: the client is an interface whose methods carry the verb and the path. The base URL is
 * read from the {@code Retrofit.Builder} chain that creates the proxy, and the interface is
 * analysed like an OpenFeign one.
 */
final class RetrofitModel {
  private static final String LIBRARY = "retrofit";
  private static final String HTTP = "retrofit2/http/";
  private static final String BUILDER = ClientTypes.RETROFIT + "$Builder";
  private static final Set<String> VERBS =
      Set.of("GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS");
  private static final Set<String> WRAPPERS =
      Set.of(
          "retrofit2/Call", "retrofit2/Response", "java/util/concurrent/CompletableFuture",
          "io/reactivex/rxjava3/core/Single", "io/reactivex/rxjava3/core/Maybe",
          "io/reactivex/rxjava3/core/Observable", "io/reactivex/rxjava3/core/Flowable",
          "io/reactivex/Single", "io/reactivex/Maybe", "io/reactivex/Observable",
          "io/reactivex/Flowable", "reactor/core/publisher/Mono");

  private RetrofitModel() {}

  static boolean handles(String owner) {
    return owner.equals(ClientTypes.RETROFIT) || owner.equals(BUILDER);
  }

  /** Whether the call makes the proxy of an interface. */
  static boolean createsProxy(String owner, String name) {
    return owner.equals(ClientTypes.RETROFIT) && name.equals("create");
  }

  static Value invoke(Engine engine, Invocation call) {
    String name = call.name();
    if (call.owner().equals(BUILDER)) {
      return builder(call);
    }
    if (name.equals("create") && call.arg(0) instanceof Value.TypeValue type) {
      Obj client = call.target() == null ? Models.client("client", LIBRARY) : call.target();
      engine.proxies().bind(call, type.type().name(), client);
      return new Value.Typed(type.type(), null, false);
    }
    return null;
  }

  private static Value builder(Invocation call) {
    String name = call.name();
    if (name.equals("<init>")) {
      call.state().update(call.receiver(), Models.client("builder", LIBRARY));
      return Value.NONE;
    }
    Obj target = call.target();
    if (name.equals("baseUrl") && target != null) {
      call.state().update(call.receiver(), target.with("base", call.arg(0)));
    }
    if (name.equals("build")) {
      return call.allocate(
          target == null ? Models.client("client", LIBRARY) : target.kind("client"), "");
    }
    return call.receiver();
  }

  // The interfaces.

  /** Whether the method is a Retrofit one: it has a verb annotation. */
  static boolean isRetrofit(MethodNode method) {
    return Annotations.of(method).stream().anyMatch(a -> a.desc.startsWith("L" + HTTP) && verb(a) != null);
  }

  private static String verb(AnnotationNode annotation) {
    String name = annotation.desc.substring(HTTP.length() + 1).replace(";", "");
    if (name.equals("HTTP")) {
      return Annotations.string(annotation, "method").map(m -> m.toUpperCase(Locale.ROOT)).orElse(null);
    }
    return VERBS.contains(name) ? name : null;
  }

  /** Records the call of one method of a Retrofit interface. */
  static void declare(Engine engine, ClassNode node, MethodNode method) {
    Optional<AnnotationNode> mapping =
        Annotations.of(method).stream()
            .filter(a -> a.desc.startsWith("L" + HTTP) && verb(a) != null)
            .findFirst();
    if (mapping.isEmpty()) {
      return;
    }
    Obj request = Models.client("request", LIBRARY);
    Optional<Obj> bound = engine.proxies().client(node.name);
    if (bound.isPresent()) {
      for (String field : List.of("base", "provider", "external", "severity")) {
        if (bound.get().field(field) != null) {
          request = request.with(field, bound.get().field(field));
        }
      }
    }
    String path = Annotations.string(mapping.get(), "value", "path").orElse("");
    request =
        request
            .with("method", new Value.EnumValue(verb(mapping.get())))
            .with("uri", new Value.Constant(path));
    for (String header :
        Annotations.find(Annotations.of(method), HTTP + "Headers")
            .map(a -> Annotations.strings(a, "value"))
            .orElse(List.of())) {
      int colon = header.indexOf(':');
      if (colon > 0) {
        request = request.header(header.substring(0, colon).trim(), new Value.Constant(header.substring(colon + 1).trim()));
      }
    }
    State state = new State();
    String reason = null;
    Obj variables = Obj.of("map", TypeRef.of("java/util/Map"));
    TypeRef.Method types = TypeRef.Method.of(method.desc, method.signature);
    for (int i = 0; i < types.parameters().size(); i++) {
      TypeRef type = types.parameters().get(i);
      Value value = new Value.Typed(type, null, false);
      for (AnnotationNode annotation : Annotations.ofParameter(method, i)) {
        if (!annotation.desc.startsWith("L" + HTTP)) {
          continue;
        }
        String kind = annotation.desc.substring(HTTP.length() + 1).replace(";", "");
        String name = Annotations.string(annotation, "value").orElse("");
        switch (kind) {
          case "Path" -> variables = variables.with(name, value);
          case "Query" -> request = request.query(name, value);
          case "Header" -> request = request.header(name, value);
          case "Body", "Field", "Part" -> request = request.with("body", value);
          case "Url" -> reason = "the URL is a parameter of the method";
          case "QueryMap", "QueryName" -> reason = "the query parameters come from a map";
          case "HeaderMap" -> reason = "the headers come from a map";
          default -> {
            // Other annotations (field maps, part maps) do not change the compared contract.
          }
        }
      }
    }
    Member member = new Member(node, method);
    request = request.with("vars", state.allocate("vars:" + member.key(), variables));
    Invocation call =
        new Invocation(
            Frame.root(member, true), state, 0, node.name, method.name, method.desc, null,
            List.of());
    if (reason != null) {
      engine.unresolved(call, request, reason);
      return;
    }
    engine.response(engine.emit(call, request), response(types.result()));
  }

  private static TypeRef response(TypeRef type) {
    while (WRAPPERS.contains(type.name()) && !type.args().isEmpty()) {
      type = type.arg(0);
    }
    boolean none =
        type.name().equals("void") || type.name().equals("java/lang/Void")
            || type.name().equals("okhttp3/ResponseBody") || WRAPPERS.contains(type.name());
    return none ? null : type;
  }
}
