// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// Contract testing for Flutter apps against a contract_broker.
///
/// The command line is `dart run contract_broker_flutter publish|verify|scan`. Everything runs on
/// the developer's machine or in CI: nothing here becomes part of the app.
library;

export 'src/check/validator.dart' show validateCall;
export 'src/cli.dart' show runCommand;
export 'src/failure.dart' show ToolFailure;
export 'src/model.dart';
export 'src/scan/scanner.dart' show scanProject;
