// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.Set;

/**
 * Response bodies of the libraries that give no type with the request (Apache HttpClient 5, Camel):
 * the body is followed through the response, entity, exchange and stream objects to where the code
 * parses it, with Jackson or with {@code getBody(Type.class)} of Camel. That type is the response
 * type of the call.
 */
final class ResponseModel {
  private static final String READS = "responseSite";
  private static final Set<String> MAPPERS =
      Set.of(
          "com/fasterxml/jackson/databind/ObjectMapper",
          "com/fasterxml/jackson/databind/json/JsonMapper",
          "com/fasterxml/jackson/databind/ObjectReader",
          "tools/jackson/databind/ObjectMapper",
          "tools/jackson/databind/json/JsonMapper",
          "tools/jackson/databind/ObjectReader");
  private static final Set<String> CARRIERS =
      Set.of(
          "org/apache/hc/core5/http/ClassicHttpResponse",
          "org/apache/hc/core5/http/HttpEntity",
          "org/apache/hc/core5/http/HttpEntityContainer",
          "org/apache/hc/client5/http/impl/classic/CloseableHttpResponse",
          "org/apache/hc/core5/http/io/entity/EntityUtils",
          "org/apache/camel/Exchange",
          "org/apache/camel/Message",
          "java/io/BufferedReader",
          "java/io/InputStreamReader",
          "java/io/InputStream",
          "java/lang/String");
  /** The methods of a carrier that give the body, or something that holds it. */
  private static final Set<String> BODY =
      Set.of(
          "getEntity", "getContent", "getMessage", "getIn", "getBody", "getMandatoryBody",
          "toString", "toByteArray", "readAllBytes", "readLine", "getBytes");

  private ResponseModel() {}

  /** The key of the call whose response body the value holds, or null. */
  static String site(State state, Value value) {
    if (value instanceof Value.Typed typed) {
      return typed.site();
    }
    Obj object = state.object(value);
    return object == null ? null : Value.string(object.field(READS));
  }

  /** The result of the call, or null when it does not carry a body on. */
  static Value invoke(Engine engine, Invocation call) {
    if (MAPPERS.contains(call.owner())) {
      return mapper(engine, call);
    }
    if (!CARRIERS.contains(call.owner())) {
      return null;
    }
    String key = call.receiver() == null ? null : site(call.state(), call.receiver());
    for (Value argument : call.args()) {
      if (key == null) {
        key = site(call.state(), argument);
      }
    }
    if (key == null) {
      return null;
    }
    if (call.name().equals("<init>")) {
      Obj built = call.target();
      if (built == null) {
        return null;
      }
      call.state().update(call.receiver(), built.with(READS, new Value.Constant(key)));
      return Value.NONE;
    }
    if (!BODY.contains(call.name())) {
      return null;
    }
    TypeRef type = call.returnType();
    for (int i = 0; i < call.args().size(); i++) {
      // getBody(Type.class) of a Camel message converts the body to the type.
      if (call.arg(i) instanceof Value.TypeValue asked
          && call.parameterType(i).name().equals("java/lang/Class")) {
        engine.parsed(key, asked.type());
        type = asked.type();
      }
    }
    return new Value.Typed(type, null, false, key);
  }

  /** {@code readValue(body, Type)} and {@code readerFor(Type).readValue(body)} of Jackson. */
  private static Value mapper(Engine engine, Invocation call) {
    if (call.name().equals("readerFor") && call.args().size() == 1) {
      return call.allocate(Obj.of("reader", call.returnType()).with("type", call.arg(0)), "");
    }
    if (!call.name().equals("readValue") || call.args().isEmpty()) {
      return null;
    }
    Obj reader = call.target();
    Value type = call.args().size() == 2 ? call.arg(1)
        : reader != null && reader.kind().equals("reader") ? reader.field("type") : null;
    String key = site(call.state(), call.arg(0));
    if (key != null && type != null) {
      engine.parsed(key, engine.responseType(call.state(), type));
    }
    return null;
  }
}
