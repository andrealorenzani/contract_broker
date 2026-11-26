// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

/** A call whose target or parameters cannot be read from the code and its configuration. */
public record Unresolved(String library, String provider, String reason, Location location) {}
