// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import com.fasterxml.jackson.databind.JsonNode;

/**
 * A definition chosen by the broker.
 *
 * @param source "deployed" or "latest"
 */
public record Resolved(String service, String version, String source, JsonNode definition) {
  /** The version with the reason it was chosen. */
  public String describeVersion() {
    return version + " (" + source + ")";
  }
}
