// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

/** Where a call is written. The line is 0 when the class has no line numbers. */
public record Location(String className, String method, int line) {
  @Override
  public String toString() {
    return className + "." + method + (line > 0 ? ":" + line : "");
  }
}
