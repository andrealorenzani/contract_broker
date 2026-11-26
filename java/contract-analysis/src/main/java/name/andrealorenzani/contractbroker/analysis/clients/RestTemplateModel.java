// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.Set;

/** {@code RestTemplate} and {@code RestTemplateBuilder}. */
final class RestTemplateModel {
  private static final String LIBRARY = "resttemplate";
  private static final Set<String> CALLS =
      Set.of(
          "getForObject", "getForEntity", "headForHeaders", "postForLocation", "postForObject",
          "postForEntity", "put", "patchForObject", "delete", "optionsForAllow", "exchange",
          "execute");

  private RestTemplateModel() {}

  static boolean handles(String owner) {
    String library = ClientTypes.library(owner);
    return LIBRARY.equals(library != null ? library : ClientTypes.builderLibrary(owner));
  }

  static Value invoke(Engine engine, Invocation call) {
    if (call.owner().endsWith("/RestTemplateBuilder")) {
      return builder(call);
    }
    if (call.name().equals("<init>")) {
      call.state().update(call.receiver(), Models.client("client", LIBRARY));
      return Value.NONE;
    }
    if (call.name().equals("setUriTemplateHandler")) {
      Obj client = call.target();
      Obj factory = call.state().object(call.arg(0));
      if (client != null) {
        Value base =
            factory != null && factory.field("base") != null
                ? factory.field("base")
                : new Value.Unknown("a URI handler that cannot be read", false);
        call.state().update(call.receiver(), client.with("base", base));
      }
      return Value.NONE;
    }
    if (CALLS.contains(call.name())) {
      exchange(engine, call);
      return Models.runtime(call);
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
    if (target == null) {
      return null;
    }
    switch (name) {
      case "rootUri", "baseUri" -> target = target.with("base", call.arg(0));
      case "uriTemplateHandler" -> {
        Obj factory = call.state().object(call.arg(0));
        if (factory != null && factory.field("base") != null) {
          target = target.with("base", factory.field("base"));
        }
      }
      case "defaultHeader" -> {
        String header = Value.string(call.arg(0));
        if (header != null) {
          target = target.header(header, call.elements(1).get(0));
        }
      }
      case "build" -> {
        return call.allocate(target.kind("client"), "");
      }
      default -> {
        // Timeouts, converters and the like do not change the contract.
      }
    }
    if (call.returnType().name().equals(call.owner())) {
      return call.allocate(target, "");
    }
    return null;
  }

  private static void exchange(Engine engine, Invocation call) {
    Obj client = call.target();
    Obj request =
        Obj.of("request", TypeRef.OBJECT).with("library", new Value.Constant(LIBRARY));
    if (client != null && client.kind().equals("client")) {
      request = client.kind("request").headersFrom(client);
    } else if (client == null && call.receiver() instanceof Value.Unknown unknown) {
      request = request.with("base", unknown);
    }
    String first = call.parameterType(0).name();
    if (!first.equals("java/lang/String") && !first.equals("java/net/URI")) {
      engine.unresolved(
          call, request, "the request is built as a RequestEntity, which is not read");
      return;
    }
    request = request.with("uri", call.arg(0));
    String name = call.name();
    int last = call.args().size() - 1;
    String lastType = call.parameterType(last).name();
    if (last > 0 && (lastType.equals("[]") || lastType.equals("java/util/Map"))) {
      request = request.with("vars", call.arg(last));
    }
    TypeRef response = null;
    request =
        switch (name) {
          case "getForObject", "getForEntity" -> request.with("method", method("GET"));
          case "headForHeaders" -> request.with("method", method("HEAD"));
          case "optionsForAllow" -> request.with("method", method("OPTIONS"));
          case "delete" -> request.with("method", method("DELETE"));
          case "put" -> request.with("method", method("PUT"));
          case "patchForObject" -> request.with("method", method("PATCH"));
          case "exchange", "execute" -> request.with("method", call.arg(1));
          default -> request.with("method", method("POST"));
        };
    if (name.startsWith("post") || name.equals("put") || name.equals("patchForObject")) {
      request = body(call, request, call.arg(1));
    }
    if (name.equals("exchange")) {
      request = body(call, request, call.arg(2));
      response = engine.responseType(call.state(), call.arg(3));
    } else if (name.equals("getForObject") || name.equals("getForEntity")) {
      response = engine.responseType(call.state(), call.arg(1));
    } else if (name.equals("postForObject") || name.equals("postForEntity")
        || name.equals("patchForObject")) {
      response = engine.responseType(call.state(), call.arg(2));
    }
    engine.response(engine.emit(call, request), response);
  }

  private static Value method(String name) {
    return new Value.EnumValue(name);
  }

  /** The body of the request; an {@code HttpEntity} also brings headers. */
  private static Obj body(Invocation call, Obj request, Value body) {
    Obj object = call.state().object(body);
    if (object != null && object.kind().equals("entity")) {
      request = request.headersFrom(object);
      body = object.field("body");
    }
    return body == null || Models.isNull(body) ? request : request.with("body", body);
  }
}
