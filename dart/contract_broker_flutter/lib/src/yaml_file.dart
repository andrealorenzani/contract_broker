// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:yaml/yaml.dart';

import 'failure.dart';

/// The most bytes read from a settings file.
const _maxBytes = 1024 * 1024;

/// The mapping a YAML file holds; an empty file is an empty mapping.
Map<Object?, Object?> readYamlMap(File file) {
  final name = p.basename(file.path);
  if (file.lengthSync() > _maxBytes) {
    throw ToolFailure('$name is larger than 1 MiB');
  }
  final Object? document;
  try {
    document = loadYaml(file.readAsStringSync()) as Object?;
  } on YamlException catch (e) {
    // The message of the parser quotes the line, which may hold a secret put there by mistake.
    throw ToolFailure(
      '$name is not valid YAML (line ${(e.span?.start.line ?? 0) + 1})',
    );
  } on FileSystemException {
    throw ToolFailure('$name cannot be read as UTF-8 text');
  }
  if (document == null) return const {};
  if (document is! Map) throw ToolFailure('$name must hold keys and values');
  return document;
}
