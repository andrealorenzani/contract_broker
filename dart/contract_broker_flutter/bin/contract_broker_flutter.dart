// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:contract_broker_flutter/contract_broker_flutter.dart';

Future<void> main(List<String> arguments) async {
  exitCode = await runCommand(
    arguments,
    environment: Platform.environment,
    directory: Directory.current.path,
    out: stdout.writeln,
    err: stderr.writeln,
  );
}
