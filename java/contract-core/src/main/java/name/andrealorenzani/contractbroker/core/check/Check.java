// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import com.fasterxml.jackson.annotation.JsonValue;
import java.util.Locale;

/** The checks of a verification run. Each has its own mode. */
public enum Check {
  BROKEN_CONTRACT,
  UNANNOTATED_CALL,
  UNRESOLVED_CALL,
  UNDECLARED_PROVIDER,
  UNREACHABLE_BROKER,
  /** A provider with no definition in the broker and no file in the build: a warning only. */
  PROVIDER_NOT_DEFINED;

  /** The name used by the broker. */
  @JsonValue
  public String wire() {
    return name().toLowerCase(Locale.ROOT);
  }
}
