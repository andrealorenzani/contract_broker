// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import java.util.Locale;

/** What a problem found by a check does to the build. */
public enum CheckMode {
  /** The build fails. This is the default of every check. */
  FAIL,
  /** The problem is reported and the build goes on. */
  WARN,
  /** The check is not reported at all. */
  IGNORE;

  /** Reads "fail", "warn" or "ignore"; blank means the default. */
  public static CheckMode parse(String text) {
    if (text == null || text.isBlank()) {
      return FAIL;
    }
    try {
      return valueOf(text.trim().toUpperCase(Locale.ROOT));
    } catch (IllegalArgumentException e) {
      throw new IllegalArgumentException(
          "unknown check mode '" + text + "': use fail, warn or ignore", e);
    }
  }
}
