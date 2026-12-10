// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:path/path.dart' as p;

const _reference = 'ref: refs/heads/';
const _pointer = 'gitdir: ';

/// The branch named by `.git/HEAD` of [directory] or of a folder above it; null when it cannot be
/// told, for example with a detached HEAD.
String? detectBranch(String directory) {
  var folder = p.normalize(p.absolute(directory));
  while (true) {
    final git = p.join(folder, '.git');
    final type = FileSystemEntity.typeSync(git);
    if (type == FileSystemEntityType.directory) return _head(git);
    // In a worktree or submodule, .git is a file that points to the real directory.
    if (type == FileSystemEntityType.file) {
      final line = _firstLine(git);
      if (line == null || !line.startsWith(_pointer)) return null;
      return _head(p.join(folder, line.substring(_pointer.length)));
    }
    final parent = p.dirname(folder);
    if (parent == folder) return null;
    folder = parent;
  }
}

String? _head(String git) {
  final line = _firstLine(p.join(git, 'HEAD'));
  return line != null && line.startsWith(_reference)
      ? line.substring(_reference.length)
      : null;
}

String? _firstLine(String path) {
  try {
    final file = File(path);
    if (!file.existsSync() || file.lengthSync() > 4096) return null;
    return file.readAsStringSync().split('\n').first.trim();
  } on FileSystemException {
    return null;
  }
}
