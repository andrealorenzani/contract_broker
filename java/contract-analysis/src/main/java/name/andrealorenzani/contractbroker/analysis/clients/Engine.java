// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import name.andrealorenzani.contractbroker.analysis.Annotations;
import name.andrealorenzani.contractbroker.analysis.ApplicationConfig;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.SchemaBuilder;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Location;
import name.andrealorenzani.contractbroker.core.model.Param;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.Handle;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.InvokeDynamicInsnNode;

/** Gives a meaning to the method calls of the evaluation and records the HTTP calls found. */
final class Engine {
  /** How many helper methods of the project are followed from a method. */
  static final int HELPER_DEPTH = 3;

  /** Lambdas may nest below the helpers, but not without end. */
  private static final int LAMBDA_DEPTH = 6;

  /** The generic type tokens: the type they stand for is the argument of the super class. */
  private static final Set<String> TYPE_TOKENS =
      Set.of(
          "org/springframework/core/ParameterizedTypeReference",
          "com/fasterxml/jackson/core/type/TypeReference",
          "tools/jackson/core/type/TypeReference");

  /** Types that hold a body as it came, and say nothing about its fields. */
  private static final Set<String> RAW_BODIES =
      Set.of("java/lang/Object", "java/lang/String", "java/io/InputStream", "java/io/Reader");
  private static final String PROXY_FACTORY =
      "org/springframework/web/service/invoker/HttpServiceProxyFactory";

  private final ProjectClasses classes;
  private final ApplicationConfig config;
  private final SchemaBuilder schemas;
  private final Injection injection;
  private final Observations observations = new Observations();
  private final Proxies proxies = new Proxies();
  private final Map<String, RestOperation> rest = new java.util.TreeMap<>();
  /** The type each response body is parsed into; empty when the code parses it into several. */
  private final Map<String, Optional<TypeRef>> parsed = new HashMap<>();

  Engine(ProjectClasses classes, ApplicationConfig config) {
    this.classes = classes;
    this.config = config;
    this.schemas = SchemaBuilder.inline(classes, config);
    this.injection = new Injection(this);
  }

  ProjectClasses classes() {
    return classes;
  }

  ApplicationConfig config() {
    return config;
  }

  Injection injection() {
    return injection;
  }

  Observations observations() {
    return observations;
  }

  Proxies proxies() {
    return proxies;
  }

  /** Keeps a REST DSL operation; of several states of one chain the one saying most wins. */
  void rest(RestOperation operation) {
    rest.merge(
        operation.verb() + " " + operation.path(),
        operation,
        (old, added) -> added.detail() >= old.detail() ? added : old);
  }

  List<RestOperation> restOperations() {
    return List.copyOf(rest.values());
  }

  // Method calls.

  Value invoke(Invocation call) {
    Value value = library(call);
    if (value == null) {
      value = JdkModel.invoke(this, call);
    }
    if (value == null && call.target() != null && call.target().kind().equals("props")) {
      value = injection.property(call);
    }
    if (value == null) {
      value = inline(call);
    }
    return value != null ? value : unknownCall(call);
  }

  private Value library(Invocation call) {
    String owner = call.owner();
    Value read = ResponseModel.invoke(this, call);
    if (read != null) {
      return read;
    }
    if (Proxies.handles(owner)) {
      return proxies.invoke(call);
    }
    if (SpringHttpModel.handles(owner)) {
      return SpringHttpModel.invoke(call);
    }
    if (RestTemplateModel.handles(owner)) {
      return RestTemplateModel.invoke(this, call);
    }
    if (FluentModel.handles(owner)) {
      return FluentModel.invoke(this, call);
    }
    if (OkHttpModel.handles(owner)) {
      return OkHttpModel.invoke(this, call);
    }
    if (HttpClient5Model.handles(owner)) {
      return HttpClient5Model.invoke(this, call);
    }
    if (RetrofitModel.handles(owner)) {
      return RetrofitModel.invoke(this, call);
    }
    if (CamelModel.handles(this, call)) {
      return CamelModel.invoke(this, call);
    }
    if (UriModel.handles(owner)) {
      return UriModel.invoke(call);
    }
    if (owner.equals("java/lang/reflect/Method") && call.name().equals("invoke")) {
      reflection(call);
    }
    return null;
  }

  private void reflection(Invocation call) {
    List<Value> involved = new ArrayList<>(call.elements(1));
    involved.add(call.arg(0));
    boolean client =
        call.target() != null && call.target().kind().equals("reflected")
            || involved.stream().anyMatch(v -> isClient(call.state(), v));
    if (client) {
      Obj request = Models.client("request", "reflection");
      unresolved(call, request, "an HTTP client is called by reflection");
    }
  }

  private static boolean isClient(State state, Value value) {
    if (value instanceof Value.Typed typed) {
      return ClientTypes.library(typed.type().name()) != null;
    }
    Obj object = state.object(value);
    return object != null && object.kind().equals("client");
  }

  /** Follows a call to a method of the project. */
  private Value inline(Invocation call) {
    Obj target = call.target();
    String owner = call.owner();
    if (target != null && target.kind().equals("instance") && !call.name().equals("<init>")
        && classes.isProject(target.type().name())) {
      owner = target.type().name();
    }
    Optional<Member> found = classes.method(owner, call.name(), call.descriptor());
    if (found.isEmpty() || !classes.isProject(found.get().owner().name)
        || found.get().method().instructions.size() == 0
        || call.frame().depth() >= HELPER_DEPTH
        || call.frame().isRunning(found.get())) {
      return null;
    }
    List<Value> arguments = new ArrayList<>();
    if (call.receiver() != null) {
      arguments.add(call.receiver());
    }
    arguments.addAll(call.args());
    return run(
        call.frame().call(found.get(), call.instruction()), arguments, call.state());
  }

  /** Evaluates a method as part of another evaluation, keeping the objects it changed. */
  private Value run(Frame frame, List<Value> arguments, State state) {
    Interpreter.Outcome outcome = new Interpreter(this, frame).run(arguments, state.heap);
    state.heap.putAll(outcome.heap());
    return outcome.result();
  }

  private static Value unknownCall(Invocation call) {
    String name = null;
    if (call.name().startsWith("get") && call.name().length() > 3) {
      name =
          call.name().substring(3, 4).toLowerCase(Locale.ROOT) + call.name().substring(4);
    }
    boolean parametric =
        call.args().stream().anyMatch(Value::parametric)
            || call.receiver() != null && Value.parametric(call.receiver());
    return new Value.Typed(call.returnType(), name, parametric);
  }

  // Dynamic calls: string concatenation and lambdas.

  void dynamic(Frame frame, State state, int index, InvokeDynamicInsnNode node) {
    Type[] types = Type.getArgumentTypes(node.desc);
    List<Value> args = new ArrayList<>();
    for (int i = 0; i < types.length; i++) {
      args.add(0, state.pop());
    }
    Type returned = Type.getReturnType(node.desc);
    String factory = node.bsm.getOwner();
    if (factory.equals("java/lang/invoke/StringConcatFactory")) {
      state.push(concat(state, node, args));
    } else if (factory.equals("java/lang/invoke/LambdaMetafactory")
        && node.bsmArgs[1] instanceof Handle handle) {
      lambda(frame, state, index, handle, args);
      state.push(new Value.Lambda(handle, List.copyOf(args)));
    } else {
      state.push(
          new Value.Typed(TypeRef.of(returned), null, args.stream().anyMatch(Value::parametric)),
          returned.getSize());
    }
  }

  private static Value concat(State state, InvokeDynamicInsnNode node, List<Value> args) {
    if (node.bsmArgs.length == 0 || !(node.bsmArgs[0] instanceof String recipe)) {
      return Models.concat(state, args);
    }
    List<Value> pieces = new ArrayList<>();
    StringBuilder text = new StringBuilder();
    int argument = 0;
    int constant = 1;
    for (char c : recipe.toCharArray()) {
      if (c == '\u0001') {
        pieces.add(new Value.Constant(text.toString()));
        text.setLength(0);
        pieces.add(args.get(argument++));
      } else if (c == '\u0002') {
        text.append(node.bsmArgs[constant++]);
      } else {
        text.append(c);
      }
    }
    pieces.add(new Value.Constant(text.toString()));
    return Models.concat(state, pieces);
  }

  /** A lambda body that makes calls is evaluated where it is written, with what it captures. */
  private void lambda(Frame frame, State state, int index, Handle handle, List<Value> captured) {
    if (ClientTypes.isClient(handle.getOwner())) {
      Obj request = Models.client("request", ClientTypes.library(handle.getOwner()));
      Invocation here =
          new Invocation(
              frame, state, index, handle.getOwner(), handle.getName(), handle.getDesc(), null,
              List.of());
      if (request.field("library") != null && !Value.NONE.equals(request.field("library"))) {
        unresolved(here, request, "a method reference to an HTTP client is not followed");
      }
      return;
    }
    if (!handle.getName().startsWith("lambda$") || frame.depth() >= HELPER_DEPTH) {
      return;
    }
    classes
        .method(handle.getOwner(), handle.getName(), handle.getDesc())
        .filter(m -> classes.isProject(m.owner().name) && !frame.isRunning(m))
        .ifPresent(
            member -> {
              List<Value> arguments = new ArrayList<>(captured);
              Type[] types = Type.getArgumentTypes(handle.getDesc());
              int fixed =
                  handle.getTag() == Opcodes.H_INVOKESTATIC ? captured.size() : captured.size() - 1;
              for (int i = Math.max(fixed, 0); i < types.length; i++) {
                arguments.add(new Value.Typed(TypeRef.of(types[i]), null, false));
              }
              run(frame.call(member, index), arguments, state);
            });
  }

  /**
   * Gives a value to a callback of the project: a lambda, a method reference or an object that
   * has the method. Returns what the callback returns.
   */
  Value accept(Invocation call, Value function, String method, Value argument) {
    if (function instanceof Value.Lambda) {
      return apply(call, function, argument);
    }
    Obj object = call.state().object(function);
    TypeRef type =
        object != null
            ? object.type()
            : function instanceof Value.Typed typed ? typed.type() : TypeRef.OBJECT;
    Optional<Member> member =
        classes
            .find(type.name())
            .filter(c -> classes.isProject(c.name))
            .flatMap(
                c ->
                    c.methods.stream()
                        .filter(
                            m ->
                                m.name.equals(method)
                                    && (m.access & Opcodes.ACC_BRIDGE) == 0
                                    && Type.getArgumentTypes(m.desc).length == 1)
                        .findFirst()
                        .map(m -> new Member(c, m)));
    if (member.isEmpty() || call.frame().depth() >= LAMBDA_DEPTH
        || call.frame().isRunning(member.get())) {
      return new Value.Unknown("a callback that cannot be read", false);
    }
    return run(
        call.frame().call(member.get(), call.instruction()),
        List.of(function, argument),
        call.state());
  }

  /** Applies a lambda of the project to one argument. */
  private Value apply(Invocation call, Value function, Value argument) {
    if (!(function instanceof Value.Lambda lambda)) {
      return new Value.Unknown("a function that cannot be read", Value.parametric(function));
    }
    Handle handle = lambda.handle();
    Optional<Member> member =
        classes.method(handle.getOwner(), handle.getName(), handle.getDesc());
    if (member.isEmpty() || !classes.isProject(member.get().owner().name)
        || call.frame().depth() >= LAMBDA_DEPTH) {
      return new Value.Unknown("a function that cannot be read", false);
    }
    List<Value> arguments = new ArrayList<>(lambda.captured());
    arguments.add(argument);
    return run(call.frame().call(member.get(), call.instruction()), arguments, call.state());
  }

  /** The URL a {@code uri(builder -> ...)} function builds. */
  Value uri(Invocation call, Value template, Value function) {
    Obj builder = UriModel.builder();
    if (template != null) {
      builder = builder.with("base", template);
    }
    return apply(call, function, call.allocate(builder, ":uri"));
  }

  /** The headers a {@code headers(h -> ...)} consumer sets. */
  Obj headers(Invocation call, Value consumer) {
    Value headers = call.allocate(SpringHttpModel.headers(), ":headers");
    apply(call, consumer, headers);
    return call.state().object(headers);
  }

  // Types.

  /** The type named by a class literal or a generic type token; null for none. */
  TypeRef responseType(State state, Value value) {
    TypeRef type = null;
    if (value instanceof Value.TypeValue literal) {
      type = literal.type();
    } else {
      Obj object = state.object(value);
      if (object != null) {
        type =
            classes
                .find(object.type().name())
                .filter(c -> TYPE_TOKENS.contains(c.superName) && c.signature != null)
                .map(c -> TypeRef.Declaration.parse(c.signature).superType().arg(0))
                .orElse(null);
      }
      if (type == null) {
        return TypeRef.OBJECT;
      }
    }
    return type.name().equals("java/lang/Void") ? null : type;
  }

  // Fields.

  Value staticField(FieldInsnNode node, State state) {
    if (node.owner.equals(SpringHttpModel.METHOD)) {
      return new Value.EnumValue(node.name);
    }
    return injection.field(node.owner, node.name, node.desc, state);
  }

  Value instanceField(FieldInsnNode node, Value receiver, State state) {
    Obj object = state.object(receiver);
    if (object != null && object.field(node.name) != null && object.kind().equals("instance")) {
      return object.field(node.name);
    }
    return injection.field(node.owner, node.name, node.desc, state);
  }

  // Recording.

  /** Records the call described by a request object and returns the key of the record. */
  String emit(Invocation call, Obj request) {
    String verb = null;
    Value method = request.field("method");
    if (method instanceof Value.EnumValue constant) {
      verb = constant.name();
    } else if (Value.string(method) != null) {
      verb = Value.string(method);
    }
    if (verb == null) {
      return record(
          call, request, null, "the HTTP method is computed",
          method != null && Value.parametric(method));
    }
    UrlResolver.Url url;
    try {
      url =
          UrlResolver.resolve(
              call.state(), request.field("base"), request.field("uri"), request.field("vars"),
              request.query());
    } catch (UrlResolver.Failure failure) {
      return record(call, request, null, failure.getMessage(), failure.parametric());
    }
    Value body = request.field("body");
    Call found =
        new Call(
            null,
            Value.string(request.field("library")),
            null,
            null,
            verb.toUpperCase(Locale.ROOT),
            url.path(),
            params(url.pathParams()),
            params(url.query()),
            headers(call.state(), request.headers()),
            body == null ? null : schema(call.state(), body),
            null,
            location(call.frame().member(), call.instruction()));
    return record(call, request, found, null, false);
  }

  /** Records a call that cannot be read. */
  void unresolved(Invocation call, Obj request, String reason) {
    record(call, request, null, reason, false);
  }

  private String record(
      Invocation call, Obj request, Call found, String reason, boolean parametric) {
    Frame frame = call.frame();
    String key = frame.root() + "|" + frame.path() + ":" + call.instruction();
    if (!frame.record()) {
      return key;
    }
    Optional<Provider> provider = provider(frame, request);
    String name = provider.map(Provider::name).orElse(null);
    Call named =
        found == null
            ? null
            : found.withProvider(
                name,
                provider.map(Provider::source).orElse(null),
                provider.map(Provider::severity).orElse(null));
    Unresolved unreadable =
        found != null
            ? null
            : new Unresolved(
                Value.string(request.field("library")),
                name,
                reason,
                location(frame.member(), call.instruction()));
    observations.put(
        key,
        new Observations.Observation(
            frame.member().key() + "#" + call.instruction(),
            frame.depth(),
            frame.root(),
            named,
            unreadable,
            parametric));
    return key;
  }

  /** Adds what the caller reads from the response to a recorded call. */
  void response(String key, TypeRef type) {
    if (key == null || type == null) {
      return;
    }
    read(key, schemas.json(type));
  }

  /**
   * Adds the type the code itself parses a response body into. A type that says nothing about
   * the fields is ignored. A body parsed into different types (a result and an error, say) has no
   * known shape: the call then has no response, so that no false break is reported.
   */
  void parsed(String key, TypeRef type) {
    if (key == null || type == null || RAW_BODIES.contains(type.name())
        || type.name().equals("[]") && type.arg(0).name().equals("byte")) {
      return;
    }
    Optional<TypeRef> known =
        parsed.merge(
            key,
            Optional.of(type),
            (old, added) -> old.equals(added) ? old : Optional.empty());
    read(key, known.map(schemas::json).orElse(null));
  }

  private void read(String key, JsonNode schema) {
    observations.update(
        key,
        o -> {
          Call c = o.call();
          if (c == null) {
            return o;
          }
          Call read =
              new Call(
                  c.id(), c.library(), c.provider(), c.providerSource(), c.method(), c.path(),
                  c.pathParams(), c.queryParams(), c.headers(), c.requestBody(), schema,
                  c.location(), c.severity());
          return new Observations.Observation(
              o.site(), o.depth(), o.root(), read, null, false);
        });
  }

  /** The nearest annotation: the methods leading to the call, their classes, then the bean. */
  static Optional<Provider> provider(Frame frame, Obj client) {
    for (Member member : frame.stack()) {
      Optional<Provider> found = Provider.of(Annotations.of(member.method()));
      if (found.isPresent()) {
        return found;
      }
    }
    for (Member member : frame.stack()) {
      Optional<Provider> found = Provider.of(Annotations.of(member.owner()));
      if (found.isPresent()) {
        return found;
      }
    }
    return Provider.of(client);
  }

  static Location location(Member member, int instruction) {
    return new Location(
        className(member.owner()),
        member.method().name,
        Interpreter.line(member, instruction));
  }

  static String className(ClassNode node) {
    return node.name.replace('/', '.');
  }

  List<Param> params(List<UrlResolver.Parameter> parameters) {
    return parameters.stream()
        .map(
            p ->
                new Param(
                    p.name(),
                    p.type() == null
                        ? Json.mapper().createObjectNode()
                        : schemas.json(p.type())))
        .toList();
  }

  private List<Param> headers(State state, Map<String, Value> headers) {
    return headers.entrySet().stream()
        .map(e -> new Param(e.getKey(), schema(state, e.getValue())))
        .toList();
  }

  /** The schema of a value that is sent; empty when its type is not known. */
  JsonNode schema(State state, Value value) {
    if (value instanceof Value.Typed typed) {
      return schemas.json(typed.type());
    }
    if (value instanceof Value.Text || Value.string(value) != null) {
      return schemas.json(TypeRef.STRING);
    }
    ObjectNode node = Json.mapper().createObjectNode();
    Obj object = state.object(value);
    if (object == null) {
      return node;
    }
    return switch (object.kind()) {
      case "instance" -> schemas.json(object.type());
      case "map" -> node.put("type", "object");
      case "text" -> node.put("type", "string");
      case "array", "list" -> {
        node.put("type", "array");
        node.set(
            "items",
            object.items().isEmpty()
                ? Json.mapper().createObjectNode()
                : schema(state, object.items().get(0)));
        yield node;
      }
      default -> node;
    };
  }
}
