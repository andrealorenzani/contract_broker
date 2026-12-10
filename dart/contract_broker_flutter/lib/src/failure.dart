// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// A problem that stops the command, with a message for the person who ran it.
class ToolFailure implements Exception {
  /// Creates the failure; the message never holds the team token.
  ToolFailure(this.message);

  /// What went wrong and, where possible, what to do.
  final String message;

  @override
  String toString() => message;
}
