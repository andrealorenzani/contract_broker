// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:path/path.dart' as p;

import 'failure.dart';
import 'yaml_file.dart';

/// The Flutter app of a folder: what `pubspec.yaml` says about it.
class FlutterProject {
  FlutterProject._(this.root, this.name, this.version);

  /// The folder of the project, absolute.
  final String root;

  /// The package name.
  final String name;

  /// The version without the build number after the `+`.
  final String version;

  /// Reads the project of [directory]; only a Flutter app for Android or iOS is accepted.
  static FlutterProject read(String directory) {
    final root = p.normalize(p.absolute(directory));
    final file = File(p.join(root, 'pubspec.yaml'));
    if (!file.existsSync()) {
      throw ToolFailure(
        'not a Flutter project: there is no pubspec.yaml in $root',
      );
    }
    final pubspec = readYamlMap(file);
    final dependencies = pubspec['dependencies'];
    final flutter = dependencies is Map ? dependencies['flutter'] : null;
    if (flutter is! Map || flutter['sdk'] != 'flutter') {
      throw ToolFailure(
        'not a Flutter project: pubspec.yaml has no dependency "flutter: {sdk: flutter}". '
        'contract_broker_flutter checks Flutter apps only.',
      );
    }
    final hasTarget = [
      'android',
      'ios',
    ].any((folder) => Directory(p.join(root, folder)).existsSync());
    if (!hasTarget) {
      throw ToolFailure(
        'this Flutter project has no android/ or ios/ folder: only Android and iOS apps are '
        'checked, web and desktop targets are not tested in this version',
      );
    }
    final name = pubspec['name'];
    // The broker's rule for a service name.
    if (name is! String ||
        !RegExp(r'^[A-Za-z0-9][A-Za-z0-9._-]*$').hasMatch(name)) {
      throw ToolFailure(
        'the name in pubspec.yaml cannot be a service name of the broker: it must start with a '
        'letter or digit and hold letters, digits, ".", "_" or "-"; set "service" in '
        'contract_broker.yaml',
      );
    }
    final version = pubspec['version'];
    final plain = version is String ? version.split('+').first.trim() : '';
    if (plain.isEmpty) {
      throw ToolFailure('pubspec.yaml has no version');
    }
    return FlutterProject._(root, name, plain);
  }
}
