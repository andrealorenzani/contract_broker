// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

import com.fasterxml.jackson.databind.JsonNode;

/** A path parameter, query parameter or header sent by a call. */
public record Param(String name, JsonNode schema) {}
