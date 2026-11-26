// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;

/** URI builders: Spring's {@code UriComponentsBuilder} and {@code UriBuilder}, OkHttp's HttpUrl. */
final class UriModel {
  private UriModel() {}

  static boolean handles(String owner) {
    return owner.startsWith("org/springframework/web/util/Uri")
        || owner.equals("org/springframework/web/util/DefaultUriBuilderFactory")
        || owner.startsWith("okhttp3/HttpUrl");
  }

  static Obj builder() {
    return Obj.of("uri", TypeRef.of("java/net/URI"));
  }

  static Value invoke(Invocation call) {
    if (call.owner().endsWith("/DefaultUriBuilderFactory")) {
      if (call.name().equals("<init>")) {
        Obj factory = Obj.of("uriFactory", TypeRef.OBJECT);
        if (!call.args().isEmpty()) {
          factory = factory.with("base", call.arg(0));
        }
        call.state().update(call.receiver(), factory);
        return Value.NONE;
      }
      return null;
    }
    String name = call.name();
    if (name.equals("<init>")) {
      call.state().update(call.receiver(), builder());
      return Value.NONE;
    }
    Obj target = call.target();
    if (name.startsWith("from") || name.equals("newInstance") || name.equals("parse")
        || name.equals("get") || name.equals("toHttpUrl")) {
      if (target == null || !target.kind().equals("uri")) {
        Obj made = builder();
        if (name.equals("fromPath")) {
          made = made.item(call.arg(0));
        } else if (!call.args().isEmpty()) {
          made = made.with("base", call.arg(0));
        }
        return call.allocate(made, "");
      }
    }
    if (target == null || !target.kind().equals("uri")) {
      return null;
    }
    switch (name) {
      case "scheme" -> target = target.with("scheme", call.arg(0));
      case "host" -> {
        Value scheme = target.field("scheme") != null
            ? target.field("scheme")
            : new Value.Constant("http");
        target =
            target.with(
                "base",
                Models.concat(
                    call.state(), List.of(scheme, new Value.Constant("://"), call.arg(0))));
      }
      case "path", "replacePath", "encodedPath" -> {
        if (name.equals("replacePath")) {
          target = target.items(List.of());
        }
        target = target.item(call.arg(0));
      }
      case "pathSegment", "addPathSegment", "addPathSegments", "addEncodedPathSegment",
          "addEncodedPathSegments" -> {
        for (Value segment : call.elements(0)) {
          target =
              target.item(
                  Models.concat(call.state(), List.of(new Value.Constant("/"), segment)));
        }
      }
      case "queryParam", "queryParamIfPresent", "replaceQueryParam", "addQueryParameter",
          "addEncodedQueryParameter", "setQueryParameter" -> {
        String key = Value.string(call.arg(0));
        if (key == null) {
          target = target.with("computedQuery", call.arg(0));
        } else {
          List<Value> values = call.elements(1);
          target =
              target.query(
                  key, values.isEmpty() ? new Value.Unknown("no value", false) : values.get(0));
        }
      }
      case "buildAndExpand", "expand", "build" -> {
        if (!call.args().isEmpty() && !call.parameterType(0).name().equals("boolean")) {
          target = target.with("vars", call.arg(0));
        }
      }
      case "toString", "toUriString", "toUri", "uri", "url", "encode", "newBuilder", "clone",
          "cloneBuilder", "port", "query", "fragment", "replaceQuery", "queryParams", "userInfo",
          "uriVariables", "encodedQuery", "username", "password", "encodedFragment" -> {
        // The builder itself keeps standing for the URL.
      }
      default -> {
        return null;
      }
    }
    call.state().update(call.receiver(), target);
    return call.receiver();
  }
}
