// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

/** The broker answered with an error, or a request could not be made. */
public class BrokerException extends Exception {
  private final int status;

  public BrokerException(int status, String message) {
    super(message);
    this.status = status;
  }

  /** The HTTP status, or 0 when nothing was sent. */
  public int status() {
    return status;
  }
}
