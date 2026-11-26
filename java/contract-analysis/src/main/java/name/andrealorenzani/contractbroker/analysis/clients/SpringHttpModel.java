// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;

/** Spring's {@code HttpHeaders}, {@code HttpEntity} and {@code HttpMethod}. */
final class SpringHttpModel {
  static final String HEADERS = "org/springframework/http/HttpHeaders";
  static final String ENTITY = "org/springframework/http/HttpEntity";
  static final String METHOD = "org/springframework/http/HttpMethod";

  private SpringHttpModel() {}

  static boolean handles(String owner) {
    return owner.equals(HEADERS) || owner.equals(ENTITY) || owner.equals(METHOD);
  }

  static Obj headers() {
    return Obj.of("headers", TypeRef.of(HEADERS));
  }

  static Value invoke(Invocation call) {
    return switch (call.owner()) {
      case HEADERS -> header(call);
      case ENTITY -> entity(call);
      default -> method(call);
    };
  }

  private static Value method(Invocation call) {
    if (call.name().equals("valueOf") || call.name().equals("resolve")) {
      String name = Value.string(call.arg(0));
      return name != null
          ? new Value.EnumValue(name)
          : new Value.Unknown("a computed HTTP method", Value.parametric(call.arg(0)));
    }
    return null;
  }

  private static Value header(Invocation call) {
    String name = call.name();
    if (name.equals("<init>")) {
      call.state().update(call.receiver(), headers());
      return Value.NONE;
    }
    Obj target = call.target();
    if (target == null || !target.kind().equals("headers")) {
      return null;
    }
    String header = null;
    Value value = call.args().isEmpty() ? Value.NONE : call.arg(0);
    switch (name) {
      case "set", "add" -> {
        header = Value.string(call.arg(0));
        value = call.arg(1);
      }
      case "setContentType" -> header = "Content-Type";
      case "setAccept" -> header = "Accept";
      case "setBearerAuth", "setBasicAuth" -> {
        header = "Authorization";
        value = new Value.Typed(TypeRef.STRING, "authorization", false);
      }
      case "setIfMatch" -> header = "If-Match";
      case "setIfNoneMatch" -> header = "If-None-Match";
      default -> {
        return null;
      }
    }
    if (header != null) {
      call.state().update(call.receiver(), target.header(header, value));
    }
    return Value.NONE;
  }

  /** A request entity: an optional body and optional headers, in this order. */
  private static Value entity(Invocation call) {
    if (!call.name().equals("<init>")) {
      return null;
    }
    Obj entity = Obj.of("entity", TypeRef.of(ENTITY));
    for (int i = 0; i < call.args().size(); i++) {
      Value argument = call.arg(i);
      Obj object = call.state().object(argument);
      String declared = call.parameterType(i).name();
      if (declared.equals(HEADERS) || declared.endsWith("/MultiValueMap")) {
        if (object != null && object.kind().equals("headers")) {
          entity = entity.headersFrom(object);
        }
      } else if (declared.equals("java/lang/Object")) {
        if (object != null && object.kind().equals("headers")) {
          entity = entity.headersFrom(object);
        } else {
          entity = entity.with("body", argument);
        }
      }
    }
    call.state().update(call.receiver(), entity);
    return Value.NONE;
  }
}
