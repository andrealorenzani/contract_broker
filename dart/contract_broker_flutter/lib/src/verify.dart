// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'broker.dart';
import 'check/validator.dart';
import 'config.dart';
import 'failure.dart';
import 'model.dart';
import 'run.dart';

/// Checks the calls of the app against the services they call, sends the results to the broker and
/// fails when the mode says so.
Future<void> verify(Run run) async {
  final environment = run.config.environment;
  if (environment == null) {
    throw ToolFailure(
      'no environment: set "environment" in $configFile or --environment',
    );
  }
  final definition = await run.scan();
  final report = _Report(run.config.mode, definition.service);

  // The checks that need no broker.
  for (final entry in definition.unresolved) {
    report.problem(
      entry.reason == Unresolved.noProvider
          ? 'unannotated_call'
          : 'unresolved_call',
      '${entry.reason} at ${entry.location}',
      provider: entry.provider,
      call: '${entry.location}',
    );
  }

  final broker = run.connect();
  try {
    var reached = true;
    try {
      // First, so that a new app exists before anything is written about it.
      if (broker.hasToken) await broker.register(definition.service);
      await _checkCalls(run, broker, definition, environment, report);
    } on UnreachableBroker catch (e) {
      reached = false;
      report.problem('unreachable_broker', e.message);
    }
    if (reached) {
      if (!broker.hasToken) {
        run.log(
          'Warning: the results are not sent to the broker: no team token ($tokenVariable).',
        );
      } else {
        try {
          await broker.postVerification(
            definition.service,
            definition.version,
            {
              'environment': environment,
              'outcome': report.outcome,
              'findings': report.findings,
            },
          );
        } on UnreachableBroker catch (e) {
          report.problem('unreachable_broker', e.message);
        }
      }
    }
  } finally {
    broker.close();
  }
  report.conclude(run.log);
}

Future<void> _checkCalls(
  Run run,
  BrokerClient broker,
  ClientDefinition definition,
  String environment,
  _Report report,
) async {
  // One request per provider.
  final providers = <String, Resolved?>{};
  final files = <String, Map<String, Object?>?>{};
  for (final call in definition.calls) {
    final provider = call.provider;
    if (!providers.containsKey(provider)) {
      providers[provider] = await broker.resolveEndpoints(
        provider,
        environment,
      );
    }
    final resolved = providers[provider];
    if (resolved != null) {
      report.compare(call, resolved.definition, resolved.description);
      continue;
    }
    if (!files.containsKey(provider)) {
      files[provider] = await broker.external(
        definition.service,
        definition.version,
        provider,
      );
      if (files[provider] == null) {
        run.log(
          'Calls to the external provider $provider are not validated: the broker has no '
          'definition of it.',
        );
      }
    }
    final file = files[provider];
    if (file != null) report.compare(call, file, 'external file');
  }
}

/// The findings of a run, with the mode applied.
class _Report {
  _Report(this.mode, this.consumer);

  final Mode mode;
  final String consumer;
  final List<Map<String, Object?>> findings = [];

  void problem(
    String check,
    String message, {
    String? provider,
    String? call,
    String? version,
  }) {
    if (mode == Mode.ignore) return;
    _add(check, mode.name, message, provider, call, version);
  }

  void compare(Call call, Map<String, Object?> document, String version) {
    if (mode == Mode.ignore) return;
    final problems = validateCall(call.toJson(), document);
    if (problems.isEmpty) {
      _add(
        'broken_contract',
        'pass',
        'the call matches',
        call.provider,
        call.signature,
        version,
      );
    }
    for (final text in problems) {
      problem(
        'broken_contract',
        '$text (call at ${call.location})',
        provider: call.provider,
        call: call.signature,
        version: version,
      );
    }
  }

  void _add(
    String check,
    String status,
    String message,
    String? provider,
    String? call,
    String? version,
  ) => findings.add({
    'check': check,
    'status': status,
    'consumer': consumer,
    'provider': provider,
    'call': call,
    'counterpartVersion': version,
    'message': message,
  });

  int _count(String status) =>
      findings.where((finding) => finding['status'] == status).length;

  String get outcome => _count('fail') > 0
      ? 'fail'
      : _count('warn') > 0
      ? 'warn'
      : 'pass';

  void conclude(void Function(String) log) {
    for (final finding in findings) {
      if (finding['status'] == 'pass') continue;
      final provider = finding['provider'];
      final call = finding['call'];
      log(
        '${'${finding['status']}'.toUpperCase()} ${finding['check']}'
        '${provider == null ? '' : ' provider=$provider'}'
        '${call == null ? '' : ' call=$call'}: ${finding['message']}',
      );
    }
    final failed = _count('fail');
    log(
      'Contract verification: ${_count('pass')} passed, ${_count('warn')} warning(s), '
      '$failed failure(s).',
    );
    if (failed > 0) {
      throw ToolFailure(
        'contract verification failed with $failed problem(s), listed above',
      );
    }
  }
}
