// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import com.fasterxml.jackson.databind.JsonNode;
import io.swagger.v3.core.util.Json;
import io.swagger.v3.oas.models.media.Schema;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.RecordComponentNode;

/**
 * OpenAPI schemas of Java types, as Jackson would serialise them. With components, classes become
 * named schemas referred to with {@code $ref}; without, everything is inline and recursion stops
 * at an object without properties.
 */
public final class SchemaBuilder {
  /** The marker of EXPECTED data in a definition (additive, the schema version stays 1). */
  public static final String EXPECTED = name.andrealorenzani.contractbroker.core.check.ExpectedFields.MARKER;

  private static final String EXPECTED_ANNOTATION = "name/andrealorenzani/contractbroker/ContractExpected";

  // The package of the annotations in the analysed project, for Jackson 2 and 3 alike. Joined at
  // run time: the plugin's shaded jar relocates Jackson, and would rewrite a constant too.
  private static final String JACKSON =
      String.join("/", "com", "fasterxml", "jackson", "annotation", "");
  private static final int MAX_DEPTH = 24;

  private static final Map<String, String[]> SCALARS = new HashMap<>();
  private static final Set<String> ARRAYS =
      Set.of(
          "java/util/List", "java/util/Set", "java/util/Collection", "java/lang/Iterable",
          "java/util/ArrayList", "java/util/LinkedList", "java/util/HashSet",
          "java/util/LinkedHashSet", "java/util/TreeSet", "java/util/SortedSet", "java/util/Queue",
          "java/util/Deque", "java/util/stream/Stream", "reactor/core/publisher/Flux",
          Kotlin.FLOW);
  private static final Set<String> MAPS =
      Set.of(
          "java/util/Map", "java/util/HashMap", "java/util/LinkedHashMap", "java/util/TreeMap",
          "java/util/SortedMap", "java/util/concurrent/ConcurrentHashMap",
          "org/springframework/util/MultiValueMap");
  private static final Set<String> WRAPPERS =
      Set.of(
          "java/util/Optional", "reactor/core/publisher/Mono",
          "java/util/concurrent/atomic/AtomicReference");

  static {
    scalar("boolean", null, "boolean", "java/lang/Boolean");
    scalar("integer", "int32", "byte", "short", "int", "java/lang/Byte", "java/lang/Short",
        "java/lang/Integer", "java/util/concurrent/atomic/AtomicInteger", "java/util/OptionalInt");
    scalar("integer", "int64", "long", "java/lang/Long",
        "java/util/concurrent/atomic/AtomicLong", "java/util/OptionalLong");
    scalar("integer", null, "java/math/BigInteger");
    scalar("number", "float", "float", "java/lang/Float");
    scalar("number", "double", "double", "java/lang/Double", "java/util/OptionalDouble");
    scalar("number", null, "java/math/BigDecimal", "java/lang/Number");
    scalar("string", null, "char", "java/lang/Character", "java/lang/String",
        "java/lang/CharSequence", "java/time/LocalTime", "java/time/Duration", "java/time/Period",
        "java/time/ZoneId", "java/time/Year", "java/time/YearMonth", "java/net/URL",
        "java/util/Locale", "java/util/Currency");
    scalar("string", "uri", "java/net/URI");
    scalar("string", "uuid", "java/util/UUID");
    scalar("string", "date", "java/time/LocalDate");
    scalar("string", "date-time", "java/time/Instant", "java/time/OffsetDateTime",
        "java/time/ZonedDateTime", "java/time/LocalDateTime", "java/util/Date");
  }

  private static void scalar(String type, String format, String... names) {
    for (String name : names) {
      SCALARS.put(name, new String[] {type, format});
    }
  }

  private final ProjectClasses classes;
  private final boolean snakeCase;
  private final Map<String, Schema<?>> components;
  private final Map<TypeRef, String> names = new HashMap<>();

  private SchemaBuilder(
      ProjectClasses classes, boolean snakeCase, Map<String, Schema<?>> components) {
    this.classes = classes;
    this.snakeCase = snakeCase;
    this.components = components;
  }

  /** Schemas written inline. */
  public static SchemaBuilder inline(ProjectClasses classes, ApplicationConfig config) {
    return new SchemaBuilder(classes, isSnakeCase(config), null);
  }

  /** Schemas of classes collected as named components. */
  public static SchemaBuilder withComponents(ProjectClasses classes, ApplicationConfig config) {
    return new SchemaBuilder(classes, isSnakeCase(config), new LinkedHashMap<>());
  }

  private static boolean isSnakeCase(ApplicationConfig config) {
    return config
        .get("spring.jackson.property-naming-strategy")
        .map(s -> s.toUpperCase(Locale.ROOT).contains("SNAKE"))
        .orElse(false);
  }

  /** The named schemas collected so far; empty for an inline builder. */
  public Map<String, Schema<?>> components() {
    return components == null ? Map.of() : components;
  }

  /** The schema of a type. */
  public Schema<?> schema(TypeRef type) {
    return schema(type, new HashSet<>(), 0);
  }

  /** The schema of a type as JSON. */
  public JsonNode json(TypeRef type) {
    return Json.mapper().valueToTree(schema(type));
  }

  /** Whether the type is a single value, such as a number, a text or an enum. */
  public boolean isSimple(TypeRef type) {
    return SCALARS.containsKey(type.name())
        || classes.find(type.name()).map(c -> (c.access & Opcodes.ACC_ENUM) != 0).orElse(false);
  }

  private static Schema<Object> typed(String type, String format) {
    Schema<Object> schema = new Schema<>();
    schema.setType(type);
    schema.setFormat(format);
    return schema;
  }

  private Schema<?> schema(TypeRef type, Set<TypeRef> open, int depth) {
    String name = type.name();
    String[] scalar = SCALARS.get(name);
    if (scalar != null) {
      return typed(scalar[0], scalar[1]);
    }
    if (depth > MAX_DEPTH || name.startsWith("?")) {
      return new Schema<>();
    }
    if (name.equals("[]")) {
      if (type.arg(0).name().equals("byte")) {
        return typed("string", "binary");
      }
      return array(type.arg(0), open, depth);
    }
    if (ARRAYS.contains(name)) {
      return array(type.arg(0), open, depth);
    }
    if (MAPS.contains(name)) {
      Schema<Object> map = typed("object", null);
      if (type.args().size() == 2) {
        map.setAdditionalProperties(schema(type.arg(1), open, depth + 1));
      }
      return map;
    }
    if (WRAPPERS.contains(name)) {
      return schema(type.arg(0), open, depth + 1);
    }
    if (name.startsWith("java/") || name.startsWith("javax/") || name.endsWith("/JsonNode")) {
      return new Schema<>();
    }
    Optional<ClassNode> found = classes.find(name);
    if (found.isEmpty() || (found.get().access & Opcodes.ACC_INTERFACE) != 0) {
      return new Schema<>();
    }
    ClassNode node = found.get();
    if ((node.access & Opcodes.ACC_ENUM) != 0) {
      return enumeration(node);
    }
    if (node.superName != null && ARRAYS.contains(node.superName)) {
      return typed("array", null);
    }
    return named(type, node, open, depth);
  }

  private Schema<?> array(TypeRef element, Set<TypeRef> open, int depth) {
    Schema<Object> array = typed("array", null);
    array.setItems(schema(element, open, depth + 1));
    return array;
  }

  private Schema<?> enumeration(ClassNode node) {
    for (MethodNode method : node.methods) {
      if (Annotations.has(Annotations.of(method), JACKSON + "JsonValue")) {
        return schema(TypeRef.of(Type.getReturnType(method.desc)), new HashSet<>(), 1);
      }
    }
    Schema<Object> schema = typed("string", null);
    List<Object> values = new ArrayList<>();
    for (FieldNode field : node.fields) {
      if ((field.access & Opcodes.ACC_ENUM) != 0) {
        values.add(
            Annotations.find(Annotations.of(field), JACKSON + "JsonProperty")
                .flatMap(a -> Annotations.string(a, "value"))
                .orElse(field.name));
      }
    }
    schema.setEnum(values);
    return schema;
  }

  private Schema<?> named(TypeRef type, ClassNode node, Set<TypeRef> open, int depth) {
    if (components == null) {
      if (!open.add(type)) {
        return typed("object", null);
      }
      Schema<?> schema = object(type, node, open, depth);
      open.remove(type);
      return schema;
    }
    String name = names.get(type);
    if (name == null) {
      name = unusedName(type);
      names.put(type, name);
      components.put(name, new Schema<>());
      components.put(name, object(type, node, open, depth));
    }
    Schema<Object> reference = new Schema<>();
    reference.set$ref("#/components/schemas/" + name);
    return reference;
  }

  private String unusedName(TypeRef type) {
    String base = simpleName(type);
    String name = base;
    for (int i = 2; components.containsKey(name); i++) {
      name = base + i;
    }
    return name;
  }

  private static String simpleName(TypeRef type) {
    StringBuilder name =
        new StringBuilder(
            type.name().substring(type.name().lastIndexOf('/') + 1).replaceAll("[^A-Za-z0-9]", ""));
    type.args().forEach(arg -> name.append(simpleName(arg)));
    return name.toString();
  }

  /** One property of a class while it is collected. */
  private static final class Property {
    TypeRef type;
    final List<AnnotationNode> annotations = new ArrayList<>();
    boolean visible;
  }

  private Schema<?> object(TypeRef type, ClassNode node, Set<TypeRef> open, int depth) {
    Map<String, Property> properties = new LinkedHashMap<>();
    Set<String> ignored = new HashSet<>();
    boolean snake = snakeCase;
    ClassNode current = node;
    TypeRef currentType = type;
    List<Map<String, Property>> levels = new ArrayList<>();
    while (current != null) {
      Map<String, TypeRef> bindings = bindings(current, currentType);
      for (AnnotationNode annotation : Annotations.of(current)) {
        if (annotation.desc.equals("L" + JACKSON + "JsonIgnoreProperties;")) {
          ignored.addAll(Annotations.strings(annotation, "value"));
        }
        if (annotation.desc.endsWith("/JsonNaming;")
            && String.valueOf(Annotations.value(annotation, "value")).contains("SnakeCase")) {
          snake = true;
        }
      }
      levels.add(collect(current, bindings));
      TypeRef parent =
          current.signature != null
              ? substitute(TypeRef.Declaration.parse(current.signature).superType(), bindings)
              : TypeRef.of(current.superName == null ? "java/lang/Object" : current.superName);
      currentType = parent;
      current =
          parent.name().startsWith("java/") ? null : classes.find(parent.name()).orElse(null);
    }
    // Properties of superclasses come first.
    for (int i = levels.size() - 1; i >= 0; i--) {
      properties.putAll(levels.get(i));
    }
    boolean anyVisible = properties.values().stream().anyMatch(p -> p.visible);
    Schema<Object> schema = typed("object", null);
    List<String> required = new ArrayList<>();
    for (var entry : properties.entrySet()) {
      Property property = entry.getValue();
      if ((anyVisible && !property.visible)
          || ignored.contains(entry.getKey())
          || isIgnored(property.annotations)) {
        continue;
      }
      Optional<AnnotationNode> json =
          property.annotations.stream()
              .filter(a -> a.desc.equals("L" + JACKSON + "JsonProperty;"))
              .findFirst();
      String fallback =
          snake
              ? ApplicationConfig.kebab(entry.getKey()).replace('-', '_')
              : entry.getKey();
      String wire = json.flatMap(a -> Annotations.string(a, "value")).orElse(fallback);
      Schema<?> value = schema(property.type, open, depth + 1);
      if (json.map(a -> Annotations.strings(a, "access").contains("READ_ONLY")).orElse(false)) {
        value.setReadOnly(true);
      }
      if (property.annotations.stream().anyMatch(SchemaBuilder::isExpected)) {
        value.addExtension(EXPECTED, true);
      }
      schema.addProperty(wire, value);
      if (json.map(a -> Annotations.flag(a, "required", false)).orElse(false)
          || property.annotations.stream().anyMatch(SchemaBuilder::isRequiredConstraint)) {
        required.add(wire);
      }
    }
    if (!required.isEmpty()) {
      schema.setRequired(required);
    }
    return schema;
  }

  private static boolean isIgnored(List<AnnotationNode> annotations) {
    return annotations.stream()
        .anyMatch(
            a ->
                a.desc.equals("L" + JACKSON + "JsonIgnore;")
                    && Annotations.flag(a, "value", true));
  }

  /** The standard annotations that make an input item mandatory (the fixed list of ADR-263). */
  static boolean isRequiredConstraint(AnnotationNode annotation) {
    return annotation.desc.matches(
        "L(jakarta|javax)/validation/constraints/Not(Null|Blank|Empty);"
            + "|Lorg/jetbrains/annotations/NotNull;"
            + "|Lorg/springframework/lang/NonNull;"
            + "|Ljavax/annotation/Nonnull;");
  }

  /** EXPECTED data: the contract annotation or a standard not-null annotation (REQ-210). */
  private static boolean isExpected(AnnotationNode annotation) {
    return annotation.desc.equals("L" + EXPECTED_ANNOTATION + ";")
        || isRequiredConstraint(annotation);
  }

  private Map<String, Property> collect(ClassNode node, Map<String, TypeRef> bindings) {
    Map<String, Property> properties = new LinkedHashMap<>();
    if (node.recordComponents != null) {
      for (RecordComponentNode component : node.recordComponents) {
        Property property = new Property();
        String signature =
            component.signature != null ? component.signature : component.descriptor;
        property.type = substitute(TypeRef.parse(signature), bindings);
        property.visible = true;
        property.annotations.addAll(
            Annotations.join(component.visibleAnnotations, component.invisibleAnnotations));
        for (FieldNode field : node.fields) {
          if (field.name.equals(component.name)) {
            property.annotations.addAll(Annotations.of(field));
          }
        }
        for (MethodNode method : node.methods) {
          if (method.name.equals(component.name) && method.desc.startsWith("()")) {
            property.annotations.addAll(Annotations.of(method));
          }
        }
        properties.put(component.name, property);
      }
      return properties;
    }
    for (FieldNode field : node.fields) {
      if ((field.access & (Opcodes.ACC_STATIC | Opcodes.ACC_TRANSIENT | Opcodes.ACC_SYNTHETIC))
          != 0) {
        continue;
      }
      Property property = new Property();
      String signature = field.signature != null ? field.signature : field.desc;
      property.type = substitute(TypeRef.parse(signature), bindings);
      property.visible = (field.access & Opcodes.ACC_PUBLIC) != 0;
      property.annotations.addAll(Annotations.of(field));
      properties.put(field.name, property);
    }
    for (MethodNode method : node.methods) {
      Optional<String> name = getterProperty(method);
      if (name.isPresent()) {
        Property property = properties.computeIfAbsent(name.get(), k -> new Property());
        if (property.type == null) {
          TypeRef.Method types = TypeRef.Method.of(method.desc, method.signature);
          property.type = substitute(types.result(), bindings);
        }
        property.visible = true;
        property.annotations.addAll(Annotations.of(method));
      }
    }
    if (Kotlin.isKotlin(node)) {
      constructorAnnotations(node, properties);
    }
    return properties;
  }

  /**
   * Kotlin puts the annotations of a property declared in the constructor on the parameter, where
   * Jackson reads them.
   */
  private static void constructorAnnotations(ClassNode node, Map<String, Property> properties) {
    for (MethodNode method : node.methods) {
      if (!method.name.equals("<init>") || (method.access & Opcodes.ACC_SYNTHETIC) != 0) {
        continue;
      }
      int parameters = Type.getArgumentTypes(method.desc).length;
      for (int i = 0; i < parameters; i++) {
        Property property = properties.get(Mappings.parameterName(method, i));
        if (property != null) {
          property.annotations.addAll(Annotations.ofParameter(method, i));
        }
      }
    }
  }

  private static Optional<String> getterProperty(MethodNode method) {
    if ((method.access & Opcodes.ACC_PUBLIC) == 0
        || (method.access & (Opcodes.ACC_STATIC | Opcodes.ACC_SYNTHETIC | Opcodes.ACC_BRIDGE)) != 0
        || !method.desc.startsWith("()")
        || method.desc.endsWith(")V")) {
      return Optional.empty();
    }
    String name = method.name;
    if (name.startsWith("get") && name.length() > 3) {
      return Optional.of(decapitalize(name.substring(3)));
    }
    if (name.startsWith("is") && name.length() > 2 && method.desc.endsWith(")Z")) {
      return Optional.of(decapitalize(name.substring(2)));
    }
    return Optional.empty();
  }

  /** The Jackson way: every leading capital becomes small, so {@code URL} gives {@code url}. */
  static String decapitalize(String name) {
    char[] letters = name.toCharArray();
    for (int i = 0; i < letters.length && Character.isUpperCase(letters[i]); i++) {
      letters[i] = Character.toLowerCase(letters[i]);
    }
    return new String(letters);
  }

  private static Map<String, TypeRef> bindings(ClassNode node, TypeRef type) {
    Map<String, TypeRef> bindings = new HashMap<>();
    if (node.signature != null) {
      List<String> variables = TypeRef.Declaration.parse(node.signature).variables();
      for (int i = 0; i < variables.size() && i < type.args().size(); i++) {
        bindings.put("?" + variables.get(i), type.args().get(i));
      }
    }
    return bindings;
  }

  private static TypeRef substitute(TypeRef type, Map<String, TypeRef> bindings) {
    TypeRef bound = bindings.get(type.name());
    if (bound != null) {
      return bound;
    }
    if (type.args().isEmpty()) {
      return type;
    }
    return new TypeRef(
        type.name(), type.args().stream().map(a -> substitute(a, bindings)).toList());
  }
}
