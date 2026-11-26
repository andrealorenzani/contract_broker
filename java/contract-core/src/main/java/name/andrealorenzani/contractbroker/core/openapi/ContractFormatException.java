// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.openapi;

/** A file that is not a readable API definition. */
public class ContractFormatException extends Exception {
  public ContractFormatException(String message) {
    super(message);
  }

  public ContractFormatException(String message, Throwable cause) {
    super(message, cause);
  }
}
