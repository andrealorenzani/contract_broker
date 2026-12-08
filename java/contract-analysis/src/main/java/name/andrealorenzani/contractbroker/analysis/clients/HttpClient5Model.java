// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Apache HttpClient 5, classic API: requests built with the request classes or with {@code
 * ClassicRequestBuilder} and sent with {@code CloseableHttpClient.execute}. The response, or the
 * argument of its response handler, is followed to where it is parsed (see {@link ResponseModel}).
 */
final class HttpClient5Model {
  private static final String LIBRARY = "httpclient5";
  private static final String METHODS = "org/apache/hc/client5/http/classic/methods/";
  private static final String BUILDER = "org/apache/hc/core5/http/io/support/ClassicRequestBuilder";
  private static final String HTTP_CLIENTS = "org/apache/hc/client5/http/impl/classic/HttpClients";
  private static final String HOST = "org/apache/hc/core5/http/HttpHost";
  private static final String CORE = "org/apache/hc/core5/http/";
  private static final Set<String> REQUESTS =
      Set.of(
          "HttpGet", "HttpPost", "HttpPut", "HttpPatch", "HttpDelete", "HttpHead", "HttpOptions",
          "HttpTrace");
  private static final Set<String> BODY_METHODS = Set.of("POST", "PUT", "PATCH");

  private HttpClient5Model() {}

  static boolean handles(String owner) {
    return owner.startsWith(METHODS)
        || owner.equals(BUILDER)
        || owner.equals(HOST)
        || owner.equals(HTTP_CLIENTS)
        || owner.equals(ClientTypes.HC5_CLIENT)
        || owner.equals(ClientTypes.HC5_INTERFACE)
        || owner.equals(ClientTypes.HC5_BUILDER)
        || owner.equals(CORE + "ClassicHttpRequest")
        || owner.equals(CORE + "HttpRequest")
        || owner.equals(CORE + "HttpMessage");
  }

  static Value invoke(Engine engine, Invocation call) {
    String owner = call.owner();
    if (owner.equals(HOST)) {
      return host(call);
    }
    if (owner.equals(HTTP_CLIENTS)) {
      boolean builder = call.name().equals("custom");
      return call.allocate(Models.client(builder ? "builder" : "client", LIBRARY), "");
    }
    if (owner.equals(ClientTypes.HC5_BUILDER)) {
      if (call.name().equals("create")) {
        return call.allocate(Models.client("builder", LIBRARY), "");
      }
      return call.name().equals("build")
          ? call.allocate(Models.client("client", LIBRARY), "")
          : call.receiver();
    }
    if (owner.equals(ClientTypes.HC5_CLIENT) || owner.equals(ClientTypes.HC5_INTERFACE)) {
      if (call.name().equals("execute") || call.name().equals("executeOpen")) {
        return answer(engine, call, send(engine, call));
      }
      return null;
    }
    return request(call);
  }

  // Sending.

  /** Records the call and returns the key of the record, or null. */
  private static String send(Engine engine, Invocation call) {
    Obj client = call.target();
    Obj request = Models.client("request", LIBRARY);
    if (client != null && client.field("provider") != null) {
      request =
          request
              .with("provider", client.field("provider"))
              .with("external", client.field("external"))
              .with("severity", client.field("severity"));
    }
    Obj sent = null;
    for (Value argument : call.args()) {
      Obj object = call.state().object(argument);
      if (object == null) {
        continue;
      }
      if (object.kind().equals("hc5Request")) {
        sent = object;
      } else if (object.kind().equals("hc5Host")) {
        request = request.with("base", object.field("base"));
      }
    }
    if (sent == null) {
      engine.unresolved(call, request, "the request is built where it cannot be read");
      return null;
    }
    for (var field : sent.fields().entrySet()) {
      request = request.with(field.getKey(), field.getValue());
    }
    Value uri = sent.field("uri");
    if (uri == null && request.field("base") == null) {
      engine.unresolved(call, request, "the request has no URI that can be read");
      return null;
    }
    return engine.emit(call, request.headersFrom(sent).queryFrom(sent));
  }

  /** What {@code execute} returns: the response, or what the response handler makes of it. */
  private static Value answer(Engine engine, Invocation call, String key) {
    if (key == null) {
      return Models.runtime(call);
    }
    for (int i = 0; i < call.args().size(); i++) {
      if (!call.parameterType(i).name().equals(CORE + "io/HttpClientResponseHandler")) {
        continue;
      }
      Obj handler = call.state().object(call.arg(i));
      if (handler != null && handler.type().name().endsWith("/BasicHttpClientResponseHandler")) {
        return new Value.Typed(TypeRef.STRING, null, false, key);
      }
      TypeRef response = TypeRef.of(CORE + "ClassicHttpResponse");
      Value result =
          engine.accept(
              call, call.arg(i), "handleResponse",
              new Value.Typed(response, null, false, key));
      return ResponseModel.site(call.state(), result) != null ? result : Models.runtime(call);
    }
    return new Value.Typed(call.returnType(), null, false, key);
  }

  // Hosts.

  private static Value host(Invocation call) {
    boolean create = call.name().equals("create");
    if (!create && !call.name().equals("<init>")) {
      return null;
    }
    Value base;
    List<Value> args = call.args();
    if (create) {
      String text = Value.string(call.arg(0));
      base =
          text == null
              ? call.arg(0)
              : new Value.Constant(text.contains("://") ? text : "http://" + text);
    } else if (args.size() == 1) {
      base = Models.concat(call.state(), List.of(new Value.Constant("http://"), args.get(0)));
    } else if (args.size() == 2 && call.parameterType(1).name().equals("int")) {
      base = authority(call, new Value.Constant("http"), args.get(0), args.get(1));
    } else if (args.size() == 2) {
      base = authority(call, args.get(0), args.get(1), null);
    } else if (args.size() == 3) {
      base = authority(call, args.get(0), args.get(1), args.get(2));
    } else {
      base = new Value.Unknown("the host is built where it cannot be read", false);
    }
    Obj host = Obj.of("hc5Host", TypeRef.OBJECT).with("base", base);
    if (create) {
      return call.allocate(host, "");
    }
    call.state().update(call.receiver(), host);
    return Value.NONE;
  }

  private static Value authority(Invocation call, Value scheme, Value name, Value port) {
    boolean noPort =
        port == null
            || port instanceof Value.Constant c && c.value() instanceof Integer p && p < 0;
    return Models.concat(
        call.state(),
        noPort
            ? List.of(scheme, new Value.Constant("://"), name)
            : List.of(scheme, new Value.Constant("://"), name, new Value.Constant(":"), port));
  }

  // Requests.

  private static Value request(Invocation call) {
    String owner = call.owner();
    String name = call.name();
    boolean builder = owner.equals(BUILDER);
    if (builder && call.receiver() == null) {
      return builderFactory(call);
    }
    if (name.equals("<init>")) {
      String simple = owner.substring(owner.lastIndexOf('/') + 1);
      Obj request = Obj.of("hc5Request", TypeRef.OBJECT);
      if (REQUESTS.contains(simple)) {
        request =
            request
                .with("method", new Value.EnumValue(simple.substring(4).toUpperCase(Locale.ROOT)))
                .with("uri", call.arg(0));
      } else {
        // HttpUriRequestBase(method, uri) and the like.
        request = request.with("method", call.arg(0)).with("uri", call.arg(1));
      }
      call.state().update(call.receiver(), request);
      return Value.NONE;
    }
    Obj target = call.target();
    if (target == null) {
      return null;
    }
    switch (name) {
      case "setUri" -> target = target.with("uri", call.arg(0));
      case "setHeader", "addHeader" -> {
        String header = Value.string(call.arg(0));
        if (header != null && call.args().size() == 2) {
          target = target.header(header, call.arg(1));
        }
      }
      case "addParameter" -> target = parameter(call, target);
      case "setEntity" -> target = target.with("body", body(call.state(), call.arg(0)));
      case "build" -> {
        return call.receiver();
      }
      default -> {
        // Versions, timeouts and the like are not part of the compared contract.
      }
    }
    call.state().update(call.receiver(), target);
    return builder ? call.receiver() : Models.runtime(call);
  }

  private static Value builderFactory(Invocation call) {
    String name = call.name();
    Obj request = Obj.of("hc5Request", TypeRef.OBJECT);
    if (name.equals("create")) {
      String verb = Value.string(call.arg(0));
      request = request.with("method", verb == null ? call.arg(0) : new Value.EnumValue(verb));
    } else {
      request = request.with("method", new Value.EnumValue(name.toUpperCase(Locale.ROOT)));
      if (!call.args().isEmpty()) {
        request = request.with("uri", call.arg(0));
      }
    }
    return call.allocate(request, "");
  }

  /** A parameter is part of the query, except where HttpClient sends it as a form. */
  private static Obj parameter(Invocation call, Obj request) {
    String name = Value.string(call.arg(0));
    if (name == null || call.args().size() != 2) {
      return request;
    }
    Value method = request.field("method");
    boolean form =
        method instanceof Value.EnumValue verb && BODY_METHODS.contains(verb.name())
            && request.field("body") == null;
    return form
        ? request.with("body", new Value.Typed(TypeRef.STRING, null, false))
        : request.query(name, call.arg(1));
  }

  private static Value body(State state, Value entity) {
    Obj object = state.object(entity);
    boolean text =
        object != null
            && (object.type().name().endsWith("/StringEntity")
                || object.type().name().endsWith("/UrlEncodedFormEntity"));
    return text
        ? new Value.Typed(TypeRef.STRING, null, false)
        : new Value.Unknown("an HttpClient request body", false);
  }
}
