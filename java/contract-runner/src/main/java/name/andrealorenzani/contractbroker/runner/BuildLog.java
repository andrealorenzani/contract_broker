// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

/** Where the messages of a build go: the log of the build tool. */
public interface BuildLog {
  /** A detail, shown only when asked for. */
  void debug(String message);

  /** What was done. */
  void info(String message);

  /** What deserves attention but does not stop the build. */
  void warn(String message);

  /** What is wrong. */
  void error(String message);
}
