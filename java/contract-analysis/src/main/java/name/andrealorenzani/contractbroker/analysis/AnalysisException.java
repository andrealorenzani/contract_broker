// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

/** The build output or the classpath cannot be read. */
public class AnalysisException extends Exception {
  public AnalysisException(String message, Throwable cause) {
    super(message, cause);
  }
}
