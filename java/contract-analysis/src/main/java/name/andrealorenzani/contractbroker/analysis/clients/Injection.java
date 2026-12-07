// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Annotations;
import name.andrealorenzani.contractbroker.analysis.ApplicationConfig;
import name.andrealorenzani.contractbroker.analysis.Mappings;
import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.MethodNode;

/**
 * What Spring would inject: configuration values, beans, configuration properties, and the values
 * of fields set by constructors and static initialisers. The code is only evaluated symbolically.
 */
final class Injection {
  private static final String BEAN = "org/springframework/context/annotation/Bean";
  private static final String PRIMARY = "org/springframework/context/annotation/Primary";
  private static final String VALUE = "org/springframework/beans/factory/annotation/Value";
  private static final String QUALIFIER =
      "org/springframework/beans/factory/annotation/Qualifier";
  private static final String PROPERTIES =
      "org/springframework/boot/context/properties/ConfigurationProperties";

  private record Evaluated(Value value, Map<String, Obj> heap) {}

  private final Engine engine;
  private final Map<String, Evaluated> fields = new HashMap<>();
  private final Set<String> running = new HashSet<>();
  private List<Member> beans;

  Injection(Engine engine) {
    this.engine = engine;
  }

  /**
   * The value of a parameter or field filled by the container.
   *
   * @param heap where the objects of the value are added
   */
  Value inject(
      TypeRef type,
      List<AnnotationNode> annotations,
      String name,
      String id,
      Map<String, Obj> heap) {
    Optional<AnnotationNode> value = Annotations.find(annotations, VALUE);
    if (value.isPresent()) {
      return configured(Annotations.string(value.get(), "value").orElse(""));
    }
    if (ClientTypes.isClient(type.name())) {
      String qualifier =
          Annotations.find(annotations, QUALIFIER)
              .flatMap(a -> Annotations.string(a, "value"))
              .orElse(name);
      return bean(type.name(), qualifier, id, heap);
    }
    Optional<String> prefix = prefix(type.name());
    if (prefix.isPresent()) {
      heap.put(id, properties(type, prefix.get()));
      return new Value.Ref(id);
    }
    return new Value.Typed(type, name, false);
  }

  private Value configured(String expression) {
    return engine
        .config()
        .resolve(expression)
        .<Value>map(Value.Constant::new)
        .orElseGet(
            () ->
                new Value.Unknown(
                    "a configuration key is missing for " + expression, false));
  }

  private static Obj properties(TypeRef type, String prefix) {
    return Obj.of("props", type).with("prefix", new Value.Constant(prefix));
  }

  private Optional<String> prefix(String type) {
    return engine
        .classes()
        .find(type)
        .flatMap(c -> Annotations.find(Annotations.of(c), PROPERTIES))
        .map(a -> Annotations.string(a, "prefix", "value").orElse(""));
  }

  /** A getter of a configuration properties object. */
  Value property(Invocation call) {
    String name = call.name();
    if (!call.args().isEmpty()) {
      return null;
    }
    if (name.startsWith("get") && name.length() > 3) {
      name = name.substring(3);
    } else if (name.startsWith("is") && name.length() > 2) {
      name = name.substring(2);
    }
    name = Character.toLowerCase(name.charAt(0)) + name.substring(1);
    Obj target = call.target();
    String prefix = Value.string(target.field("prefix"));
    String key = prefix.isEmpty() ? name : prefix + "." + name;
    Optional<String> value =
        engine.config().get(key).or(() -> engine.config().get(ApplicationConfig.kebab(key)));
    if (value.isPresent()) {
      return new Value.Constant(value.get());
    }
    TypeRef type = call.returnType();
    if (engine.classes().isProject(type.name())) {
      return call.allocate(properties(type, key), "");
    }
    // A default written in the class is the value when no file sets the key.
    Value initial = field(call.owner(), name, Type.getReturnType(call.descriptor())
        .getDescriptor(), call.state());
    return Value.string(initial) != null
        ? initial
        : new Value.Unknown("configuration key " + key + " is missing", false);
  }

  private record Declared(ClassNode owner, FieldNode field) {}

  private Optional<Declared> declared(String owner, String name) {
    String current = owner;
    while (current != null) {
      Optional<ClassNode> node = engine.classes().find(current);
      if (node.isEmpty()) {
        break;
      }
      for (FieldNode field : node.get().fields) {
        if (field.name.equals(name)) {
          return Optional.of(new Declared(node.get(), field));
        }
      }
      current = node.get().superName;
    }
    return Optional.empty();
  }

  /** The value of a field read from an object whose state is not known from this evaluation. */
  Value field(String owner, String name, String descriptor, State state) {
    TypeRef type = TypeRef.of(Type.getType(descriptor));
    Optional<Declared> found = declared(owner, name);
    if (found.isEmpty()) {
      return new Value.Typed(type, name, false);
    }
    FieldNode field = found.get().field();
    if (field.value != null) {
      return new Value.Constant(field.value);
    }
    if (!engine.classes().isProject(found.get().owner().name)) {
      return new Value.Typed(type, name, false);
    }
    String key = "field:" + found.get().owner().name + "." + name;
    Evaluated known = fields.get(key);
    if (known == null) {
      if (!running.add(key)) {
        return new Value.Typed(type, name, false);
      }
      known = evaluate(found.get(), key);
      running.remove(key);
      fields.put(key, known);
    }
    known.heap().forEach(state.heap::putIfAbsent);
    return known.value();
  }

  private Evaluated evaluate(Declared declared, String key) {
    ClassNode owner = declared.owner();
    FieldNode field = declared.field();
    TypeRef type = TypeRef.of(Type.getType(field.desc));
    Map<String, Obj> heap = new HashMap<>();
    List<AnnotationNode> annotations = Annotations.of(field);
    if (Annotations.find(annotations, VALUE).isPresent()) {
      return new Evaluated(inject(type, annotations, field.name, key, heap), heap);
    }
    boolean isStatic = (field.access & Opcodes.ACC_STATIC) != 0;
    Value value = null;
    for (MethodNode method : owner.methods) {
      if (!method.name.equals(isStatic ? "<clinit>" : "<init>")) {
        continue;
      }
      Member member = new Member(owner, method);
      State state = new State();
      List<Value> arguments = new ArrayList<>();
      String self = (isStatic ? "static:" : key + ":this:") + owner.name;
      if (!isStatic) {
        arguments.add(state.allocate(self, Obj.of("instance", TypeRef.of(owner.name))));
        arguments.addAll(arguments(member, key, state.heap));
      }
      Interpreter.Outcome outcome =
          new Interpreter(engine, Frame.auxiliary(member)).run(arguments, state.heap);
      Obj object = outcome.heap().get(self);
      Value assigned = object == null ? null : object.field(field.name);
      if (assigned != null) {
        heap.putAll(outcome.heap());
        value = value == null ? assigned : Value.merge(value, assigned);
      }
    }
    if (ClientTypes.isClient(type.name()) && (value == null || value instanceof Value.Typed)) {
      value = inject(type, annotations, field.name, key, heap);
    } else if (value == null) {
      value = inject(type, annotations, field.name, key, heap);
    }
    return new Evaluated(value, heap);
  }

  /** The injected arguments of a constructor or bean method. */
  List<Value> arguments(Member member, String id, Map<String, Obj> heap) {
    MethodNode method = member.method();
    TypeRef.Method types = TypeRef.Method.of(method.desc, method.signature);
    List<Value> arguments = new ArrayList<>();
    for (int i = 0; i < types.parameters().size(); i++) {
      arguments.add(
          inject(
              types.parameters().get(i),
              Annotations.ofParameter(method, i),
              Mappings.parameterName(method, i),
              id + ":" + member.key() + ":" + i,
              heap));
    }
    return arguments;
  }

  private List<Member> beans() {
    if (beans == null) {
      beans = new ArrayList<>();
      for (ClassNode node : engine.classes().project()) {
        for (MethodNode method : node.methods) {
          if (Annotations.has(Annotations.of(method), BEAN)) {
            beans.add(new Member(node, method));
          }
        }
      }
    }
    return beans;
  }

  /**
   * The provider written on the bean that builds the Camel HTTP component, if the project has
   * one: it names the target of the HTTP endpoints no nearer annotation names.
   */
  Optional<Provider> componentProvider() {
    for (Member bean : beans()) {
      String type = Type.getReturnType(bean.method().desc).getInternalName();
      if (isHttpComponent(type)) {
        Optional<Provider> found =
            Provider.of(Annotations.of(bean.method()))
                .or(() -> Provider.of(Annotations.of(bean.owner())));
        if (found.isPresent()) {
          return found;
        }
      }
    }
    return Optional.empty();
  }

  private boolean isHttpComponent(String type) {
    String current = type;
    while (current != null) {
      if (current.equals("org/apache/camel/component/http/HttpComponent")
          || current.equals("org/apache/camel/component/ahc/AhcComponent")) {
        return true;
      }
      current = engine.classes().find(current).map(c -> c.superName).orElse(null);
    }
    return false;
  }

  private static List<String> names(Member bean) {
    List<String> names =
        Annotations.find(Annotations.of(bean.method()), BEAN)
            .map(a -> {
              List<String> given = new ArrayList<>(Annotations.strings(a, "name"));
              given.addAll(Annotations.strings(a, "value"));
              return given;
            })
            .orElseGet(ArrayList::new);
    if (names.isEmpty()) {
      names.add(bean.method().name);
    }
    Annotations.find(Annotations.of(bean.method()), QUALIFIER)
        .flatMap(a -> Annotations.string(a, "value"))
        .ifPresent(names::add);
    return names;
  }

  /** The client or builder injected for a type: a bean of the project, else a plain one. */
  private Value bean(String type, String qualifier, String id, Map<String, Obj> heap) {
    List<Member> candidates =
        beans().stream()
            .filter(m -> Type.getReturnType(m.method().desc).getInternalName().equals(type))
            .filter(m -> !running.contains("bean:" + m.key()))
            .toList();
    boolean builder = ClientTypes.builderLibrary(type) != null;
    String library = builder ? ClientTypes.builderLibrary(type) : ClientTypes.library(type);
    Obj plain = Models.client(builder ? "builder" : "client", library);
    if (candidates.isEmpty()) {
      heap.put(id, plain);
      return new Value.Ref(id);
    }
    List<Member> chosen =
        candidates.stream().filter(m -> names(m).contains(qualifier)).toList();
    if (chosen.isEmpty()) {
      chosen = candidates;
    }
    if (chosen.size() > 1) {
      List<Member> primary =
          chosen.stream()
              .filter(m -> Annotations.has(Annotations.of(m.method()), PRIMARY))
              .toList();
      chosen = primary.isEmpty() ? chosen : primary;
    }
    if (chosen.size() > 1) {
      String reason = "several beans fit: name one with @Qualifier";
      heap.put(id, plain.with("base", new Value.Unknown(reason, false)));
      return new Value.Ref(id);
    }
    return evaluateBean(chosen.get(0), plain, id, heap);
  }

  private Value evaluateBean(Member bean, Obj plain, String id, Map<String, Obj> heap) {
    String key = "bean:" + bean.key();
    running.add(key);
    State state = new State();
    List<Value> arguments = new ArrayList<>();
    if ((bean.method().access & Opcodes.ACC_STATIC) == 0) {
      arguments.add(
          state.allocate(key + ":this", Obj.of("instance", TypeRef.of(bean.owner().name))));
    }
    arguments.addAll(arguments(bean, key, state.heap));
    Interpreter.Outcome outcome =
        new Interpreter(engine, Frame.auxiliary(bean)).run(arguments, state.heap);
    running.remove(key);
    heap.putAll(outcome.heap());
    Obj built = outcome.result() instanceof Value.Ref ref ? heap.get(ref.id()) : null;
    Value value = outcome.result();
    if (built == null || !(built.kind().equals("client") || built.kind().equals("builder"))) {
      String reason =
          "the bean " + bean.method().name + " is built in a way that cannot be read";
      built = plain.with("base", new Value.Unknown(reason, false));
      value = new Value.Ref(id);
    }
    Optional<Provider> provider =
        Provider.of(Annotations.of(bean.method()))
            .or(() -> Provider.of(Annotations.of(bean.owner())));
    Obj result = provider.isPresent() ? provider.get().applyTo(built) : built;
    heap.put(((Value.Ref) value).id(), result);
    return value;
  }
}
