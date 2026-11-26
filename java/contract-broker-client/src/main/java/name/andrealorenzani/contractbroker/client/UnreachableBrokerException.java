// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

/** The broker could not be reached, or a gateway said it is not available. */
public class UnreachableBrokerException extends Exception {
  public UnreachableBrokerException(String message) {
    super(message);
  }

  public UnreachableBrokerException(String message, Throwable cause) {
    super(message, cause);
  }
}
