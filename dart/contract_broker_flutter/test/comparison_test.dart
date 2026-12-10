// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';
import 'dart:io';

import 'package:contract_broker_flutter/contract_broker_flutter.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

import 'support/app.dart';

/// The fixtures that the Java comparison runs too (`SharedFixturesTest.java`), at the root of the
/// repository.
void main() async {
  final folder = Directory(
    p.join(await packageRoot(), '..', '..', 'tests', 'fixtures', 'mobile'),
  );
  final files = folder.listSync().whereType<File>().toList()
    ..sort((a, b) => a.path.compareTo(b.path));

  test('the shared fixtures are there', () {
    expect(files.length, greaterThanOrEqualTo(4));
  });

  for (final file in files) {
    // covers: REQ-199
    test('the rules of ${p.basename(file.path)}', () {
      final fixture =
          jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
      final document = fixture['endpoints'] as Map<String, dynamic>;
      final calls = (fixture['clients'] as Map)['calls'] as List<dynamic>;
      final found = {
        for (final call in calls)
          (call as Map<String, dynamic>)['id'] as String: validateCall(
            call,
            document,
          )..sort(),
      };
      final expected = {
        for (final entry
            in (fixture['problems'] as Map<String, dynamic>).entries)
          entry.key: (entry.value as List<dynamic>).cast<String>()..sort(),
      };
      expect(found, expected);
    });
  }

  test(
    'references that lead nowhere or loop are empty, never followed out',
    () {
      final call = {
        'method': 'GET',
        'path': '/a',
        'response': {
          'type': 'object',
          'properties': {
            'x': {'type': 'string'},
          },
        },
      };
      for (final reference in [
        '#/components/schemas/Loop',
        '#/nowhere/at/all',
        'https://example.org/other.json#/a',
      ]) {
        final document = {
          'paths': {
            '/a': {
              'get': {
                'responses': {
                  '200': {
                    'content': {
                      'application/json': {
                        'schema': {r'$ref': reference},
                      },
                    },
                  },
                },
              },
            },
          },
          'components': {
            'schemas': {
              'Loop': {r'$ref': '#/components/schemas/Loop'},
            },
          },
        };
        expect(validateCall(call, document), isEmpty, reason: reference);
      }
    },
  );
}
