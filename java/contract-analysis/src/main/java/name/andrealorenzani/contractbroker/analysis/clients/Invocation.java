// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;
import org.objectweb.asm.Type;

/**
 * A method call met during the evaluation.
 *
 * @param receiver null for a static call
 * @param instruction position of the call in the method
 */
record Invocation(
    Frame frame,
    State state,
    int instruction,
    String owner,
    String name,
    String descriptor,
    Value receiver,
    List<Value> args) {

  Value arg(int index) {
    return index < args.size()
        ? args.get(index)
        : new Value.Unknown("a missing argument", false);
  }

  TypeRef parameterType(int index) {
    Type[] types = Type.getArgumentTypes(descriptor);
    return index < types.length ? TypeRef.of(types[index]) : TypeRef.OBJECT;
  }

  TypeRef returnType() {
    return TypeRef.of(Type.getReturnType(descriptor));
  }

  /** The object the call is made on, if it is known. */
  Obj target() {
    return state.object(receiver);
  }

  /** The values of a varargs or collection argument; a single value stands for itself. */
  List<Value> elements(int index) {
    Value value = arg(index);
    Obj object = state.object(value);
    return object != null && (object.kind().equals("array") || object.kind().equals("list"))
        ? object.items()
        : List.of(value);
  }

  /** A new object named after this place. */
  Value allocate(String kind, TypeRef type, String suffix) {
    return state.allocate(
        frame.path() + ":" + instruction + suffix, Obj.of(kind, type));
  }

  Value allocate(Obj object, String suffix) {
    return state.allocate(frame.path() + ":" + instruction + suffix, object);
  }
}
