// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;

/** Collects the findings of a run and applies the mode of each check. */
public final class Report {
  private final Map<Check, CheckMode> modes;
  private final List<Finding> findings = new ArrayList<>();

  /** A report where the checks missing from the map are strict. */
  public Report(Map<Check, CheckMode> modes) {
    this.modes = new EnumMap<>(Check.class);
    this.modes.putAll(modes);
  }

  /** The mode of a check. */
  public CheckMode mode(Check check) {
    return modes.getOrDefault(check, CheckMode.FAIL);
  }

  /** Records a problem; nothing is kept for an ignored check. */
  public void problem(
      Check check,
      String consumer,
      String provider,
      String call,
      String counterpartVersion,
      String message) {
    switch (mode(check)) {
      case FAIL -> add(check, Status.FAIL, consumer, provider, call, counterpartVersion, message);
      case WARN -> add(check, Status.WARN, consumer, provider, call, counterpartVersion, message);
      case IGNORE -> {
        // Not checked, so not reported.
      }
    }
  }

  /** Records a check that passed; nothing is kept for an ignored check. */
  public void pass(
      Check check,
      String consumer,
      String provider,
      String call,
      String counterpartVersion,
      String message) {
    if (mode(check) != CheckMode.IGNORE) {
      add(check, Status.PASS, consumer, provider, call, counterpartVersion, message);
    }
  }

  private void add(
      Check check,
      Status status,
      String consumer,
      String provider,
      String call,
      String counterpartVersion,
      String message) {
    findings.add(
        new Finding(check, status, consumer, provider, call, counterpartVersion, message));
  }

  /** The findings, in the order they were recorded. */
  public List<Finding> findings() {
    return Collections.unmodifiableList(findings);
  }

  /** The worst status of the findings; a run without findings passes. */
  public Status outcome() {
    return findings.stream().map(Finding::status).max(Status::compareTo).orElse(Status.PASS);
  }
}
