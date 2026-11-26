// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

import java.util.List;

/** The outgoing calls of one version of a service: the wire format with schemaVersion 1. */
public record ClientDefinition(
    int schemaVersion,
    String service,
    String version,
    List<Call> calls,
    List<Unresolved> unresolved) {
  /** The format written by this version of the plugin. */
  public static final int SCHEMA_VERSION = 1;

  public ClientDefinition {
    calls = calls == null ? List.of() : List.copyOf(calls);
    unresolved = unresolved == null ? List.of() : List.copyOf(unresolved);
  }

  /** A definition in the current format. */
  public static ClientDefinition of(
      String service, String version, List<Call> calls, List<Unresolved> unresolved) {
    return new ClientDefinition(SCHEMA_VERSION, service, version, calls, unresolved);
  }
}
