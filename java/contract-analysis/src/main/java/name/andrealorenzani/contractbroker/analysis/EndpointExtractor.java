// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import com.fasterxml.jackson.databind.node.ObjectNode;
import io.swagger.v3.core.util.Json;
import io.swagger.v3.oas.models.Components;
import io.swagger.v3.oas.models.OpenAPI;
import io.swagger.v3.oas.models.Operation;
import io.swagger.v3.oas.models.PathItem;
import io.swagger.v3.oas.models.Paths;
import io.swagger.v3.oas.models.info.Info;
import io.swagger.v3.oas.models.media.Content;
import io.swagger.v3.oas.models.media.MediaType;
import io.swagger.v3.oas.models.media.Schema;
import io.swagger.v3.oas.models.parameters.Parameter;
import io.swagger.v3.oas.models.parameters.RequestBody;
import io.swagger.v3.oas.models.responses.ApiResponse;
import io.swagger.v3.oas.models.responses.ApiResponses;
import name.andrealorenzani.contractbroker.analysis.clients.RestOperation;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodNode;

/** The OpenAPI document of the endpoints that the controllers of the project expose. */
public final class EndpointExtractor {
  private static final String CONTROLLER = "org/springframework/stereotype/Controller";
  private static final String REST_CONTROLLER = Mappings.WEB + "RestController";
  private static final Pattern VARIABLE = Pattern.compile("\\{([^{}/]+)}");
  private static final List<String> ANY_METHOD = List.of("GET", "POST", "PUT", "PATCH", "DELETE");
  private static final Map<String, String> STATUS =
      Map.of("CREATED", "201", "ACCEPTED", "202", "NO_CONTENT", "204", "OK", "200");
  private static final Set<String> RESULT_WRAPPERS =
      Set.of(
          "org/springframework/http/ResponseEntity", "org/springframework/http/HttpEntity",
          "reactor/core/publisher/Mono", "java/util/concurrent/CompletableFuture",
          "java/util/concurrent/CompletionStage", "java/util/concurrent/Callable",
          "org/springframework/web/context/request/async/DeferredResult", "java/util/Optional");

  private final ProjectClasses classes;
  private final ApplicationConfig config;
  private final SchemaBuilder schemas;

  public EndpointExtractor(ProjectClasses classes, ApplicationConfig config) {
    this.classes = classes;
    this.config = config;
    this.schemas = SchemaBuilder.withComponents(classes, config);
  }

  /** Whether the class serves requests. */
  public static boolean isController(ClassNode node) {
    return (node.access & (Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT)) == 0
        && Annotations.has(Annotations.of(node), REST_CONTROLLER, CONTROLLER);
  }

  /** The OpenAPI 3.0.3 document. */
  public ObjectNode extract(String service, String version) {
    return extract(service, version, List.of());
  }

  /** The OpenAPI 3.0.3 document, with the operations of the Camel REST DSL. */
  public ObjectNode extract(String service, String version, List<RestOperation> rest) {
    Map<String, PathItem> paths = new java.util.TreeMap<>();
    for (ClassNode controller : classes.project()) {
      if (isController(controller)) {
        controller(controller, paths);
      }
    }
    rest.forEach(operation -> rest(operation, paths));
    OpenAPI document = new OpenAPI();
    document.setOpenapi("3.0.3");
    document.setInfo(new Info().title(service).version(version));
    Paths all = new Paths();
    paths.forEach(all::addPathItem);
    document.setPaths(all);
    if (!schemas.components().isEmpty()) {
      Components components = new Components();
      schemas.components().forEach(components::addSchemas);
      document.setComponents(components);
    }
    return Json.mapper().valueToTree(document);
  }

  /** The context path Camel serves its REST DSL under: its own setting, else the servlet's. */
  private String restContext() {
    String context =
        config
            .get("camel.rest.context-path")
            .or(() -> config.get("camel.servlet.mapping.context-path"))
            .orElse("");
    return context.endsWith("/*") ? context.substring(0, context.length() - 2) : context;
  }

  private void rest(RestOperation operation, Map<String, PathItem> paths) {
    String server = config.get("server.servlet.context-path").orElse("");
    String path = Mappings.join(server, restContext(), operation.path());
    PathItem item = paths.computeIfAbsent(path, k -> new PathItem());
    PathItem.HttpMethod method = PathItem.HttpMethod.valueOf(operation.verb());
    if (item.readOperationsMap().containsKey(method)) {
      return;
    }
    Operation result = new Operation();
    result.setOperationId("rest." + operation.verb().toLowerCase(Locale.ROOT) + "." + path);
    Map<String, Parameter> parameters = new LinkedHashMap<>();
    Matcher variables = VARIABLE.matcher(path);
    while (variables.find()) {
      String name = variables.group(1);
      parameters.put("path:" + name, parameter("path", name, TypeRef.STRING, true));
    }
    List<String> consumes =
        operation.consumes().isEmpty() ? List.of("application/json") : operation.consumes();
    for (RestOperation.Parameter declared : operation.params()) {
      Schema<?> schema = dataType(declared.dataType());
      switch (declared.kind()) {
        case "path" -> {
          if (parameters.containsKey("path:" + declared.name())) {
            parameters.put("path:" + declared.name(), parameter("path", declared.name(), schema, true));
          }
        }
        case "query", "header" ->
            parameters.put(
                declared.kind() + ":" + declared.name(),
                parameter(declared.kind(), declared.name(), schema, declared.required()));
        case "body" -> {
          if (operation.body() == null) {
            result.setRequestBody(body(new Schema<>(), consumes, declared.required()));
          }
        }
        default -> {
          // Form fields and cookies are not part of the compared contract.
        }
      }
    }
    if (operation.body() != null) {
      result.setRequestBody(body(schemas.schema(operation.body()), consumes, true));
    }
    if (!parameters.isEmpty()) {
      result.setParameters(new ArrayList<>(parameters.values()));
    }
    ApiResponse response = new ApiResponse().description("success");
    if (operation.result() != null) {
      Content content = new Content();
      List<String> produces =
          operation.produces().isEmpty() ? List.of("application/json") : operation.produces();
      produces.forEach(
          type -> content.addMediaType(type, new MediaType().schema(schemas.schema(operation.result()))));
      response.setContent(content);
    }
    result.setResponses(new ApiResponses().addApiResponse("200", response));
    item.operation(method, result);
  }

  private static RequestBody body(Schema<?> schema, List<String> types, boolean required) {
    Content content = new Content();
    types.forEach(type -> content.addMediaType(type, new MediaType().schema(schema)));
    RequestBody body = new RequestBody();
    body.setRequired(required);
    body.setContent(content);
    return body;
  }

  /** The schema of a Camel {@code dataType}. */
  private static Schema<?> dataType(String name) {
    return switch (name == null ? "string" : name) {
      case "int", "integer", "short" -> new io.swagger.v3.oas.models.media.IntegerSchema();
      case "long" -> new io.swagger.v3.oas.models.media.IntegerSchema().format("int64");
      case "float", "double", "number" -> new io.swagger.v3.oas.models.media.NumberSchema();
      case "boolean" -> new io.swagger.v3.oas.models.media.BooleanSchema();
      default -> new io.swagger.v3.oas.models.media.StringSchema();
    };
  }

  private static Parameter parameter(String in, String name, Schema<?> schema, boolean required) {
    Parameter parameter = new Parameter();
    parameter.setIn(in);
    parameter.setName(name);
    parameter.setRequired(required);
    parameter.setSchema(schema);
    return parameter;
  }

  /** The class, its superclasses and every interface they implement, nearest first. */
  private List<ClassNode> hierarchy(ClassNode node) {
    List<ClassNode> result = new ArrayList<>();
    Set<String> seen = new LinkedHashSet<>();
    Deque<ClassNode> interfaces = new ArrayDeque<>();
    for (ClassNode current = node;
        current != null && seen.add(current.name);
        current =
            current.superName == null ? null : classes.find(current.superName).orElse(null)) {
      result.add(current);
    }
    for (ClassNode current : List.copyOf(result)) {
      current.interfaces.forEach(i -> classes.find(i).ifPresent(interfaces::add));
    }
    while (!interfaces.isEmpty()) {
      ClassNode current = interfaces.poll();
      if (seen.add(current.name)) {
        result.add(current);
        current.interfaces.forEach(i -> classes.find(i).ifPresent(interfaces::add));
      }
    }
    return result;
  }

  private static Optional<Mappings.Mapping> mapping(List<AnnotationNode> annotations) {
    return Mappings.web(annotations).or(() -> Mappings.exchange(annotations));
  }

  private void controller(ClassNode controller, Map<String, PathItem> paths) {
    List<ClassNode> hierarchy = hierarchy(controller);
    List<String> prefixes =
        hierarchy.stream()
            .map(c -> mapping(Annotations.of(c)))
            .flatMap(Optional::stream)
            .findFirst()
            .map(Mappings.Mapping::paths)
            .filter(p -> !p.isEmpty())
            .orElse(List.of(""));
    // The same method may be declared in several levels: annotations add up, nearest first.
    Map<String, List<Declared>> methods = new LinkedHashMap<>();
    for (ClassNode level : hierarchy) {
      for (MethodNode method : level.methods) {
        if ((method.access & (Opcodes.ACC_STATIC | Opcodes.ACC_SYNTHETIC | Opcodes.ACC_BRIDGE))
            == 0) {
          methods
              .computeIfAbsent(method.name + method.desc, k -> new ArrayList<>())
              .add(new Declared(level, method));
        }
      }
    }
    String context =
        config
            .get("server.servlet.context-path")
            .or(() -> config.get("spring.webflux.base-path"))
            .orElse("");
    for (List<Declared> declarations : methods.values()) {
      declarations.stream()
          .map(d -> mapping(Annotations.of(d.method())))
          .flatMap(Optional::stream)
          .findFirst()
          .ifPresent(
              found -> {
                List<String> own = found.paths().isEmpty() ? List.of("") : found.paths();
                for (String prefix : prefixes) {
                  for (String suffix : own) {
                    String path = Mappings.join(context, resolve(prefix), resolve(suffix));
                    add(paths, path, found, controller, declarations);
                  }
                }
              });
    }
  }

  private record Declared(ClassNode owner, MethodNode method) {}

  private String resolve(String path) {
    return config.resolve(path).orElse(path);
  }

  private void add(
      Map<String, PathItem> paths,
      String path,
      Mappings.Mapping mapping,
      ClassNode controller,
      List<Declared> declarations) {
    List<String> verbs = mapping.methods().isEmpty() ? ANY_METHOD : mapping.methods();
    PathItem item = paths.computeIfAbsent(path, k -> new PathItem());
    for (String verb : verbs) {
      PathItem.HttpMethod method = PathItem.HttpMethod.valueOf(verb.toUpperCase(Locale.ROOT));
      if (!item.readOperationsMap().containsKey(method)) {
        item.operation(method, operation(path, verb, controller, declarations));
      }
    }
  }

  private Operation operation(
      String path, String verb, ClassNode controller, List<Declared> declarations) {
    Declared first = declarations.get(0);
    Operation operation = new Operation();
    String simple = controller.name.substring(controller.name.lastIndexOf('/') + 1);
    operation.setOperationId(
        simple + "." + first.method().name + "." + verb.toLowerCase(Locale.ROOT) + "." + path);
    Map<String, Parameter> parameters = new LinkedHashMap<>();
    Matcher variables = VARIABLE.matcher(path);
    while (variables.find()) {
      String name = variables.group(1);
      parameters.put("path:" + name, parameter("path", name, TypeRef.STRING, true));
    }
    MethodNode generic = first.method();
    TypeRef.Method types = Kotlin.method(TypeRef.Method.of(generic.desc, generic.signature));
    for (int i = 0; i < types.parameters().size(); i++) {
      List<AnnotationNode> annotations = new ArrayList<>();
      for (Declared declared : declarations) {
        annotations.addAll(Annotations.ofParameter(declared.method(), i));
      }
      String name = Mappings.parameterName(first.method(), i);
      parameter(operation, parameters, types.parameters().get(i), name, annotations);
    }
    if (!parameters.isEmpty()) {
      operation.setParameters(new ArrayList<>(parameters.values()));
    }
    operation.setResponses(responses(controller, declarations, types.result()));
    return operation;
  }

  private Parameter parameter(String in, String name, TypeRef type, boolean required) {
    Parameter parameter = new Parameter();
    parameter.setIn(in);
    parameter.setName(name);
    parameter.setRequired(required);
    parameter.setSchema(schemas.schema(type));
    return parameter;
  }

  private void parameter(
      Operation operation,
      Map<String, Parameter> parameters,
      TypeRef declared,
      String javaName,
      List<AnnotationNode> annotations) {
    boolean wrapped = declared.name().equals("java/util/Optional");
    TypeRef type = wrapped ? declared.arg(0) : declared;
    // A nullable Kotlin parameter is optional to Spring, as an Optional one is.
    boolean optional = wrapped || Annotations.has(annotations, Kotlin.NULLABLE);
    for (AnnotationNode annotation : annotations) {
      if (!annotation.desc.startsWith("L" + Mappings.WEB)) {
        continue;
      }
      String kind = annotation.desc.substring(Mappings.WEB.length() + 1).replace(";", "");
      String name = Annotations.string(annotation, "name", "value").orElse(javaName);
      boolean required =
          Annotations.flag(annotation, "required", true)
              && !optional
              && Annotations.value(annotation, "defaultValue") == null;
      switch (kind) {
        case "PathVariable" -> {
          if (parameters.containsKey("path:" + name)) {
            parameters.put("path:" + name, parameter("path", name, type, true));
          }
        }
        case "RequestParam" -> {
          if (isMap(type)) {
            operation.addExtension("x-open-query", true);
          } else if (isFile(type)) {
            multipart(operation, name, required);
          } else {
            parameters.put("query:" + name, parameter("query", name, type, required));
          }
        }
        case "RequestHeader" -> {
          if (isMap(type) || type.name().equals("org/springframework/http/HttpHeaders")) {
            operation.addExtension("x-open-headers", true);
          } else {
            parameters.put("header:" + name, parameter("header", name, type, required));
          }
        }
        case "RequestBody" -> {
          RequestBody body = new RequestBody();
          body.setRequired(Annotations.flag(annotation, "required", true) && !optional);
          body.setContent(json(schemas.schema(type)));
          operation.setRequestBody(body);
        }
        case "RequestPart" -> multipart(operation, name, required);
        case "ModelAttribute" -> modelAttribute(parameters, type);
        default -> {
          // Cookies, matrix variables and the like are not part of the compared contract.
        }
      }
      return;
    }
    if (type.name().equals("org/springframework/data/domain/Pageable")) {
      parameters.put("query:page", parameter("query", "page", TypeRef.of("int"), false));
      parameters.put("query:size", parameter("query", "size", TypeRef.of("int"), false));
      parameters.put("query:sort", parameter("query", "sort", TypeRef.STRING, false));
    } else if (!annotations.isEmpty() && !onlyValidation(annotations)) {
      return;
    } else if (schemas.isSimple(type)) {
      parameters.put("query:" + javaName, parameter("query", javaName, type, false));
    } else if (classes.isProject(type.name())) {
      modelAttribute(parameters, type);
    }
  }

  private static boolean onlyValidation(List<AnnotationNode> annotations) {
    return annotations.stream()
        .allMatch(
            a -> a.desc.contains("/validation/") || a.desc.startsWith("L" + Kotlin.JETBRAINS));
  }

  private static boolean isMap(TypeRef type) {
    return type.name().endsWith("Map");
  }

  private static boolean isFile(TypeRef type) {
    String file = "org/springframework/web/multipart/MultipartFile";
    return type.name().equals(file) || (!type.args().isEmpty() && type.arg(0).name().equals(file));
  }

  /** The simple properties of an object bound from the query. */
  private void modelAttribute(Map<String, Parameter> parameters, TypeRef type) {
    SchemaBuilder inline = SchemaBuilder.inline(classes, config);
    Map<?, ?> properties = inline.schema(type).getProperties();
    if (properties != null) {
      properties.forEach(
          (name, schema) -> {
            Parameter parameter = new Parameter().in("query").name((String) name).required(false);
            parameter.setSchema((Schema<?>) schema);
            parameters.putIfAbsent("query:" + name, parameter);
          });
    }
  }

  @SuppressWarnings("unchecked")
  private static void multipart(Operation operation, String name, boolean required) {
    RequestBody body = operation.getRequestBody();
    if (body == null) {
      Schema<Object> object = new Schema<>();
      object.setType("object");
      body = new RequestBody();
      body.setContent(
          new Content().addMediaType("multipart/form-data", new MediaType().schema(object)));
      operation.setRequestBody(body);
    }
    Schema<Object> part = new Schema<>();
    Schema<Object> object =
        (Schema<Object>) body.getContent().get("multipart/form-data").getSchema();
    object.addProperty(name, part);
    if (required) {
      body.setRequired(true);
    }
  }

  private static Content json(Schema<?> schema) {
    return new Content().addMediaType("application/json", new MediaType().schema(schema));
  }

  private ApiResponses responses(
      ClassNode controller, List<Declared> declarations, TypeRef declared) {
    String status = "200";
    boolean body = Annotations.has(Annotations.of(controller), REST_CONTROLLER)
        || Annotations.has(Annotations.of(controller), Mappings.WEB + "ResponseBody");
    for (Declared level : declarations) {
      List<AnnotationNode> annotations = Annotations.of(level.method());
      body |= Annotations.has(annotations, Mappings.WEB + "ResponseBody");
      Optional<AnnotationNode> chosen =
          Annotations.find(annotations, Mappings.WEB + "ResponseStatus");
      if (chosen.isPresent()) {
        status =
            Annotations.string(chosen.get(), "code", "value")
                .map(name -> STATUS.getOrDefault(name, "200"))
                .orElse("200");
        break;
      }
    }
    TypeRef type = declared;
    while (RESULT_WRAPPERS.contains(type.name())) {
      // A response entity is a body even in a controller that renders views.
      body |= type.name().startsWith("org/springframework/http/");
      type = type.arg(0);
    }
    ApiResponse response = new ApiResponse().description("success");
    if (body && !type.name().equals("void") && !type.name().equals("java/lang/Void")
        && !type.name().equals(Kotlin.UNIT)) {
      response.setContent(json(schemas.schema(type)));
    }
    return new ApiResponses().addApiResponse(status, response);
  }
}
