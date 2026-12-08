// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Mappings;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.Type;

/**
 * Apache Camel 4 and 3 (Java DSL): the HTTP endpoints that {@code to}, {@code toD} and the producer
 * templates call, and the REST DSL that the project exposes. A route is never run: {@code
 * configure()} is evaluated like any method, and the DSL calls are given a meaning here.
 */
final class CamelModel {
  private static final String LIBRARY = "camel";
  /** The library of a call made with the {@code camel-ahc} component. */
  private static final String AHC = "camel-ahc";
  private static final String CAMEL = "org/apache/camel/";
  private static final String MODEL = CAMEL + "model/";
  private static final String REST = MODEL + "rest/RestDefinition";
  private static final String CONTEXT = CAMEL + "CamelContext";
  private static final String HTTP_METHOD = "CamelHttpMethod";
  /** The field of a route that names the call whose response is the body of the exchange. */
  private static final String ANSWER = "answer";
  /** Steps after which the body is no longer the response as it came. */
  private static final Set<String> NEW_BODY_STEPS =
      Set.of(
          "bean", "script", "split", "aggregate", "choice", "when", "otherwise", "end",
          "endChoice", "multicast", "recipientList", "routingSlip", "dynamicRouter",
          "loadBalance", "onException", "onCompletion", "doCatch", "doFinally", "claimCheck");
  private static final Set<String> ENDPOINT_STEPS =
      Set.of("to", "toD", "enrich", "pollEnrich", "wireTap", "inOut", "inOnly");
  private static final Set<String> BODY_STEPS = Set.of("setBody", "transform", "marshal");
  private static final Set<String> DYNAMIC_HEADERS =
      Set.of("CamelHttpUri", "CamelHttpPath", "CamelHttpQuery");
  /** A header, property or variable named in the simple language, as a path variable. */
  private static final java.util.regex.Pattern SIMPLE_VARIABLE =
      java.util.regex.Pattern.compile(
          "\\$(?:simple)?\\{(?:in\\.)?(?:header|headers|exchangeProperty|variable)\\.([\\w-]+)}");

  /** Options of the endpoint itself: they are not sent to the server. */
  private static final Set<String> OPTIONS =
      Set.of(
          "bridgeEndpoint", "throwExceptionOnFailure", "httpMethod", "copyHeaders",
          "disableStreamCache", "followRedirects", "okStatusCodeRange", "connectionClose",
          "authMethod", "authUsername", "authPassword", "authDomain", "authHost",
          "proxyHost", "proxyPort", "proxyAuthMethod", "proxyAuthUsername", "proxyAuthPassword",
          "connectTimeout", "socketTimeout", "headerFilterStrategy", "transferException",
          "skipRequestHeaders", "skipResponseHeaders", "mapHttpMessageBody",
          "mapHttpMessageHeaders", "mapHttpMessageFormUrlEncodedBody", "useSystemProperties",
          "clearExpiredCookies", "cookieStore", "cookieHandler", "lazyStartProducer");

  /** Options of an {@code ahc} endpoint, besides those above. */
  private static final Set<String> AHC_OPTIONS =
      Set.of("binding", "client", "clientConfig", "sslContextParameters", "bufferSize");

  private CamelModel() {}

  /** The library a call to the URI is recorded with. */
  static String library(String uri) {
    return startsWithScheme(uri.trim(), "ahc") ? AHC : LIBRARY;
  }

  private static Obj ofLibrary(Obj request, String uri) {
    return library(uri).equals(AHC)
        ? request.with("library", new Value.Constant(AHC))
        : request;
  }

  static boolean handles(Engine engine, Invocation call) {
    if (call.owner().startsWith(CAMEL)) {
      return true;
    }
    if (!Type.getReturnType(call.descriptor()).getDescriptor().startsWith("L" + CAMEL)) {
      return false;
    }
    // A method of the project that returns a Camel type is followed, not modelled.
    Optional<Member> declared =
        engine.classes().method(call.owner(), call.name(), call.descriptor());
    return declared.isEmpty() || !engine.classes().isProject(declared.get().owner().name);
  }

  static Value invoke(Engine engine, Invocation call) {
    String owner = call.owner();
    String name = call.name();
    if (owner.equals(ClientTypes.PRODUCER_TEMPLATE)) {
      return template(engine, call);
    }
    if (owner.equals(ClientTypes.FLUENT_TEMPLATE)) {
      return fluent(engine, call);
    }
    if (owner.equals(CONTEXT) && name.startsWith("create") && name.endsWith("ProducerTemplate")) {
      return call.allocate(Models.client("client", LIBRARY), "");
    }
    if (owner.equals(REST) || CamelRest.isParameter(owner)
        || (call.target() != null && call.target().kind().equals("camelRest"))) {
      return CamelRest.invoke(engine, call);
    }
    if (name.equals("rest") && returns(call, REST)) {
      return CamelRest.start(engine, call);
    }
    return route(engine, call);
  }

  private static boolean returns(Invocation call, String type) {
    return Type.getReturnType(call.descriptor()).getInternalName().equals(type);
  }

  // Routes.

  private static Value route(Engine engine, Invocation call) {
    String name = call.name();
    Obj target = call.target();
    boolean routeCall =
        call.owner().startsWith(MODEL) || (target != null && target.kind().equals("camelRoute"));
    if ((name.equals("from") || name.equals("fromF")) && returns(call, MODEL + "RouteDefinition")) {
      return call.allocate(Obj.of("camelRoute", TypeRef.OBJECT), "");
    }
    if (name.equals("constant") || name.equals("simple")) {
      String text = Value.string(call.arg(0));
      if (text != null && !text.contains("${")) {
        return call.allocate(
            Obj.of("camelValue", TypeRef.OBJECT).with("value", call.arg(0)), "");
      }
      return null;
    }
    if (!routeCall) {
      return null;
    }
    Obj route = target == null ? Obj.of("camelRoute", TypeRef.OBJECT) : target;
    if (ENDPOINT_STEPS.contains(name)) {
      String answer = endpoints(engine, call, route);
      // A wire tap and a one-way send leave the body as it was.
      if (!name.equals("wireTap") && !name.equals("inOnly")) {
        route = answered(route, answer);
      }
    } else if (name.equals("setHeader") && call.args().size() == 2) {
      route = header(call, route);
    } else if (BODY_STEPS.contains(name)) {
      route = answered(route, null)
          .with("body", new Value.Unknown("the body of a Camel route", false));
    } else if (name.equals("json") && call.owner().endsWith("/DataFormatClause")) {
      unmarshalled(engine, call, route);
      route = answered(route, null);
    } else if (name.equals("process") && call.args().size() == 1) {
      processed(engine, call, route);
      route = answered(route, null);
    } else if (NEW_BODY_STEPS.contains(name)) {
      route = answered(route, null);
    }
    if (target == null) {
      return null;
    }
    call.state().update(call.receiver(), route);
    return call.receiver();
  }

  private static Obj answered(Obj route, String key) {
    return key == null && route.field(ANSWER) == null
        ? route
        : route.with(ANSWER, new Value.Constant(key));
  }

  /** {@code unmarshal().json(Type.class)} names the type of the response. */
  private static void unmarshalled(Engine engine, Invocation call, Obj route) {
    for (int i = 0; i < call.args().size(); i++) {
      if (call.arg(i) instanceof Value.TypeValue type
          && call.parameterType(i).name().equals("java/lang/Class")) {
        engine.parsed(Value.string(route.field(ANSWER)), type.type());
        return;
      }
    }
  }

  /** A processor of the project reads the response from the exchange. */
  private static void processed(Engine engine, Invocation call, Obj route) {
    String key = Value.string(route.field(ANSWER));
    if (key != null) {
      TypeRef exchange = TypeRef.of(CAMEL + "Exchange");
      engine.accept(call, call.arg(0), "process", new Value.Typed(exchange, null, false, key));
    }
  }

  private static Obj header(Invocation call, Obj route) {
    String header = Value.string(call.arg(0));
    if (header == null) {
      return route;
    }
    Obj value = call.state().object(call.arg(1));
    String text =
        value != null && value.kind().equals("camelValue") ? Value.string(value.field("value")) : null;
    if (header.equals(HTTP_METHOD)) {
      return text == null
          ? route.with("method", new Value.Unknown("the HTTP method is set at run time", false))
          : route.with("method", new Value.EnumValue(text.toUpperCase(Locale.ROOT)));
    }
    if (DYNAMIC_HEADERS.contains(header)) {
      return route.with("dynamic", new Value.Constant(header));
    }
    return header.startsWith("Camel")
        ? route
        : route.header(header, new Value.Typed(TypeRef.STRING, null, false));
  }

  /** The endpoint URIs a step names: its String arguments, one per element of an array. */
  private static List<Value> uris(Invocation call) {
    Type[] types = Type.getArgumentTypes(call.descriptor());
    List<Value> uris = new ArrayList<>();
    for (int i = 0; i < types.length; i++) {
      String type = types[i].getDescriptor();
      if (type.equals("Ljava/lang/String;")) {
        uris.add(call.arg(i));
      } else if (type.equals("[Ljava/lang/String;")) {
        uris.addAll(call.elements(i));
      }
    }
    return uris;
  }

  // Endpoints.

  /**
   * Records the HTTP calls of the URIs of a step; other schemes are not HTTP calls. Returns the
   * key of the call whose response is the body after the step, or null.
   */
  static String endpoints(Engine engine, Invocation call, Obj route) {
    String answer = Value.string(route.field(ANSWER));
    for (Value uri : uris(call)) {
      String key = endpoint(engine, call, route, uri);
      String text = Value.string(uri);
      if (key != null || text == null || !text.startsWith("log:") && !text.startsWith("mock:")) {
        answer = key;
      }
    }
    return answer;
  }

  private static String endpoint(Engine engine, Invocation call, Obj route, Value uri) {
    Obj request = Models.client("request", LIBRARY);
    Optional<Provider> component = engine.injection().componentProvider();
    if (component.isPresent()) {
      request = component.get().applyTo(request);
    }
    for (var field : route.fields().entrySet()) {
      request = request.with(field.getKey(), field.getValue());
    }
    return emit(engine, call, request.headersFrom(route), uri, null);
  }

  /**
   * Records the call of a URI and returns the key of the record, or null when the URI is not an
   * HTTP call or cannot be read.
   *
   * @param method the HTTP method the caller knows, or null
   */
  private static String emit(Engine engine, Invocation call, Obj request, Value uri, Value method) {
    String text = Value.string(uri);
    if (text == null) {
      String prefix = prefix(uri);
      boolean other =
          !prefix.isEmpty() && !startsWithScheme(prefix, "http") && !startsWithScheme(prefix, "https")
              && !startsWithScheme(prefix, "ahc")
              && !prefix.startsWith("{{") && !prefix.startsWith("$");
      if (!other) {
        engine.unresolved(call, ofLibrary(request, prefix), "the Camel URI is built at run time");
      }
      return null;
    }
    Optional<String> resolved = engine.config().resolvePlaceholders(text);
    if (resolved.isEmpty()) {
      engine.unresolved(call, request, "a configuration key of the Camel URI is missing");
      return null;
    }
    request = ofLibrary(request, resolved.get());
    Reading reading = read(resolved.get().trim(), request.field("dynamic") != null);
    if (reading.problem() != null) {
      engine.unresolved(call, request, reading.problem());
      return null;
    }
    if (reading.target() == null) {
      return null;
    }
    String verb = reading.target().verb();
    request = request.with("uri", new Value.Constant(reading.target().uri()));
    if (verb != null) {
      request = request.with("method", new Value.EnumValue(verb));
    } else if (method != null) {
      request = request.with("method", method);
    } else if (request.field("method") == null) {
      request =
          request.with(
              "method", new Value.EnumValue(request.field("body") == null ? "GET" : "POST"));
    }
    return engine.emit(call, request);
  }

  /** An HTTP endpoint URI without the options of the endpoint itself, and the method it names. */
  record Target(String uri, String verb) {}

  /**
   * What a URI text gives: an HTTP target, or the reason it cannot be read; both null when the
   * URI is not an HTTP call.
   */
  record Reading(Target target, String problem) {}

  /**
   * Reads a Camel endpoint URI (placeholders already resolved, trimmed).
   *
   * @param dynamic whether a header of the route sets the URI or the path at run time
   */
  static Reading read(String uriText, boolean dynamic) {
    String text = uriText;
    boolean ahc = startsWithScheme(text, "ahc");
    if (ahc) {
      // ahc:http://host/path, or ahc:host/path for plain HTTP.
      String rest = text.substring("ahc:".length());
      text =
          startsWithScheme(rest, "http") || startsWithScheme(rest, "https")
              ? rest
              : "http://" + rest.replaceFirst("^//", "");
    }
    boolean http = startsWithScheme(text, "http") || startsWithScheme(text, "https");
    boolean simple = text.contains("${") || text.contains("$simple{");
    if (!http) {
      boolean language = simple && (text.startsWith("${") || text.startsWith("$simple{"));
      return new Reading(null, language ? "the Camel URI uses the simple language" : null);
    }
    if (simple) {
      // A header in the path is a variable of the path; anything else is computed at run time.
      int authority = text.indexOf('/', Math.max(text.indexOf("//") + 2, 0));
      String converted = SIMPLE_VARIABLE.matcher(text).replaceAll("{$1}");
      if (authority < 0 || text.indexOf("${") >= 0 && text.indexOf("${") < authority
          || converted.contains("${") || converted.contains("$simple{")) {
        return new Reading(null, "the Camel URI uses the simple language");
      }
      text = converted;
    }
    if (dynamic) {
      return new Reading(null, "the URI or the path is set in a header");
    }
    text = text.replaceFirst("^(?i)(https?):(?!//)", "$1://");
    int question = text.indexOf('?');
    String base = question < 0 ? text : text.substring(0, question);
    List<String> kept = new ArrayList<>();
    String verb = null;
    if (question >= 0) {
      for (String pair : text.substring(question + 1).split("&")) {
        String name = pair.contains("=") ? pair.substring(0, pair.indexOf('=')) : pair;
        if (name.equals("httpMethod") && pair.contains("=")) {
          verb = pair.substring(pair.indexOf('=') + 1).toUpperCase(Locale.ROOT);
        }
        boolean ofAhc =
            ahc && (AHC_OPTIONS.contains(name)
                || name.startsWith("client.") || name.startsWith("clientConfig."));
        if (!pair.isEmpty() && !ofAhc && !OPTIONS.contains(name)
            && !name.startsWith("httpClient.")) {
          kept.add(pair);
        }
      }
    }
    return new Reading(
        new Target(kept.isEmpty() ? base : base + "?" + String.join("&", kept), verb), null);
  }

  /** The text known before the first computed part of a URI. */
  private static String prefix(Value uri) {
    StringBuilder known = new StringBuilder();
    if (uri instanceof Value.Text text) {
      for (Value.Part part : text.parts()) {
        if (!(part instanceof Value.Literal literal)) {
          break;
        }
        known.append(literal.text());
      }
    }
    return known.toString();
  }

  private static boolean startsWithScheme(String text, String scheme) {
    return text.regionMatches(true, 0, scheme + ":", 0, scheme.length() + 1);
  }

  // Producer templates.

  private static Value template(Engine engine, Invocation call) {
    String name = call.name();
    boolean sends =
        name.startsWith("send") || name.startsWith("request") || name.startsWith("asyncSend")
            || name.startsWith("asyncRequest");
    Type[] types = Type.getArgumentTypes(call.descriptor());
    if (!sends || types.length == 0 || !types[0].getDescriptor().equals("Ljava/lang/String;")) {
      return null;
    }
    Obj client = call.target();
    Obj request = Models.client("request", LIBRARY);
    if (client != null && client.field("provider") != null) {
      request =
          request
              .with("provider", client.field("provider"))
              .with("external", client.field("external"))
              .with("severity", client.field("severity"));
    } else if (engine.injection().componentProvider().isPresent()) {
      request = engine.injection().componentProvider().get().applyTo(request);
    }
    Value method = null;
    if (name.contains("Body") && types.length > 1) {
      request = request.with("body", call.arg(1));
      method = new Value.EnumValue("POST");
    }
    if (name.contains("Header") && types.length > 3 && Value.string(call.arg(2)) != null) {
      String header = Value.string(call.arg(2));
      if (header.equals(HTTP_METHOD)) {
        String verb = Value.string(call.arg(3));
        method = verb == null ? new Value.Unknown("the HTTP method is set at run time", false) : new Value.EnumValue(verb.toUpperCase(Locale.ROOT));
      } else if (!header.startsWith("Camel")) {
        request = request.header(header, call.arg(3));
      }
    }
    String key = emit(engine, call, request, call.arg(0), method);
    for (int i = 0; i < types.length; i++) {
      if (types[i].getDescriptor().equals("Ljava/lang/Class;")) {
        engine.response(key, engine.responseType(call.state(), call.arg(i)));
      }
    }
    return reply(call, key);
  }

  /** The reply of a producer template, which holds the response of the call. */
  private static Value reply(Invocation call, String key) {
    boolean parametric = call.receiver() != null && Value.parametric(call.receiver());
    return new Value.Typed(call.returnType(), null, parametric, key);
  }

  private static Value fluent(Engine engine, Invocation call) {
    String name = call.name();
    Obj target = call.target();
    if (target == null) {
      return null;
    }
    switch (name) {
      case "to" -> {
        Obj request = Models.client("fluent", LIBRARY).with("uri", call.arg(0));
        for (String field : List.of("provider", "external", "severity")) {
          if (target.field(field) != null) {
            request = request.with(field, target.field(field));
          }
        }
        return call.allocate(request, "");
      }
      case "withBody" -> {
        call.state().update(call.receiver(), target.with("body", call.arg(0)));
        return call.receiver();
      }
      case "withHeader" -> {
        String header = Value.string(call.arg(0));
        Obj changed = target;
        if (header != null && header.equals(HTTP_METHOD)) {
          String verb = Value.string(call.arg(1));
          changed = target.with("method", verb == null ? new Value.Unknown("the HTTP method is set at run time", false) : new Value.EnumValue(verb.toUpperCase(Locale.ROOT)));
        } else if (header != null && !header.startsWith("Camel")) {
          changed = target.header(header, call.arg(1));
        }
        call.state().update(call.receiver(), changed);
        return call.receiver();
      }
      case "send", "request", "asyncSend", "asyncRequest" -> {
        if (target.field("uri") == null) {
          return null;
        }
        Obj request = Models.client("request", LIBRARY);
        for (String field : List.of("provider", "external", "severity", "body", "method")) {
          if (target.field(field) != null) {
            request = request.with(field, target.field(field));
          }
        }
        String key = emit(engine, call, request.headersFrom(target), target.field("uri"), null);
        if (call.parameterType(0).name().equals("java/lang/Class")) {
          engine.response(key, engine.responseType(call.state(), call.arg(0)));
        }
        return reply(call, key);
      }
      default -> {
        return null;
      }
    }
  }

  /** The path of a REST DSL operation. */
  static String join(Engine engine, String... parts) {
    List<String> resolved = new ArrayList<>();
    for (String part : parts) {
      resolved.add(engine.config().resolvePlaceholders(part).orElse(part));
    }
    return Mappings.join(resolved.toArray(String[]::new));
  }
}
