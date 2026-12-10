// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'broker.dart';
import 'branch.dart';
import 'config.dart';
import 'failure.dart';
import 'run.dart';

/// Publishes the calls of the app, when the project is on the publication branch.
Future<void> publish(Run run, {String? currentBranch}) async {
  final config = run.config;
  final branch = currentBranch ?? detectBranch(run.project.root);
  if (branch == null) {
    run.log(
      'Warning: nothing is published, the branch cannot be told. Give it with --current-branch.',
    );
    return;
  }
  if (branch != config.branch) {
    run.log(
      'Nothing is published from branch $branch (publication branch: ${config.branch}).',
    );
    return;
  }
  final broker = run.connect();
  try {
    if (!broker.hasToken) {
      throw ToolFailure(
        'no team token: set the environment variable $tokenVariable',
      );
    }
    final definition = await run.scan();
    // First: only a registration creates a service, and it refuses another team's one.
    await broker.register(definition.service);
    await broker.publishClients(definition);
    run.log(
      'Published ${definition.service} ${definition.version}: ${definition.calls.length} call(s), '
      '${definition.unresolved.length} unresolved.',
    );
    for (final entry in definition.unresolved) {
      run.log('Unresolved at ${entry.location}: ${entry.reason}');
    }
  } on UnreachableBroker catch (e) {
    switch (config.mode) {
      case Mode.fail:
        throw ToolFailure(e.message);
      case Mode.warn:
        run.log('Warning: ${e.message}. The publication is not complete.');
      case Mode.ignore:
        break;
    }
  } finally {
    broker.close();
  }
}
