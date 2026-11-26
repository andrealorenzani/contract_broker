// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

/** One line of a verification run. */
public record Finding(
    Check check,
    Status status,
    String consumer,
    String provider,
    String call,
    String counterpartVersion,
    String message) {
  @Override
  public String toString() {
    StringBuilder text = new StringBuilder(check.wire());
    if (consumer != null) {
      text.append(" consumer=").append(consumer);
    }
    if (provider != null) {
      text.append(" provider=").append(provider);
    }
    if (call != null) {
      text.append(" call=").append(call);
    }
    if (counterpartVersion != null) {
      text.append(" version=").append(counterpartVersion);
    }
    return text.append(": ").append(message).toString();
  }
}
