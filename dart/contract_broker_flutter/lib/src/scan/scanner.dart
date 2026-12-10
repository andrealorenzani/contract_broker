// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The static reading of an app: the Dart files of `lib/`, resolved, never run.
library;

import 'dart:io';

import 'package:analyzer/dart/analysis/analysis_context_collection.dart';
import 'package:analyzer/dart/analysis/results.dart';
import 'package:path/path.dart' as p;

import '../failure.dart';
import '../model.dart';
import 'calls.dart';
import 'index.dart';
import 'schemas.dart';

/// Reads the calls of the app in [directory]. Only files under the project are read.
Future<ClientDefinition> scanProject(
  String directory, {
  required String service,
  required String version,
}) async {
  final root = p.normalize(p.absolute(directory));
  final lib = Directory(p.join(root, 'lib'));
  if (!lib.existsSync()) {
    throw ToolFailure('there is no lib/ folder in $root');
  }
  if (!_hasPackageConfig(root)) {
    throw ToolFailure(
      'the packages of the project are not resolved: run "flutter pub get" first',
    );
  }
  final files = _dartFiles(root, lib);
  if (files.isEmpty) return ClientDefinition(service, version, [], []);

  final collection = AnalysisContextCollection(includedPaths: [lib.path]);
  try {
    final units = <String, ResolvedUnitResult>{};
    final index = SourceIndex();
    for (final file in files) {
      final result = await collection
          .contextFor(file)
          .currentSession
          .getResolvedUnit(file);
      if (result is ResolvedUnitResult) {
        units[file] = result;
        index.add(result.unit);
      }
    }
    final calls = <Call>[];
    final unresolved = <Unresolved>[];
    final schemas = Schemas(index);
    for (final entry in units.entries) {
      final relative = p.posix.joinAll(
        p.split(p.relative(entry.key, from: root)),
      );
      final unit = entry.value.unit;
      unit.accept(CallFinder(relative, unit, schemas, calls, unresolved));
    }
    return ClientDefinition(service, version, calls, unresolved);
  } finally {
    await collection.dispose();
  }
}

/// A package of a pub workspace has its configuration in a folder above.
bool _hasPackageConfig(String root) {
  var folder = root;
  while (true) {
    if (File(p.join(folder, '.dart_tool', 'package_config.json'))
        .existsSync()) {
      return true;
    }
    final parent = p.dirname(folder);
    if (parent == folder) return false;
    folder = parent;
  }
}

/// The Dart files of `lib/`, in a stable order. A link that leaves the project is not followed.
List<String> _dartFiles(String root, Directory lib) {
  final real = Directory(root).resolveSymbolicLinksSync();
  bool inside(FileSystemEntity entity) {
    try {
      return p.isWithin(real, entity.resolveSymbolicLinksSync());
    } on FileSystemException {
      return false;
    }
  }

  if (!inside(lib)) {
    throw ToolFailure('lib/ is a link that leaves the project');
  }
  final files = [
    for (final entity in lib.listSync(recursive: true, followLinks: false))
      if (entity.path.endsWith('.dart') &&
          (entity is File || entity is Link) &&
          FileSystemEntity.isFileSync(entity.path) &&
          inside(entity))
        p.normalize(entity.path),
  ];
  return files..sort();
}
