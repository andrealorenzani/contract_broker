// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

/** The build must fail: the configuration or the contracts are wrong. */
public final class ContractFailure extends Exception {
  /**
   * @param message what to tell the person who builds
   */
  public ContractFailure(String message) {
    super(message);
  }
}
