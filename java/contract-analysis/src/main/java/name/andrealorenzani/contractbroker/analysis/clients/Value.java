// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;
import org.objectweb.asm.Handle;

/**
 * What is statically known about a value of the analysed code.
 *
 * <p>"Parametric" values depend on a parameter of the method the evaluation started from: a caller
 * may know more about them.
 */
sealed interface Value {
  /** The result of a handled call that returns nothing. */
  Value NONE = new Constant(null);

  /** A constant: String, Integer, Long, Boolean or null. */
  record Constant(Object value) implements Value {}

  /** A text with parts known only at run time. */
  record Text(List<Part> parts) implements Value {}

  /**
   * A run-time value of a known type.
   *
   * @param site the key of the call whose response body this value holds, or null
   */
  record Typed(TypeRef type, String name, boolean parametric, String site) implements Value {
    Typed(TypeRef type, String name, boolean parametric) {
      this(type, name, parametric, null);
    }
  }

  /** Nothing is known; the reason is shown to the user. */
  record Unknown(String reason, boolean parametric) implements Value {}

  /** A class literal or a generic type token. */
  record TypeValue(TypeRef type) implements Value {}

  /** A constant of an enum-like class, such as an HTTP method. */
  record EnumValue(String name) implements Value {}

  /** A reference to an object of the evaluation. */
  record Ref(String id) implements Value {}

  /** A lambda or method reference with its captured values. */
  record Lambda(Handle handle, List<Value> captured) implements Value {}

  /** A part of a text. */
  sealed interface Part {}

  /** Known characters. */
  record Literal(String text) implements Part {}

  /**
   * A value inside a text.
   *
   * @param reason why nothing is known about it, or null for a run-time value
   * @param template whether it is a variable of a URI template, such as {@code {id}}
   */
  record Hole(TypeRef type, String name, boolean parametric, String reason, boolean template)
      implements Part {}

  static boolean parametric(Value value) {
    if (value instanceof Typed typed) {
      return typed.parametric();
    }
    if (value instanceof Unknown unknown) {
      return unknown.parametric();
    }
    if (value instanceof Text text) {
      return text.parts().stream().anyMatch(p -> p instanceof Hole hole && hole.parametric());
    }
    return false;
  }

  /** The string of a constant, else null. */
  static String string(Value value) {
    return value instanceof Constant constant && constant.value() instanceof String text
        ? text
        : null;
  }

  /** The value where two paths of the code meet. */
  static Value merge(Value first, Value second) {
    if (first.equals(second)) {
      return first;
    }
    boolean parametric = parametric(first) || parametric(second);
    if (first instanceof Unknown unknown) {
      return new Unknown(unknown.reason(), parametric);
    }
    return new Unknown("the value depends on the path taken through the code", parametric);
  }
}
