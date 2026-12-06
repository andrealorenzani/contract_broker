// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.List;

/**
 * An endpoint the project exposes with the Camel REST DSL.
 *
 * @param path the full path, with its {@code {name}} variables
 * @param verb the upper-case HTTP method
 * @param body the type of the request body, or null
 * @param result the type of the response body, or null
 */
public record RestOperation(
    String path,
    String verb,
    List<Parameter> params,
    TypeRef body,
    TypeRef result,
    List<String> consumes,
    List<String> produces) {

  /**
   * A parameter of an operation.
   *
   * @param kind query, header, path, body, formData or cookie
   * @param dataType the Camel data type name ({@code string}, {@code integer} ...)
   */
  public record Parameter(String kind, String name, String dataType, boolean required) {}

  /** How much the definition says: the later states of the same chain have more. */
  int detail() {
    return params.size()
        + (body == null ? 0 : 1)
        + (result == null ? 0 : 1)
        + consumes.size()
        + produces.size();
  }
}
