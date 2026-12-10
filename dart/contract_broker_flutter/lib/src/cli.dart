// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';

import 'package:args/args.dart';
import 'package:path/path.dart' as p;

import 'config.dart';
import 'failure.dart';
import 'project.dart';
import 'publish.dart';
import 'run.dart';
import 'verify.dart';

const _usage = '''
Contract testing of a Flutter app against a contract_broker.

Usage: dart run contract_broker_flutter <command> [options]

Commands:
  publish   send the calls of the app to the broker (from the publication branch only)
  verify    check the calls of the app against the services they call
  scan      print the calls read from the code; contacts nobody

Settings are read from contract_broker.yaml; the team token only from CONTRACT_BROKER_TOKEN.
CONTRACT_BROKER_CA_CERTIFICATE names the certificate authority of the broker, when needed.
''';

/// Runs one command and returns its exit code: 0 success, 1 failure, 64 wrong usage.
Future<int> runCommand(
  List<String> arguments, {
  required Map<String, String> environment,
  required String directory,
  required void Function(String) out,
  required void Function(String) err,
  Duration backOff = const Duration(seconds: 1),
}) async {
  final parser = ArgParser()
    ..addOption('project', help: 'the folder of the app (default: this one)')
    ..addOption('broker', help: 'the broker URL')
    ..addOption('environment', help: 'the environment to check against')
    ..addOption('mode', help: 'fail, warn or ignore')
    ..addOption(
      'current-branch',
      help: 'the branch of this build, when .git cannot tell it',
    )
    ..addFlag('help', abbr: 'h', negatable: false);
  final ArgResults options;
  try {
    options = parser.parse(arguments);
  } on FormatException catch (e) {
    err('${e.message}\n\n$_usage\n${parser.usage}');
    return 64;
  }
  if (options.flag('help')) {
    out('$_usage\n${parser.usage}');
    return 0;
  }
  final command = options.rest.length == 1 ? options.rest.single : null;
  if (!const ['publish', 'verify', 'scan'].contains(command)) {
    err('$_usage\n${parser.usage}');
    return 64;
  }
  try {
    final project = FlutterProject.read(
      p.join(directory, options.option('project') ?? '.'),
    );
    final run = Run(
      project,
      Config.read(project.root, {
        'broker': options.option('broker'),
        'environment': options.option('environment'),
        'mode': options.option('mode'),
      }),
      environment: environment,
      log: out,
      backOff: backOff,
    );
    switch (command) {
      case 'publish':
        await publish(run, currentBranch: options.option('current-branch'));
      case 'verify':
        await verify(run);
      default:
        final definition = await run.scan();
        out(const JsonEncoder.withIndent('  ').convert(definition.toJson()));
    }
    return 0;
  } on ToolFailure catch (e) {
    err('Error: ${e.message}');
    return 1;
  }
}
