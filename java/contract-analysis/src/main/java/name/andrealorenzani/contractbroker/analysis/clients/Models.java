// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.List;

/** Shared pieces of the library models. */
final class Models {
  private Models() {}

  /** The concatenation of values, as a constant when everything is known. */
  static Value concat(State state, List<Value> values) {
    List<Value.Part> parts = new ArrayList<>();
    for (Value value : values) {
      parts.addAll(parts(state, value));
    }
    return text(parts);
  }

  static Value text(List<Value.Part> parts) {
    StringBuilder known = new StringBuilder();
    for (Value.Part part : parts) {
      if (!(part instanceof Value.Literal literal)) {
        return new Value.Text(List.copyOf(parts));
      }
      known.append(literal.text());
    }
    return new Value.Constant(known.toString());
  }

  /** The parts of a value used inside a text. */
  static List<Value.Part> parts(State state, Value value) {
    if (value instanceof Value.Constant constant) {
      return List.of(new Value.Literal(String.valueOf(constant.value())));
    }
    if (value instanceof Value.Text text) {
      return text.parts();
    }
    if (value instanceof Value.Typed typed) {
      return List.of(
          new Value.Hole(typed.type(), typed.name(), typed.parametric(), null, false));
    }
    if (value instanceof Value.EnumValue constant) {
      return List.of(new Value.Literal(constant.name()));
    }
    if (value instanceof Value.Unknown unknown) {
      return List.of(
          new Value.Hole(null, null, unknown.parametric(), unknown.reason(), false));
    }
    Obj object = state.object(value);
    if (object != null && object.kind().equals("text")) {
      return parts(state, concat(state, object.items()));
    }
    if (object != null && object.kind().equals("uri") && object.items().isEmpty()
        && object.query().isEmpty() && object.field("base") != null) {
      return parts(state, object.field("base"));
    }
    if (object != null) {
      return List.of(new Value.Hole(object.type(), null, false, null, false));
    }
    return List.of(new Value.Hole(null, null, false, "a value that is not a text", false));
  }

  /** A client or builder object of a library. */
  static Obj client(String kind, String library) {
    return Obj.of(kind, TypeRef.OBJECT).with("library", new Value.Constant(library));
  }

  static boolean isNull(Value value) {
    return value instanceof Value.Constant constant && constant.value() == null;
  }

  /** The value a typed method returns when the library model knows nothing special. */
  static Value runtime(Invocation call) {
    return new Value.Typed(
        call.returnType(),
        null,
        Value.parametric(call.receiver() == null ? Value.NONE : call.receiver()));
  }
}
