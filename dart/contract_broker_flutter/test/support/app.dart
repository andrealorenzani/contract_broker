// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// A temporary Flutter project whose packages resolve without the Flutter SDK and without the
/// network: the package configuration of this package, plus the annotation package beside it.
library;

import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:path/path.dart' as p;
import 'package:test/test.dart';

/// The folder of this package.
Future<String> packageRoot() async {
  final library = await Isolate.resolvePackageUri(
    Uri.parse('package:contract_broker_flutter/contract_broker_flutter.dart'),
  );
  return p.dirname(p.dirname(library!.toFilePath()));
}

/// Writes a project with the given files (path to content) and removes it after the test, or
/// after the group when called from `setUpAll`.
Future<String> flutterApp(
  Map<String, String> files, {
  String pubspec =
      'name: shop_app\n'
      'version: 1.4.0+27\n'
      'dependencies:\n'
      '  flutter:\n'
      '    sdk: flutter\n',
  List<String> folders = const ['android', 'ios'],
  bool resolved = true,
}) async {
  final root = Directory.systemTemp.createTempSync('contract_broker_app');
  addTearDown(() => root.deleteSync(recursive: true));
  for (final folder in folders) {
    Directory(p.join(root.path, folder)).createSync();
  }
  void write(String path, String content) {
    File(p.join(root.path, path))
      ..createSync(recursive: true)
      ..writeAsStringSync(content);
  }

  write('pubspec.yaml', pubspec);
  files.forEach(write);
  if (resolved) write('.dart_tool/package_config.json', await _packages());
  return root.path;
}

Future<String> _packages() async {
  final own = await packageRoot();
  final file = File(p.join(own, '.dart_tool', 'package_config.json'));
  final config = jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
  final packages = [
    for (final entry in config['packages'] as List<dynamic>)
      {
        ...entry as Map<String, dynamic>,
        'rootUri': file.uri.resolve(entry['rootUri'] as String).toString(),
      },
    {
      'name': 'contract_broker_annotations',
      'rootUri': Directory(
        p.join(p.dirname(own), 'contract_broker_annotations'),
      ).uri.toString(),
      'packageUri': 'lib/',
      'languageVersion': '3.14',
    },
    {
      'name': 'shop_app',
      'rootUri': '../',
      'packageUri': 'lib/',
      'languageVersion': '3.14',
    },
  ];
  return jsonEncode({'configVersion': 2, 'packages': packages});
}

/// The files of a fixture app.
Future<Map<String, String>> fixture(String name) async {
  final folder = p.join(await packageRoot(), 'test', 'fixtures', name);
  return {
    for (final entity in Directory(folder).listSync(recursive: true))
      if (entity is File)
        p.relative(entity.path, from: folder): entity.readAsStringSync(),
  };
}

/// A symbolic link inside a project.
Future<void> linkInto(String root, String path, String target) =>
    Link(p.join(root, path)).create(target);
