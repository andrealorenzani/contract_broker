// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.Locale;

/** OkHttp: requests built with {@code Request.Builder} and sent with {@code newCall}. */
final class OkHttpModel {
  private static final String LIBRARY = "okhttp";
  private static final String REQUEST_BUILDER = "okhttp3/Request$Builder";

  private OkHttpModel() {}

  static boolean handles(String owner) {
    return owner.equals(REQUEST_BUILDER)
        || owner.equals(ClientTypes.OK_CLIENT)
        || owner.equals(ClientTypes.OK_CLIENT + "$Builder");
  }

  static Value invoke(Engine engine, Invocation call) {
    if (call.owner().equals(REQUEST_BUILDER)) {
      return request(call);
    }
    if (call.name().equals("<init>")) {
      boolean builder = call.owner().endsWith("$Builder");
      call.state()
          .update(call.receiver(), Models.client(builder ? "builder" : "client", LIBRARY));
      return Value.NONE;
    }
    if (call.name().equals("newBuilder")) {
      return call.allocate(Models.client("builder", LIBRARY), "");
    }
    if (call.name().equals("build")) {
      return call.allocate(Models.client("client", LIBRARY), "");
    }
    if (call.name().equals("newCall") || call.name().equals("newWebSocket")) {
      send(engine, call);
      return Models.runtime(call);
    }
    if (call.owner().endsWith("$Builder")) {
      return call.receiver();
    }
    return null;
  }

  private static void send(Engine engine, Invocation call) {
    Obj client = call.target();
    Obj sent = call.state().object(call.arg(0));
    Obj request = Models.client("request", LIBRARY);
    if (client != null && client.field("provider") != null) {
      request =
          request
              .with("provider", client.field("provider"))
              .with("external", client.field("external"))
              .with("severity", client.field("severity"));
    }
    if (sent == null || !sent.kind().equals("okRequest")) {
      engine.unresolved(call, request, "the request is built where it cannot be read");
      return;
    }
    for (var field : sent.fields().entrySet()) {
      request = request.with(field.getKey(), field.getValue());
    }
    engine.emit(call, request.headersFrom(sent));
  }

  private static Value request(Invocation call) {
    String name = call.name();
    if (name.equals("<init>")) {
      Obj request =
          Obj.of("okRequest", TypeRef.OBJECT).with("method", new Value.EnumValue("GET"));
      call.state().update(call.receiver(), request);
      return Value.NONE;
    }
    Obj target = call.target();
    if (target == null) {
      return null;
    }
    switch (name) {
      case "url" -> target = target.with("uri", call.arg(0));
      case "get", "head" -> target = method(target, name);
      case "post", "put", "patch" -> target = method(target, name).with("body", body());
      case "delete" -> {
        target = method(target, name);
        if (!call.args().isEmpty()) {
          target = target.with("body", body());
        }
      }
      case "method" -> {
        String verb = Value.string(call.arg(0));
        target =
            target.with("method", verb == null ? call.arg(0) : new Value.EnumValue(verb));
        if (!Models.isNull(call.arg(1))) {
          target = target.with("body", body());
        }
      }
      case "header", "addHeader" -> {
        String header = Value.string(call.arg(0));
        if (header != null) {
          target = target.header(header, call.arg(1));
        }
      }
      case "build" -> {
        return call.receiver();
      }
      default -> {
        // Tags, cache control and the like are not part of the compared contract.
      }
    }
    call.state().update(call.receiver(), target);
    return call.receiver();
  }

  private static Obj method(Obj request, String name) {
    return request.with("method", new Value.EnumValue(name.toUpperCase(Locale.ROOT)));
  }

  /** The content of an OkHttp body is not known statically. */
  private static Value body() {
    return new Value.Unknown("an OkHttp request body", false);
  }
}
