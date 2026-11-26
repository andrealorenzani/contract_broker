// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.annotation.JsonValue;
import java.util.Locale;

/** Status of a finding and outcome of a run. */
public enum Status {
  PASS,
  WARN,
  FAIL;

  /** The name used by the broker. */
  @JsonValue
  public String wire() {
    return name().toLowerCase(Locale.ROOT);
  }
}
