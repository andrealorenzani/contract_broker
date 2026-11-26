// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/** The fluent clients, {@code RestClient} and {@code WebClient}. */
final class FluentModel {
  private static final Set<String> VERBS =
      Set.of("get", "post", "put", "patch", "delete", "head", "options");

  private FluentModel() {}

  static boolean handles(String owner) {
    return owner.startsWith(ClientTypes.REST_CLIENT)
        || owner.startsWith(ClientTypes.WEB_CLIENT);
  }

  static Value invoke(Engine engine, Invocation call) {
    String library =
        call.owner().startsWith(ClientTypes.REST_CLIENT) ? "restclient" : "webclient";
    if (call.receiver() == null) {
      return factory(call, library);
    }
    Obj target = call.target();
    if (target == null) {
      // A client received as a parameter or built where it cannot be read.
      if (!call.owner().equals(ClientTypes.REST_CLIENT)
          && !call.owner().equals(ClientTypes.WEB_CLIENT)
          && ClientTypes.builderLibrary(call.owner()) == null) {
        return null;
      }
      target =
          Models.client(
              ClientTypes.builderLibrary(call.owner()) == null ? "client" : "builder", library);
      if (call.receiver() instanceof Value.Unknown unknown) {
        target = target.with("base", unknown);
      }
    }
    return switch (target.kind()) {
      case "client" -> client(call, target);
      case "builder" -> builder(engine, call, target);
      case "request" -> request(engine, call, target);
      case "response" -> response(engine, call, target);
      default -> null;
    };
  }

  private static Value factory(Invocation call, String library) {
    if (call.name().equals("builder") || call.name().equals("create")) {
      Obj made =
          Models.client(call.name().equals("builder") ? "builder" : "client", library);
      if (call.args().size() == 1) {
        Obj template = call.state().object(call.arg(0));
        if (call.parameterType(0).name().equals("java/lang/String")
            || call.parameterType(0).name().equals("java/net/URI")) {
          made = made.with("base", call.arg(0));
        } else if (template != null && template.field("base") != null) {
          made = made.with("base", template.field("base"));
        }
      }
      return call.allocate(made, "");
    }
    return null;
  }

  private static Value client(Invocation call, Obj client) {
    if (call.name().equals("mutate")) {
      return call.allocate(client.kind("builder"), "");
    }
    String method = null;
    if (VERBS.contains(call.name())) {
      method = call.name().toUpperCase(Locale.ROOT);
    } else if (!call.name().equals("method")) {
      return null;
    }
    Obj request =
        client
            .kind("request")
            .with("method", method != null ? new Value.EnumValue(method) : call.arg(0));
    return call.allocate(request, "");
  }

  private static Value builder(Engine engine, Invocation call, Obj builder) {
    switch (call.name()) {
      case "baseUrl" -> builder = builder.with("base", call.arg(0));
      case "uriBuilderFactory" -> {
        Obj factory = call.state().object(call.arg(0));
        if (factory != null && factory.field("base") != null) {
          builder = builder.with("base", factory.field("base"));
        }
      }
      case "defaultHeader" -> {
        String name = Value.string(call.arg(0));
        if (name != null) {
          builder = builder.header(name, first(call, 1));
        }
      }
      case "defaultHeaders" ->
          builder = builder.headersFrom(engine.headers(call, call.arg(0)));
      case "build" -> {
        return call.allocate(builder.kind("client"), "");
      }
      default -> {
        // Filters, converters, codecs and the like do not change the contract.
      }
    }
    call.state().update(call.receiver(), builder);
    return call.receiver();
  }

  private static Value first(Invocation call, int index) {
    List<Value> values = call.elements(index);
    return values.isEmpty() ? new Value.Unknown("no value", false) : values.get(0);
  }

  private static Value request(Engine engine, Invocation call, Obj request) {
    switch (call.name()) {
      case "uri" -> request = uri(engine, call, request);
      case "header" -> {
        String name = Value.string(call.arg(0));
        if (name != null) {
          request = request.header(name, first(call, 1));
        }
      }
      case "headers" -> request = request.headersFrom(engine.headers(call, call.arg(0)));
      case "accept" ->
          request = request.header("Accept", new Value.Typed(TypeRef.STRING, "accept", false));
      case "contentType" ->
          request =
              request.header(
                  "Content-Type", new Value.Typed(TypeRef.STRING, "contentType", false));
      case "bodyValue", "syncBody" -> request = request.with("body", call.arg(0));
      case "body" -> request = body(engine, call, request);
      case "retrieve" -> {
        String key = engine.emit(call, request);
        Obj response =
            Obj.of("response", TypeRef.OBJECT).with("site", new Value.Constant(key));
        return call.allocate(response, "");
      }
      case "exchange", "exchangeToMono", "exchangeToFlux" -> {
        engine.emit(call, request);
        return Models.runtime(call);
      }
      default -> {
        // Cookies, attributes and the like are not part of the compared contract.
      }
    }
    call.state().update(call.receiver(), request);
    return call.receiver();
  }

  private static Obj uri(Engine engine, Invocation call, Obj request) {
    String first = call.parameterType(0).name();
    Value uri = call.arg(0);
    if (first.equals("java/util/function/Function")) {
      uri = engine.uri(call, null, call.arg(0));
    } else if (call.args().size() > 1
        && call.parameterType(1).name().equals("java/util/function/Function")) {
      uri = engine.uri(call, call.arg(0), call.arg(1));
    } else if (call.args().size() > 1) {
      request = request.with("vars", call.arg(1));
    }
    return request.with("uri", uri);
  }

  private static Obj body(Engine engine, Invocation call, Obj request) {
    String first = call.parameterType(0).name();
    if (call.args().size() > 1) {
      // body(publisher, Class) of WebClient.
      TypeRef element = engine.responseType(call.state(), call.arg(1));
      return request.with(
          "body",
          element == null
              ? new Value.Unknown("a published body", false)
              : new Value.Typed(element, null, false));
    }
    if (first.endsWith("BodyInserter") || first.endsWith("$Body")) {
      return request.with("body", new Value.Unknown("a written body", false));
    }
    return request.with("body", call.arg(0));
  }

  private static Value response(Engine engine, Invocation call, Obj response) {
    String site = Value.string(response.field("site"));
    switch (call.name()) {
      case "body", "bodyToMono", "toEntity" ->
          engine.response(site, engine.responseType(call.state(), call.arg(0)));
      case "bodyToFlux", "toEntityList" -> {
        TypeRef element = engine.responseType(call.state(), call.arg(0));
        engine.response(site, element == null ? null : TypeRef.of("[]", element));
      }
      case "toBodilessEntity" -> {
        return Models.runtime(call);
      }
      default -> {
        return call.receiver();
      }
    }
    return Models.runtime(call);
  }
}
