// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Param;
import java.net.URI;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * The breaking-change rules: what in a consumer's call no longer works with a provider's OpenAPI
 * document.
 */
public final class ContractValidator {
  /** Headers every HTTP client may send without the provider declaring them. */
  private static final Set<String> STANDARD_HEADERS =
      Set.of(
          "accept", "accept-charset", "accept-encoding", "accept-language", "authorization",
          "cache-control", "connection", "content-length", "content-type", "cookie", "host",
          "if-match", "if-modified-since", "if-none-match", "origin", "pragma", "referer",
          "user-agent");

  /** Headers that HTTP clients set by themselves, so requiring them breaks nobody. */
  private static final Set<String> AUTOMATIC_HEADERS =
      Set.of("accept", "accept-encoding", "content-length", "content-type", "host", "user-agent");

  private ContractValidator() {}

  private record Match(String path, JsonNode item) {}

  /** The problems of the call against the document; empty when the contract holds. */
  public static List<String> validate(Call call, JsonNode document) {
    Match match = findPath(call.path(), document);
    if (match == null) {
      return List.of("the provider has no path " + call.path() + " (removed or renamed)");
    }
    String method = call.method().toLowerCase(Locale.ROOT);
    JsonNode operation = match.item().path(method);
    if (!operation.isObject()) {
      return List.of(
          "the provider has no method " + call.method() + " on " + match.path()
              + " (removed or renamed)");
    }
    List<String> problems = new ArrayList<>();
    SchemaCompatibility schemas = new SchemaCompatibility(document, problems);
    Map<String, JsonNode> declared = parameters(document, match.item(), operation);
    checkPathParameters(call, match.path(), declared, schemas);
    checkQuery(call, operation, declared, schemas, problems);
    checkHeaders(call, document, operation, declared, schemas, problems);
    checkRequestBody(call, document, operation, schemas, problems);
    checkResponse(call, document, operation, schemas, problems);
    return problems;
  }

  /** The best matching path, trying the base paths of the servers as prefixes too. */
  private static Match findPath(String path, JsonNode document) {
    List<String> sent = PathTemplate.segments(path);
    Set<String> bases = new LinkedHashSet<>();
    bases.add("");
    for (JsonNode server : document.path("servers")) {
      bases.add(basePath(server.path("url").asText("")));
    }
    Match best = null;
    int bestScore = -1;
    for (var entry : document.path("paths").properties()) {
      for (String base : bases) {
        int score = PathTemplate.score(sent, PathTemplate.segments(base + entry.getKey()));
        if (score > bestScore) {
          bestScore = score;
          best =
              new Match(
                  base + entry.getKey(), References.resolve(document, entry.getValue()));
        }
      }
    }
    return best;
  }

  private static String basePath(String url) {
    try {
      String path = URI.create(url).getPath();
      return path == null ? "" : path.replaceAll("/+$", "");
    } catch (IllegalArgumentException e) {
      // A server URL with variables has no base path that can be known.
      return "";
    }
  }

  private static String key(String in, String name) {
    return in + ":" + ("header".equals(in) ? name.toLowerCase(Locale.ROOT) : name);
  }

  /** Parameters of the path item, replaced by those of the operation. */
  private static Map<String, JsonNode> parameters(
      JsonNode document, JsonNode item, JsonNode operation) {
    Map<String, JsonNode> parameters = new LinkedHashMap<>();
    for (JsonNode list : List.of(item.path("parameters"), operation.path("parameters"))) {
      for (JsonNode entry : list) {
        JsonNode parameter = References.resolve(document, entry);
        parameters.put(
            key(parameter.path("in").asText(), parameter.path("name").asText()), parameter);
      }
    }
    return parameters;
  }

  private static JsonNode schemaOf(JsonNode parameter) {
    JsonNode schema = parameter.get("schema");
    if (schema != null) {
      return schema;
    }
    for (JsonNode media : parameter.path("content")) {
      return media.path("schema");
    }
    return parameter.path("schema");
  }

  private static void checkPathParameters(
      Call call, String providerPath, Map<String, JsonNode> declared, SchemaCompatibility schemas) {
    List<String> sent = PathTemplate.segments(call.path());
    List<String> accepted = PathTemplate.segments(providerPath);
    int hole = 0;
    for (int i = 0; i < sent.size(); i++) {
      long holes = sent.get(i).chars().filter(c -> c == '{').count();
      if (PathTemplate.isVariable(sent.get(i)) && PathTemplate.isVariable(accepted.get(i))
          && hole < call.pathParams().size()) {
        String name = accepted.get(i).substring(1, accepted.get(i).length() - 1);
        JsonNode parameter = declared.get(key("path", name));
        if (parameter != null) {
          Param param = call.pathParams().get(hole);
          schemas.request("path parameter " + name, param.schema(), schemaOf(parameter));
        }
      }
      hole += (int) holes;
    }
  }

  private static void checkQuery(
      Call call,
      JsonNode operation,
      Map<String, JsonNode> declared,
      SchemaCompatibility schemas,
      List<String> problems) {
    boolean open = operation.path("x-open-query").asBoolean();
    Set<String> sent = new LinkedHashSet<>();
    for (Param param : call.queryParams()) {
      sent.add(param.name());
      JsonNode parameter = declared.get(key("query", param.name()));
      if (parameter != null) {
        schemas.request("query parameter " + param.name(), param.schema(), schemaOf(parameter));
      } else if (!open) {
        problems.add(
            "the provider has no query parameter " + param.name() + " (removed or renamed)");
      }
    }
    for (JsonNode parameter : declared.values()) {
      String name = parameter.path("name").asText();
      if ("query".equals(parameter.path("in").asText())
          && parameter.path("required").asBoolean()
          && !sent.contains(name)) {
        problems.add("the provider requires the query parameter " + name + ", which is not sent");
      }
    }
  }

  private static void checkHeaders(
      Call call,
      JsonNode document,
      JsonNode operation,
      Map<String, JsonNode> declared,
      SchemaCompatibility schemas,
      List<String> problems) {
    boolean open = operation.path("x-open-headers").asBoolean();
    Set<String> security = new LinkedHashSet<>();
    for (JsonNode scheme : document.path("components").path("securitySchemes")) {
      if ("header".equals(scheme.path("in").asText())) {
        security.add(scheme.path("name").asText().toLowerCase(Locale.ROOT));
      }
    }
    Set<String> sent = new LinkedHashSet<>();
    for (Param header : call.headers()) {
      String name = header.name().toLowerCase(Locale.ROOT);
      sent.add(name);
      JsonNode parameter = declared.get(key("header", name));
      if (parameter != null) {
        schemas.request("header " + header.name(), header.schema(), schemaOf(parameter));
      } else if (!open && !STANDARD_HEADERS.contains(name) && !security.contains(name)) {
        problems.add("the provider has no header " + header.name() + " (removed or renamed)");
      }
    }
    for (JsonNode parameter : declared.values()) {
      String name = parameter.path("name").asText();
      String lower = name.toLowerCase(Locale.ROOT);
      if ("header".equals(parameter.path("in").asText())
          && parameter.path("required").asBoolean()
          && !sent.contains(lower)
          && !AUTOMATIC_HEADERS.contains(lower)) {
        problems.add("the provider requires the header " + name + ", which is not sent");
      }
    }
  }

  /** The schema of the JSON content, else of the first content; empty when none is declared. */
  private static JsonNode contentSchema(JsonNode content) {
    JsonNode chosen = null;
    for (var media : content.properties()) {
      if (media.getKey().contains("json")) {
        return media.getValue().path("schema");
      }
      chosen = chosen == null ? media.getValue() : chosen;
    }
    return chosen == null ? null : chosen.path("schema");
  }

  private static void checkRequestBody(
      Call call,
      JsonNode document,
      JsonNode operation,
      SchemaCompatibility schemas,
      List<String> problems) {
    JsonNode body = References.resolve(document, operation.path("requestBody"));
    if (call.requestBody() == null) {
      if (body.path("required").asBoolean()) {
        problems.add("the provider requires a request body, which is not sent");
      }
      return;
    }
    JsonNode schema = contentSchema(body.path("content"));
    if (schema != null) {
      schemas.request("request body", call.requestBody(), schema);
    }
  }

  /** The first success response, else the default one. */
  private static JsonNode successResponse(JsonNode responses) {
    List<String> codes = new ArrayList<>();
    responses.fieldNames().forEachRemaining(codes::add);
    return codes.stream()
        .filter(code -> code.startsWith("2"))
        .sorted()
        .findFirst()
        .map(responses::get)
        .orElse(responses.path("default"));
  }

  private static void checkResponse(
      Call call,
      JsonNode document,
      JsonNode operation,
      SchemaCompatibility schemas,
      List<String> problems) {
    JsonNode read = call.response();
    // A schema without any information reads nothing that could be removed.
    if (read == null || read.isEmpty()) {
      return;
    }
    JsonNode response = References.resolve(document, successResponse(operation.path("responses")));
    JsonNode schema = contentSchema(response.path("content"));
    if (schema == null) {
      problems.add("a response body is read but the provider declares none");
    } else {
      schemas.response("response", read, schema);
    }
  }
}
