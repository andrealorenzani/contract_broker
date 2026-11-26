// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.NullNode;
import java.util.List;

/**
 * One outgoing call. Schemas are inline OpenAPI schema objects; an empty object means "present, type
 * unknown", null means "none" (no body sent, nothing read).
 *
 * @param provider the provider name, or null when the call is not named
 * @param providerSource "annotation", "pom" or "external", or null without a name
 * @param path the path template, such as {@code /orders/{id}}
 * @param pathParams the parameters of the template, in the order they appear in the path
 */
public record Call(
    String id,
    String library,
    String provider,
    String providerSource,
    String method,
    String path,
    List<Param> pathParams,
    List<Param> queryParams,
    List<Param> headers,
    JsonNode requestBody,
    JsonNode response,
    Location location) {
  public Call {
    pathParams = pathParams == null ? List.of() : List.copyOf(pathParams);
    queryParams = queryParams == null ? List.of() : List.copyOf(queryParams);
    headers = headers == null ? List.of() : List.copyOf(headers);
    requestBody = none(requestBody);
    response = none(response);
  }

  private static JsonNode none(JsonNode node) {
    return node == null || node instanceof NullNode ? null : node;
  }

  /** The method and path, as shown in findings. */
  public String signature() {
    return method + " " + path;
  }

  /** The same call towards a provider named in another way. */
  public Call withProvider(String name, String source) {
    return new Call(
        id, library, name, source, method, path, pathParams, queryParams, headers, requestBody,
        response, location);
  }
}
