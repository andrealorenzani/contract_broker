// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:path/path.dart' as p;

import 'failure.dart';
import 'yaml_file.dart';

/// What a problem found by a check does to the command.
enum Mode {
  /// The command fails. The default.
  fail,

  /// The problem is reported and the command goes on.
  warn,

  /// The problem is not reported.
  ignore,
}

/// The environment variable that holds the team token. It is the only place a token is read from.
const tokenVariable = 'CONTRACT_BROKER_TOKEN';

/// The environment variable that names the certificate authority of the broker on this machine,
/// so that no path of one machine is written in a shared file.
const certificateVariable = 'CONTRACT_BROKER_CA_CERTIFICATE';

/// The settings file at the root of the project.
const configFile = 'contract_broker.yaml';

const _keys = [
  'broker',
  'service',
  'environment',
  'mode',
  'branch',
  'caCertificate',
];

/// The settings of a run: `contract_broker.yaml`, replaced by the options of the command.
class Config {
  /// The settings with their defaults applied.
  const Config({
    this.broker,
    this.service,
    this.environment,
    this.mode = Mode.fail,
    this.branch = 'main',
    this.caCertificate,
  });

  /// The broker URL.
  final String? broker;

  /// The name of the app in the broker, when it is not the package name.
  final String? service;

  /// The environment the app is checked against.
  final String? environment;

  /// The mode of every check.
  final Mode mode;

  /// The branch publication happens from.
  final String branch;

  /// A file with extra certificate authorities, relative to the project.
  final String? caCertificate;

  /// Reads the settings of the project in [root]. [overrides] come from the command line.
  static Config read(String root, [Map<String, String?> overrides = const {}]) {
    final file = File(p.join(root, configFile));
    final values = file.existsSync()
        ? readYamlMap(file)
        : const <Object?, Object?>{};
    final text = <String, String>{};
    for (final entry in values.entries) {
      final key = '${entry.key}';
      if (key.toLowerCase().contains('token')) {
        throw ToolFailure(
          '$configFile must not hold a token: remove the key "$key" and set the environment '
          'variable $tokenVariable',
        );
      }
      if (!_keys.contains(key)) {
        throw ToolFailure(
          '$configFile has the unknown key "$key"; the keys are ${_keys.join(', ')}',
        );
      }
      final value = entry.value;
      if (value == null) continue;
      if (value is Map || value is List) {
        throw ToolFailure('the key "$key" of $configFile must be a text');
      }
      text[key] = '$value'.trim();
    }
    for (final entry in overrides.entries) {
      if (entry.value != null) text[entry.key] = entry.value!.trim();
    }
    String? given(String key) {
      final value = text[key];
      return value == null || value.isEmpty ? null : value;
    }

    final mode = given('mode');
    return Config(
      broker: given('broker'),
      service: given('service'),
      environment: given('environment'),
      mode: mode == null
          ? Mode.fail
          : Mode.values.asNameMap()[mode.toLowerCase()] ??
                (throw ToolFailure(
                  'unknown mode "$mode": use fail, warn or ignore',
                )),
      branch: given('branch') ?? 'main',
      caCertificate: given('caCertificate'),
    );
  }
}
