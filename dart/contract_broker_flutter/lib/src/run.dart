// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:path/path.dart' as p;

import 'broker.dart';
import 'config.dart';
import 'failure.dart';
import 'model.dart';
import 'project.dart';
import 'scan/scanner.dart';

/// What one command works on.
class Run {
  /// A run on [project] with its settings.
  Run(
    this.project,
    this.config, {
    required this.environment,
    required this.log,
    this.backOff = const Duration(seconds: 1),
  });

  /// The app.
  final FlutterProject project;

  /// Its settings.
  final Config config;

  /// The environment variables of the process.
  final Map<String, String> environment;

  /// Writes one line for the person who ran the command.
  final void Function(String) log;

  /// The wait before the first retry of a request.
  final Duration backOff;

  /// The name of the app in the broker.
  String get service => config.service ?? project.name;

  /// Reads the calls of the app's code.
  Future<ClientDefinition> scan() =>
      scanProject(project.root, service: service, version: project.version);

  /// A client of the broker; the token comes from the environment only.
  BrokerClient connect() {
    final address = parseBrokerAddress(config.broker);
    if (address.scheme == 'http') {
      log('The team token travels without encryption, on this machine only.');
    }
    return BrokerClient(
      address,
      token: environment[tokenVariable],
      trust: _trust(),
      backOff: backOff,
    );
  }

  SecurityContext? _trust() {
    final given = environment[certificateVariable];
    final file = given == null || given.isEmpty ? config.caCertificate : given;
    if (file == null) return null;
    try {
      return SecurityContext(withTrustedRoots: true)
        ..setTrustedCertificates(p.join(project.root, file));
    } on IOException {
      // TlsException and FileSystemException.
      throw ToolFailure(
        'the certificate file $file cannot be read as PEM certificates',
      );
    }
  }
}
