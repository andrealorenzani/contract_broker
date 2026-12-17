// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.databind.JsonNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * The EXPECTED data a provider promised: a response field of the previous definition that is flagged
 * {@code x-contract-expected} (or listed as required, which {@code @NotNull} gives) must still be
 * in the new definition. Only the success responses of operations that still exist are compared:
 * removing a whole operation is the business of the consumers that call it.
 */
public final class ExpectedFields {
  /** The marker of EXPECTED data in a definition. */
  public static final String MARKER = "x-contract-expected";

  private static final int MAX_DEPTH = 16;
  private static final Set<String> METHODS =
      Set.of("get", "put", "post", "delete", "options", "head", "patch", "trace");

  private ExpectedFields() {}

  /** The problems of the new definition against the previous one; empty when the promise holds. */
  public static List<String> removed(JsonNode previous, JsonNode current) {
    List<String> problems = new ArrayList<>();
    for (var path : previous.path("paths").properties()) {
      JsonNode before = References.resolve(previous, path.getValue());
      JsonNode after = References.resolve(current, current.path("paths").path(path.getKey()));
      for (var operation : before.properties()) {
        if (!METHODS.contains(operation.getKey()) || !after.path(operation.getKey()).isObject()) {
          continue;
        }
        String where =
            operation.getKey().toUpperCase(java.util.Locale.ROOT) + " " + path.getKey()
                + " response";
        JsonNode oldSchema = successSchema(previous, operation.getValue());
        JsonNode newSchema = successSchema(current, after.path(operation.getKey()));
        if (oldSchema != null && newSchema != null) {
          compare(previous, oldSchema, current, newSchema, where, 0, problems);
        }
      }
    }
    return problems;
  }

  private static void compare(
      JsonNode oldDocument,
      JsonNode oldSchema,
      JsonNode newDocument,
      JsonNode newSchema,
      String where,
      int depth,
      List<String> problems) {
    if (depth > MAX_DEPTH) {
      return;
    }
    JsonNode before = References.resolve(oldDocument, oldSchema);
    JsonNode after = References.resolve(newDocument, newSchema);
    if (before.has("items") && after.has("items")) {
      compare(oldDocument, before.get("items"), newDocument, after.get("items"), where + "[]",
          depth + 1, problems);
    }
    JsonNode required = before.path("required");
    for (var property : before.path("properties").properties()) {
      boolean expected =
          property.getValue().path(MARKER).asBoolean()
              || References.resolve(oldDocument, property.getValue()).path(MARKER).asBoolean()
              || contains(required, property.getKey());
      JsonNode now = property(newDocument, after, property.getKey(), 0);
      if (now == null) {
        if (expected) {
          problems.add(
              where + "." + property.getKey()
                  + " is flagged EXPECTED by the previous version and the provider no longer has it");
        }
        continue;
      }
      compare(oldDocument, property.getValue(), newDocument, now, where + "." + property.getKey(),
          depth + 1, problems);
    }
  }

  private static boolean contains(JsonNode names, String name) {
    for (JsonNode candidate : names) {
      if (name.equals(candidate.asText())) {
        return true;
      }
    }
    return false;
  }

  /** A property of the schema or of the schemas it is composed of; null when it has none. */
  private static JsonNode property(JsonNode document, JsonNode schema, String name, int depth) {
    JsonNode node = References.resolve(document, schema);
    JsonNode direct = node.path("properties").get(name);
    if (direct != null || depth > MAX_DEPTH) {
      return direct;
    }
    for (String keyword : List.of("allOf", "oneOf", "anyOf")) {
      for (JsonNode part : node.path(keyword)) {
        JsonNode found = property(document, part, name, depth + 1);
        if (found != null) {
          return found;
        }
      }
    }
    return null;
  }

  /** The schema of the first success response; null when the operation declares none. */
  private static JsonNode successSchema(JsonNode document, JsonNode operation) {
    JsonNode responses = operation.path("responses");
    List<String> codes = new ArrayList<>();
    responses.fieldNames().forEachRemaining(codes::add);
    String code = codes.stream().filter(c -> c.startsWith("2")).sorted().findFirst().orElse(null);
    if (code == null) {
      return null;
    }
    JsonNode response = References.resolve(document, responses.get(code));
    for (var media : response.path("content").properties()) {
      if (media.getValue().has("schema")) {
        return media.getValue().get("schema");
      }
    }
    return response.has("schema") ? response.get("schema") : null;
  }
}
