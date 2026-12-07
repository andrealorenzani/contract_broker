// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

/** The work could not be done, for a reason that is not one of the contracts. */
public final class ContractError extends Exception {
  /**
   * @param message what happened
   * @param cause why
   */
  public ContractError(String message, Throwable cause) {
    super(message, cause);
  }
}
