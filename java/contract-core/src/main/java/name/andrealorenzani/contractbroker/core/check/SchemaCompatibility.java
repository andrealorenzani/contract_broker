// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.databind.JsonNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Compares the schema a consumer uses (inline) with the schema a provider declares (it may refer to
 * the components of its document).
 */
final class SchemaCompatibility {
  /** Deeper structures are not compared. */
  private static final int MAX_DEPTH = 32;

  /** Most values compared for one call: self-referring choices would otherwise never end. */
  private static final int MAX_STEPS = 20_000;

  private final JsonNode document;
  private final List<String> problems;

  private final int[] steps;

  SchemaCompatibility(JsonNode document, List<String> problems) {
    this(document, problems, new int[1]);
  }

  private SchemaCompatibility(JsonNode document, List<String> problems, int[] steps) {
    this.document = document;
    this.problems = problems;
    this.steps = steps;
  }

  private boolean exhausted(int depth) {
    return depth > MAX_DEPTH || ++steps[0] > MAX_STEPS;
  }

  /** The provider's view of one value: composed and referenced schemas merged. */
  private static final class Shape {
    String type;
    String format;
    JsonNode items;
    boolean open;
    final Map<String, JsonNode> properties = new LinkedHashMap<>();
    final Set<String> required = new HashSet<>();
  }

  /** The consumer sends a value: the provider must accept it. */
  void request(String where, JsonNode sent, JsonNode accepted) {
    request(where, sent, accepted, 0);
  }

  private void request(String where, JsonNode sent, JsonNode accepted, int depth) {
    if (sent == null || exhausted(depth)) {
      return;
    }
    List<JsonNode> alternatives = alternatives(accepted);
    if (alternatives.size() > 1) {
      anyOf(alternatives, (shape, found) -> found.request(where, sent, shape, depth + 1));
      return;
    }
    Shape provider = shape(accepted);
    String type = type(sent);
    if (!assignable(type, sent.path("format").asText(null), provider.type, provider.format)) {
      problems.add(where + " has type " + type + " but the provider expects " + describe(provider));
      return;
    }
    if (sent.has("items") && provider.items != null) {
      request(where + "[]", sent.get("items"), provider.items, depth + 1);
    }
    JsonNode properties = sent.get("properties");
    if (properties == null) {
      return;
    }
    for (var property : properties.properties()) {
      JsonNode target = provider.properties.get(property.getKey());
      // An additional field is ignored by the provider, so it breaks nothing.
      if (target != null) {
        request(where + "." + property.getKey(), property.getValue(), target, depth + 1);
      }
    }
    for (String name : provider.required) {
      if (!properties.has(name)) {
        problems.add(where + "." + name + " is required by the provider and is not sent");
      }
    }
  }

  /** The consumer reads a value: the provider must deliver it. */
  void response(String where, JsonNode read, JsonNode delivered) {
    response(where, read, delivered, 0);
  }

  private void response(String where, JsonNode read, JsonNode delivered, int depth) {
    if (read == null || exhausted(depth)) {
      return;
    }
    List<JsonNode> alternatives = alternatives(delivered);
    if (alternatives.size() > 1) {
      anyOf(alternatives, (shape, found) -> found.response(where, read, shape, depth + 1));
      return;
    }
    Shape provider = shape(delivered);
    String type = type(read);
    if (!assignable(provider.type, provider.format, type, read.path("format").asText(null))) {
      problems.add(
          where + " is read as " + type + " but the provider delivers " + describe(provider));
      return;
    }
    if (read.has("items") && provider.items != null) {
      response(where + "[]", read.get("items"), provider.items, depth + 1);
    }
    JsonNode properties = read.get("properties");
    if (properties == null || (provider.properties.isEmpty() && provider.open)) {
      return;
    }
    for (var property : properties.properties()) {
      JsonNode source = provider.properties.get(property.getKey());
      if (source == null) {
        problems.add(where + "." + property.getKey() + " is read but the provider no longer has it");
      } else {
        response(where + "." + property.getKey(), property.getValue(), source, depth + 1);
      }
    }
  }

  private interface Comparison {
    void run(JsonNode alternative, SchemaCompatibility into);
  }

  /** With oneOf or anyOf, one matching branch is enough. */
  private void anyOf(List<JsonNode> alternatives, Comparison comparison) {
    List<String> first = null;
    for (JsonNode alternative : alternatives) {
      List<String> found = new ArrayList<>();
      comparison.run(alternative, new SchemaCompatibility(document, found, steps));
      if (found.isEmpty()) {
        return;
      }
      first = first == null ? found : first;
    }
    problems.addAll(first);
  }

  private List<JsonNode> alternatives(JsonNode schema) {
    JsonNode target = resolve(schema);
    List<JsonNode> branches = new ArrayList<>();
    for (String keyword : List.of("oneOf", "anyOf")) {
      for (JsonNode branch : target.path(keyword)) {
        if (!"null".equals(branch.path("type").asText())) {
          branches.add(branch);
        }
      }
    }
    return branches.isEmpty() ? List.of(target) : branches;
  }

  private JsonNode resolve(JsonNode node) {
    return References.resolve(document, node);
  }

  private Shape shape(JsonNode schema) {
    Shape shape = new Shape();
    merge(shape, schema, new HashSet<>());
    if (shape.type == null && !shape.properties.isEmpty()) {
      shape.type = "object";
    }
    if (shape.properties.isEmpty()
        && (shape.type == null || "object".equals(shape.type))) {
      shape.open = true;
    }
    return shape;
  }

  private void merge(Shape shape, JsonNode schema, Set<JsonNode> seen) {
    JsonNode node = resolve(schema);
    if (!seen.add(node)) {
      return;
    }
    List<JsonNode> branches = alternatives(node);
    if (branches.size() == 1 && branches.get(0) != node) {
      merge(shape, branches.get(0), seen);
    }
    if (shape.type == null) {
      shape.type = type(node);
    }
    if (shape.format == null) {
      shape.format = node.path("format").asText(null);
    }
    if (shape.items == null) {
      shape.items = node.get("items");
    }
    for (var property : node.path("properties").properties()) {
      shape.properties.putIfAbsent(property.getKey(), property.getValue());
    }
    for (JsonNode name : node.path("required")) {
      // A read-only field is never sent by a client, even when it is listed as required.
      if (!node.path("properties").path(name.asText()).path("readOnly").asBoolean()) {
        shape.required.add(name.asText());
      }
    }
    for (JsonNode part : node.path("allOf")) {
      merge(shape, part, seen);
    }
  }

  /** The type of a schema; OpenAPI 3.1 type arrays count their first type that is not null. */
  private static String type(JsonNode schema) {
    JsonNode type = schema.path("type");
    if (type.isTextual()) {
      return type.asText();
    }
    for (JsonNode candidate : type) {
      if (!"null".equals(candidate.asText())) {
        return candidate.asText();
      }
    }
    return null;
  }

  /** Whether every value of the source type fits the target type. Unknown types are accepted. */
  private static boolean assignable(
      String source, String sourceFormat, String target, String targetFormat) {
    if (source == null || target == null) {
      return true;
    }
    if (source.equals(target)) {
      return !("integer".equals(source)
          && "int64".equals(sourceFormat)
          && "int32".equals(targetFormat));
    }
    return "integer".equals(source) && "number".equals(target);
  }

  private static String describe(Shape shape) {
    return shape.format == null ? shape.type : shape.type + " (" + shape.format + ")";
  }
}
