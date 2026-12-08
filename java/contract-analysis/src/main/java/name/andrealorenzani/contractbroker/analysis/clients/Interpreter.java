// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.InsnList;
import org.objectweb.asm.tree.IntInsnNode;
import org.objectweb.asm.tree.InvokeDynamicInsnNode;
import org.objectweb.asm.tree.JumpInsnNode;
import org.objectweb.asm.tree.LabelNode;
import org.objectweb.asm.tree.LdcInsnNode;
import org.objectweb.asm.tree.LocalVariableNode;
import org.objectweb.asm.tree.LookupSwitchInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.MultiANewArrayInsnNode;
import org.objectweb.asm.tree.TableSwitchInsnNode;
import org.objectweb.asm.tree.TryCatchBlockNode;
import org.objectweb.asm.tree.TypeInsnNode;
import org.objectweb.asm.tree.VarInsnNode;

/**
 * Evaluates the bytecode of one method on symbolic values, following every branch until the values
 * no longer change. Nothing is executed.
 */
final class Interpreter {
  /** A block is not visited more often than this. */
  private static final int MAX_VISITS = 40;

  /** What the method returns, and the objects as they are afterwards. */
  record Outcome(Value result, Map<String, Obj> heap) {}

  private final Engine engine;
  private final Frame frame;
  private final MethodNode method;
  private final InsnList instructions;
  private Value result;
  private Map<String, Obj> finalHeap;

  Interpreter(Engine engine, Frame frame) {
    this.engine = engine;
    this.frame = frame;
    this.method = frame.member().method();
    this.instructions = method.instructions;
  }

  /**
   * Runs the method.
   *
   * @param arguments the receiver (for an instance method) followed by the parameters
   * @param heap the objects known to the caller
   */
  Outcome run(List<Value> arguments, Map<String, Obj> heap) {
    State entry = new State();
    entry.heap.putAll(heap);
    Type[] types = Type.getArgumentTypes(method.desc);
    int slot = 0;
    int index = 0;
    if ((method.access & Opcodes.ACC_STATIC) == 0 && !arguments.isEmpty()) {
      entry.locals.put(slot++, arguments.get(index++));
    }
    for (Type type : types) {
      if (index < arguments.size()) {
        entry.locals.put(slot, arguments.get(index++));
      }
      slot += type.getSize();
    }
    if (instructions.size() > 0) {
      evaluate(entry);
    }
    return new Outcome(
        result == null ? Value.NONE : result, finalHeap == null ? entry.heap : finalHeap);
  }

  private void evaluate(State entry) {
    TreeSet<Integer> leaders = leaders();
    Map<Integer, State> incoming = new HashMap<>();
    Map<Integer, Integer> visits = new HashMap<>();
    Deque<Integer> queue = new ArrayDeque<>();
    incoming.put(0, entry);
    queue.add(0);
    while (!queue.isEmpty()) {
      int start = queue.poll();
      if (visits.merge(start, 1, Integer::sum) > MAX_VISITS) {
        continue;
      }
      State state = incoming.get(start).copy();
      Integer next = leaders.higher(start);
      int end = next == null ? instructions.size() : next;
      handlers(start, end, state, incoming, queue);
      boolean falls = true;
      for (int i = start; i < end && falls; i++) {
        AbstractInsnNode instruction = instructions.get(i);
        falls = step(instruction, i, state);
        for (int target : targets(instruction)) {
          flow(target, state, incoming, queue);
        }
      }
      if (falls && end < instructions.size()) {
        flow(end, state, incoming, queue);
      }
    }
  }

  private static void flow(
      int target, State state, Map<Integer, State> incoming, Deque<Integer> queue) {
    State known = incoming.get(target);
    if (known == null) {
      incoming.put(target, state.copy());
      queue.add(target);
    } else if (known.merge(state) && !queue.contains(target)) {
      queue.add(target);
    }
  }

  private void handlers(
      int start, int end, State state, Map<Integer, State> incoming, Deque<Integer> queue) {
    for (TryCatchBlockNode block : method.tryCatchBlocks) {
      if (instructions.indexOf(block.start) < end && instructions.indexOf(block.end) > start) {
        State handler = state.copy();
        handler.stack.clear();
        handler.push(new Value.Unknown("an exception", false));
        flow(instructions.indexOf(block.handler), handler, incoming, queue);
      }
    }
  }

  private List<Integer> targets(AbstractInsnNode instruction) {
    List<LabelNode> labels = new ArrayList<>();
    if (instruction instanceof JumpInsnNode jump) {
      labels.add(jump.label);
    } else if (instruction instanceof TableSwitchInsnNode table) {
      labels.addAll(table.labels);
      labels.add(table.dflt);
    } else if (instruction instanceof LookupSwitchInsnNode lookup) {
      labels.addAll(lookup.labels);
      labels.add(lookup.dflt);
    }
    return labels.stream().map(instructions::indexOf).toList();
  }

  private TreeSet<Integer> leaders() {
    TreeSet<Integer> leaders = new TreeSet<>();
    leaders.add(0);
    for (int i = 0; i < instructions.size(); i++) {
      AbstractInsnNode instruction = instructions.get(i);
      List<Integer> targets = targets(instruction);
      leaders.addAll(targets);
      if (!targets.isEmpty() && i + 1 < instructions.size()) {
        leaders.add(i + 1);
      }
    }
    for (TryCatchBlockNode block : method.tryCatchBlocks) {
      leaders.add(instructions.indexOf(block.handler));
    }
    return leaders;
  }

  private Value unknown(String reason) {
    return new Value.Unknown(reason, false);
  }

  private Value computed(State state, int operands, int size) {
    boolean parametric = false;
    for (int i = 0; i < operands; i++) {
      parametric |= Value.parametric(state.pop());
    }
    return new Value.Unknown("a computed value", parametric);
  }

  /** Runs one instruction; false when execution does not continue with the next one. */
  private boolean step(AbstractInsnNode instruction, int index, State state) {
    int opcode = instruction.getOpcode();
    switch (opcode) {
      case -1, Opcodes.NOP, Opcodes.IINC, Opcodes.RET -> {
        if (instruction instanceof org.objectweb.asm.tree.IincInsnNode increment) {
          state.locals.put(increment.var, unknown("a computed value"));
        }
      }
      case Opcodes.ACONST_NULL -> state.push(new Value.Constant(null));
      case Opcodes.ICONST_M1, Opcodes.ICONST_0, Opcodes.ICONST_1, Opcodes.ICONST_2,
          Opcodes.ICONST_3, Opcodes.ICONST_4, Opcodes.ICONST_5 ->
          state.push(new Value.Constant(opcode - Opcodes.ICONST_0));
      case Opcodes.LCONST_0, Opcodes.LCONST_1 ->
          state.push(new Value.Constant((long) (opcode - Opcodes.LCONST_0)), 2);
      case Opcodes.FCONST_0, Opcodes.FCONST_1, Opcodes.FCONST_2 ->
          state.push(new Value.Constant((float) (opcode - Opcodes.FCONST_0)));
      case Opcodes.DCONST_0, Opcodes.DCONST_1 ->
          state.push(new Value.Constant((double) (opcode - Opcodes.DCONST_0)), 2);
      case Opcodes.BIPUSH, Opcodes.SIPUSH ->
          state.push(new Value.Constant(((IntInsnNode) instruction).operand));
      case Opcodes.LDC -> constant(((LdcInsnNode) instruction).cst, state);
      case Opcodes.ILOAD, Opcodes.FLOAD, Opcodes.ALOAD, Opcodes.LLOAD, Opcodes.DLOAD -> {
        int slot = ((VarInsnNode) instruction).var;
        Value value = state.locals.getOrDefault(slot, unknown("an unset variable"));
        state.push(value, opcode == Opcodes.LLOAD || opcode == Opcodes.DLOAD ? 2 : 1);
      }
      case Opcodes.ISTORE, Opcodes.FSTORE, Opcodes.ASTORE, Opcodes.LSTORE, Opcodes.DSTORE -> {
        int slot = ((VarInsnNode) instruction).var;
        state.locals.put(slot, named(state.pop(), slot, index));
      }
      case Opcodes.IALOAD, Opcodes.FALOAD, Opcodes.AALOAD, Opcodes.BALOAD, Opcodes.CALOAD,
          Opcodes.SALOAD -> state.push(computed(state, 2, 1));
      case Opcodes.LALOAD, Opcodes.DALOAD -> state.push(computed(state, 2, 2), 2);
      case Opcodes.IASTORE, Opcodes.LASTORE, Opcodes.FASTORE, Opcodes.DASTORE, Opcodes.BASTORE,
          Opcodes.CASTORE, Opcodes.SASTORE -> {
        state.pop();
        state.pop();
        state.pop();
      }
      case Opcodes.AASTORE -> arrayStore(state);
      case Opcodes.POP -> state.pop();
      case Opcodes.POP2 -> {
        if (state.popSlot().size() == 1) {
          state.pop();
        }
      }
      case Opcodes.DUP, Opcodes.DUP_X1, Opcodes.DUP_X2, Opcodes.DUP2, Opcodes.DUP2_X1,
          Opcodes.DUP2_X2 -> duplicate(opcode, state);
      case Opcodes.SWAP -> {
        State.Slot first = state.popSlot();
        State.Slot second = state.popSlot();
        state.stack.add(first);
        state.stack.add(second);
      }
      case Opcodes.IADD, Opcodes.FADD, Opcodes.ISUB, Opcodes.FSUB, Opcodes.IMUL, Opcodes.FMUL,
          Opcodes.IDIV, Opcodes.FDIV, Opcodes.IREM, Opcodes.FREM, Opcodes.ISHL, Opcodes.ISHR,
          Opcodes.IUSHR, Opcodes.IAND, Opcodes.IOR, Opcodes.IXOR, Opcodes.LCMP, Opcodes.FCMPL,
          Opcodes.FCMPG, Opcodes.DCMPL, Opcodes.DCMPG -> state.push(computed(state, 2, 1));
      case Opcodes.LADD, Opcodes.DADD, Opcodes.LSUB, Opcodes.DSUB, Opcodes.LMUL, Opcodes.DMUL,
          Opcodes.LDIV, Opcodes.DDIV, Opcodes.LREM, Opcodes.DREM, Opcodes.LSHL, Opcodes.LSHR,
          Opcodes.LUSHR, Opcodes.LAND, Opcodes.LOR, Opcodes.LXOR ->
          state.push(computed(state, 2, 2), 2);
      case Opcodes.INEG, Opcodes.FNEG, Opcodes.L2I, Opcodes.L2F, Opcodes.D2I, Opcodes.D2F,
          Opcodes.I2F, Opcodes.F2I, Opcodes.I2B, Opcodes.I2C, Opcodes.I2S, Opcodes.ARRAYLENGTH,
          Opcodes.INSTANCEOF -> state.push(computed(state, 1, 1));
      case Opcodes.LNEG, Opcodes.DNEG, Opcodes.I2L, Opcodes.I2D, Opcodes.L2D, Opcodes.D2L,
          Opcodes.F2L, Opcodes.F2D -> state.push(computed(state, 1, 2), 2);
      case Opcodes.IFEQ, Opcodes.IFNE, Opcodes.IFLT, Opcodes.IFGE, Opcodes.IFGT, Opcodes.IFLE,
          Opcodes.IFNULL, Opcodes.IFNONNULL, Opcodes.MONITORENTER, Opcodes.MONITOREXIT ->
          state.pop();
      case Opcodes.IF_ICMPEQ, Opcodes.IF_ICMPNE, Opcodes.IF_ICMPLT, Opcodes.IF_ICMPGE,
          Opcodes.IF_ICMPGT, Opcodes.IF_ICMPLE, Opcodes.IF_ACMPEQ, Opcodes.IF_ACMPNE -> {
        state.pop();
        state.pop();
      }
      case Opcodes.GOTO -> {
        return false;
      }
      case Opcodes.JSR -> state.push(unknown("a subroutine"));
      case Opcodes.TABLESWITCH, Opcodes.LOOKUPSWITCH -> {
        state.pop();
        return false;
      }
      case Opcodes.IRETURN, Opcodes.LRETURN, Opcodes.FRETURN, Opcodes.DRETURN, Opcodes.ARETURN,
          Opcodes.RETURN -> {
        returned(opcode == Opcodes.RETURN ? Value.NONE : state.pop(), state);
        return false;
      }
      case Opcodes.ATHROW -> {
        state.pop();
        return false;
      }
      case Opcodes.GETSTATIC, Opcodes.GETFIELD, Opcodes.PUTSTATIC, Opcodes.PUTFIELD ->
          field((FieldInsnNode) instruction, state);
      case Opcodes.INVOKEVIRTUAL, Opcodes.INVOKESPECIAL, Opcodes.INVOKESTATIC,
          Opcodes.INVOKEINTERFACE -> invoke((MethodInsnNode) instruction, index, state);
      case Opcodes.INVOKEDYNAMIC ->
          engine.dynamic(frame, state, index, (InvokeDynamicInsnNode) instruction);
      case Opcodes.NEW -> {
        TypeRef type = TypeRef.of(((TypeInsnNode) instruction).desc);
        state.push(state.allocate(frame.path() + ":" + index, Obj.of("instance", type)));
      }
      case Opcodes.NEWARRAY, Opcodes.ANEWARRAY -> {
        Value length = state.pop();
        Obj array = Obj.of("array", TypeRef.OBJECT);
        if (length instanceof Value.Constant c && c.value() instanceof Integer size
            && size >= 0 && size <= 256) {
          for (int i = 0; i < size; i++) {
            array = array.item(new Value.Constant(null));
          }
        }
        state.push(state.allocate(frame.path() + ":" + index, array));
      }
      case Opcodes.MULTIANEWARRAY -> {
        for (int i = 0; i < ((MultiANewArrayInsnNode) instruction).dims; i++) {
          state.pop();
        }
        state.push(unknown("an array"));
      }
      case Opcodes.CHECKCAST -> {
        Value value = state.pop();
        if (value instanceof Value.Typed typed && typed.type().equals(TypeRef.OBJECT)) {
          value =
              new Value.Typed(
                  TypeRef.of(((TypeInsnNode) instruction).desc),
                  typed.name(),
                  typed.parametric(),
                  typed.site());
        }
        state.push(value);
      }
      default -> {
        // Every opcode is listed above; a new one would only make values unknown.
      }
    }
    return true;
  }

  private void returned(Value value, State state) {
    result = result == null ? value : Value.merge(result, value);
    if (finalHeap == null) {
      finalHeap = new HashMap<>(state.heap);
    } else {
      State merged = new State(new HashMap<>(), new ArrayList<>(), finalHeap);
      merged.merge(new State(new HashMap<>(), new ArrayList<>(), state.heap));
    }
  }

  /** A run-time value stored in a variable takes the variable's name. */
  private Value named(Value value, int slot, int index) {
    if (value instanceof Value.Typed typed && typed.name() == null
        && method.localVariables != null) {
      for (LocalVariableNode variable : method.localVariables) {
        // A variable starts to exist just after the instruction that first stores it.
        if (variable.index == slot
            && instructions.indexOf(variable.start) <= index + 2
            && instructions.indexOf(variable.end) > index) {
          return new Value.Typed(
              typed.type(), variable.name, typed.parametric(), typed.site());
        }
      }
    }
    return value;
  }

  private void constant(Object constant, State state) {
    if (constant instanceof Type type) {
      state.push(new Value.TypeValue(TypeRef.of(type)));
    } else if (constant instanceof Long || constant instanceof Double) {
      state.push(new Value.Constant(constant), 2);
    } else if (constant instanceof String || constant instanceof Number) {
      state.push(new Value.Constant(constant));
    } else {
      state.push(unknown("a dynamic constant"));
    }
  }

  private void arrayStore(State state) {
    Value value = state.pop();
    Value position = state.pop();
    Value array = state.pop();
    Obj object = state.object(array);
    if (object != null && position instanceof Value.Constant c
        && c.value() instanceof Integer i && i >= 0 && i < object.items().size()) {
      List<Value> items = new ArrayList<>(object.items());
      items.set(i, value);
      state.update(array, object.items(items));
    }
  }

  private static void duplicate(int opcode, State state) {
    // The number of slots to copy and the number of slots the copy goes below.
    int copy = opcode >= Opcodes.DUP2 ? 2 : 1;
    int below =
        switch (opcode) {
          case Opcodes.DUP_X1, Opcodes.DUP2_X1 -> 1;
          case Opcodes.DUP_X2, Opcodes.DUP2_X2 -> 2;
          default -> 0;
        };
    List<State.Slot> top = take(state, copy);
    List<State.Slot> under = take(state, below);
    state.stack.addAll(top);
    state.stack.addAll(under);
    state.stack.addAll(top);
  }

  private static List<State.Slot> take(State state, int slots) {
    List<State.Slot> taken = new ArrayList<>();
    for (int size = 0; size < slots; ) {
      State.Slot slot = state.popSlot();
      taken.add(0, slot);
      size += slot.size();
    }
    return taken;
  }

  private void field(FieldInsnNode node, State state) {
    int size = Type.getType(node.desc).getSize();
    switch (node.getOpcode()) {
      case Opcodes.GETSTATIC -> {
        Obj statics = state.heap.get("static:" + node.owner);
        Value local = statics == null ? null : statics.field(node.name);
        state.push(local != null ? local : engine.staticField(node, state), size);
      }
      case Opcodes.PUTSTATIC -> {
        String id = "static:" + node.owner;
        Obj statics = state.heap.getOrDefault(id, Obj.of("static", TypeRef.of(node.owner)));
        state.heap.put(id, statics.with(node.name, state.pop()));
      }
      case Opcodes.GETFIELD -> {
        Value receiver = state.pop();
        state.push(engine.instanceField(node, receiver, state), size);
      }
      default -> {
        Value value = state.pop();
        Value receiver = state.pop();
        Obj object = state.object(receiver);
        if (object != null) {
          state.update(receiver, object.with(node.name, value));
        }
      }
    }
  }

  private void invoke(MethodInsnNode node, int index, State state) {
    Type[] types = Type.getArgumentTypes(node.desc);
    List<Value> args = new ArrayList<>();
    for (int i = 0; i < types.length; i++) {
      args.add(0, state.pop());
    }
    Value receiver = node.getOpcode() == Opcodes.INVOKESTATIC ? null : state.pop();
    Value value =
        engine.invoke(
            new Invocation(
                frame, state, index, node.owner, node.name, node.desc, receiver, args));
    Type returned = Type.getReturnType(node.desc);
    if (returned.getSort() != Type.VOID) {
      state.push(value, returned.getSize());
    }
  }

  /** The line of an instruction, or 0. */
  static int line(Member member, int index) {
    InsnList list = member.method().instructions;
    for (int i = Math.min(index, list.size() - 1); i >= 0; i--) {
      if (list.get(i) instanceof org.objectweb.asm.tree.LineNumberNode number) {
        return number.line;
      }
    }
    return 0;
  }
}
