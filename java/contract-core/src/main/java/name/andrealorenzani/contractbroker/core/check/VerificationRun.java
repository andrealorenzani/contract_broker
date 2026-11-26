// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import java.util.List;

/** A verification run as it is sent to the broker. */
public record VerificationRun(String environment, Status outcome, List<Finding> findings) {
  public VerificationRun {
    findings = List.copyOf(findings);
  }
}
