// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.JsonNodeFactory;

/** Local references of an OpenAPI document. References to other documents are never followed. */
final class References {
  private static final int MAX_CHAIN = 32;

  private References() {}

  /** The node itself, or what its local {@code $ref} points to; unknown targets are empty. */
  static JsonNode resolve(JsonNode document, JsonNode node) {
    JsonNode current = node;
    for (int i = 0; i < MAX_CHAIN; i++) {
      JsonNode reference = current.path("$ref");
      if (!reference.isTextual()) {
        return current;
      }
      String target = reference.asText();
      if (!target.startsWith("#/")) {
        break;
      }
      try {
        current = document.at(target.substring(1));
      } catch (IllegalArgumentException e) {
        break;
      }
    }
    return JsonNodeFactory.instance.objectNode();
  }
}
