// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Local variables, operand stack and objects at one point of a method. */
final class State {
  /** A stack entry with its size in slots (2 for long and double). */
  record Slot(Value value, int size) {}

  final Map<Integer, Value> locals;
  final List<Slot> stack;
  final Map<String, Obj> heap;

  State(Map<Integer, Value> locals, List<Slot> stack, Map<String, Obj> heap) {
    this.locals = locals;
    this.stack = stack;
    this.heap = heap;
  }

  State() {
    this(new HashMap<>(), new ArrayList<>(), new HashMap<>());
  }

  State copy() {
    return new State(new HashMap<>(locals), new ArrayList<>(stack), new HashMap<>(heap));
  }

  void push(Value value) {
    stack.add(new Slot(value, 1));
  }

  void push(Value value, int size) {
    stack.add(new Slot(value, size));
  }

  Slot popSlot() {
    // Only a damaged class file empties the stack; the evaluation goes on with an unknown value.
    return stack.isEmpty()
        ? new Slot(new Value.Unknown("unreadable code", false), 1)
        : stack.remove(stack.size() - 1);
  }

  Value pop() {
    return popSlot().value();
  }

  Obj object(Value value) {
    return value instanceof Value.Ref ref ? heap.get(ref.id()) : null;
  }

  Value allocate(String id, Obj object) {
    heap.put(id, object);
    return new Value.Ref(id);
  }

  void update(Value value, Obj object) {
    if (value instanceof Value.Ref ref) {
      heap.put(ref.id(), object);
    }
  }

  /** Adds another state to this one; true when something changed. */
  boolean merge(State other) {
    boolean changed = false;
    for (var entry : other.locals.entrySet()) {
      Value current = locals.get(entry.getKey());
      Value merged = current == null ? entry.getValue() : Value.merge(current, entry.getValue());
      if (!merged.equals(current)) {
        locals.put(entry.getKey(), merged);
        changed = true;
      }
    }
    for (int i = 0; i < Math.min(stack.size(), other.stack.size()); i++) {
      Slot current = stack.get(i);
      Value merged = Value.merge(current.value(), other.stack.get(i).value());
      if (!merged.equals(current.value())) {
        stack.set(i, new Slot(merged, current.size()));
        changed = true;
      }
    }
    for (var entry : other.heap.entrySet()) {
      Obj current = heap.get(entry.getKey());
      Obj merged = current == null ? entry.getValue() : current.merge(entry.getValue());
      if (!merged.equals(current)) {
        heap.put(entry.getKey(), merged);
        changed = true;
      }
    }
    return changed;
  }
}
