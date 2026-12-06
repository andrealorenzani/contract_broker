// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.ApplicationConfig;
import name.andrealorenzani.contractbroker.analysis.Mappings;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.objectweb.asm.Handle;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.InvokeDynamicInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;

/** Finds the outgoing HTTP calls of a project: its code and its Camel XML routes. */
public final class ClientAnalyzer {
  private ClientAnalyzer() {}

  /** The calls, those that cannot be read, and problems met while analysing. */
  public record Result(
      List<Call> calls,
      List<Unresolved> unresolved,
      List<String> warnings,
      List<RestOperation> rest) {}

  /** Analyses every method and every client interface of the project. */
  public static Result analyse(ProjectClasses classes, ApplicationConfig config) {
    Engine engine = new Engine(classes, config);
    List<String> warnings = new ArrayList<>();
    List<Member> methods = new ArrayList<>();
    for (ClassNode node : classes.project()) {
      for (MethodNode method : node.methods) {
        if ((method.access & Opcodes.ACC_BRIDGE) == 0 && method.instructions.size() > 0) {
          methods.add(new Member(node, method));
        }
      }
    }
    Set<String> called = called(classes, methods);
    // The factories of HTTP interfaces come first: they give the interfaces their client.
    methods.stream()
        .filter(ClientAnalyzer::createsProxy)
        .forEach(m -> run(engine, m, false, warnings));
    methods.forEach(m -> run(engine, m, true, warnings));
    new InterfaceClients(engine).analyse();
    Observations.Selection selection = engine.observations().select(called::contains);
    XmlRoutes.Result xml = XmlRoutes.analyse(engine, warnings);
    xml.rest().forEach(engine::rest);
    List<Call> calls = new ArrayList<>(selection.calls());
    calls.addAll(xml.calls());
    List<Unresolved> unresolved = new ArrayList<>(selection.unresolved());
    unresolved.addAll(xml.unresolved());
    return new Result(numbered(calls), unresolved, warnings, engine.restOperations());
  }

  /** The methods that other methods of the project call. */
  private static Set<String> called(ProjectClasses classes, List<Member> methods) {
    Set<String> called = new HashSet<>();
    for (Member caller : methods) {
      for (AbstractInsnNode instruction : caller.method().instructions) {
        if (instruction instanceof MethodInsnNode call) {
          add(classes, called, caller, call.owner, call.name, call.desc);
        } else if (instruction instanceof InvokeDynamicInsnNode dynamic) {
          for (Object argument : dynamic.bsmArgs) {
            if (argument instanceof Handle handle) {
              add(classes, called, caller, handle.getOwner(), handle.getName(), handle.getDesc());
            }
          }
        }
      }
    }
    return called;
  }

  private static void add(
      ProjectClasses classes,
      Set<String> called,
      Member caller,
      String owner,
      String name,
      String descriptor) {
    if (classes.isProject(owner)) {
      classes
          .method(owner, name, descriptor)
          .map(Member::key)
          .filter(key -> !key.equals(caller.key()))
          .ifPresent(called::add);
    }
  }

  private static boolean createsProxy(Member member) {
    for (AbstractInsnNode instruction : member.method().instructions) {
      if (instruction instanceof MethodInsnNode call
          && (call.name.equals("createClient") && Proxies.handles(call.owner)
              || RetrofitModel.createsProxy(call.owner, call.name))) {
        return true;
      }
    }
    return false;
  }

  private static void run(
      Engine engine, Member member, boolean record, List<String> warnings) {
    MethodNode method = member.method();
    State state = new State();
    List<Value> arguments = new ArrayList<>();
    if ((method.access & Opcodes.ACC_STATIC) == 0) {
      arguments.add(
          state.allocate(
              "this:" + member.key(),
              Obj.of("instance", TypeRef.of(member.owner().name))));
    }
    try {
      if (record) {
        TypeRef.Method types = TypeRef.Method.of(method.desc, method.signature);
        for (int i = 0; i < types.parameters().size(); i++) {
          arguments.add(
              new Value.Typed(
                  types.parameters().get(i), Mappings.parameterName(method, i), true));
        }
      } else {
        arguments.addAll(engine.injection().arguments(member, "proxy", state.heap));
      }
      Frame frame = Frame.root(member, record);
      new Interpreter(engine, frame).run(arguments, state.heap);
    } catch (RuntimeException e) {
      // Unexpected bytecode must not hide the other methods; it is reported to the user.
      warnings.add("cannot analyse " + Engine.location(member, 0) + ": " + e);
    }
  }

  /** Gives each call an identifier made of its place. */
  private static List<Call> numbered(List<Call> calls) {
    Map<String, Integer> seen = new HashMap<>();
    List<Call> result = new ArrayList<>();
    for (Call c : calls) {
      String place = c.location().toString();
      int number = seen.merge(place, 1, Integer::sum);
      result.add(
          new Call(
              number == 1 ? place : place + "#" + number, c.library(), c.provider(),
              c.providerSource(), c.method(), c.path(), c.pathParams(), c.queryParams(),
              c.headers(), c.requestBody(), c.response(), c.location(), c.severity()));
    }
    return result;
  }
}
