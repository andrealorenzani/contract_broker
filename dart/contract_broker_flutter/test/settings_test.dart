// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:io';

import 'package:contract_broker_flutter/contract_broker_flutter.dart';
import 'package:contract_broker_flutter/src/branch.dart';
import 'package:contract_broker_flutter/src/broker.dart';
import 'package:contract_broker_flutter/src/config.dart';
import 'package:contract_broker_flutter/src/project.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

import 'support/app.dart';

Matcher _failure(String text) => throwsA(
  isA<ToolFailure>().having((e) => e.message, 'message', contains(text)),
);

void main() {
  // covers: REQ-200
  test('a Flutter app for Android or iOS is accepted', () async {
    for (final folders in [
      ['android'],
      ['ios'],
      ['android', 'ios'],
    ]) {
      final root = await flutterApp({}, folders: folders, resolved: false);
      final project = FlutterProject.read(root);
      expect(project.name, 'shop_app');
      // The build number after the + is not part of the version.
      expect(project.version, '1.4.0');
    }
  });

  // covers: REQ-200
  test('a project that is not Flutter stops with a clear message', () async {
    final dart = await flutterApp(
      {},
      pubspec: 'name: tool\nversion: 1.0.0\ndependencies:\n  path: any\n',
      resolved: false,
    );
    expect(() => FlutterProject.read(dart), _failure('not a Flutter project'));
    final empty = Directory.systemTemp.createTempSync('not_a_project');
    addTearDown(() => empty.deleteSync(recursive: true));
    expect(() => FlutterProject.read(empty.path), _failure('no pubspec.yaml'));
  });

  // covers: REQ-200
  test('a web or desktop only app is told it is not tested', () async {
    final root = await flutterApp(
      {},
      folders: ['web', 'linux'],
      resolved: false,
    );
    expect(
      () => FlutterProject.read(root),
      _failure('web and desktop targets are not tested'),
    );
  });

  test(
    'a name the broker refuses and a missing version are explained',
    () async {
      const flutter = 'dependencies:\n  flutter:\n    sdk: flutter\n';
      final hidden = await flutterApp(
        {},
        pubspec: 'name: _app\nversion: 1.0.0\n$flutter',
        resolved: false,
      );
      expect(() => FlutterProject.read(hidden), _failure('service name'));
      final bare = await flutterApp(
        {},
        pubspec: 'name: app\n$flutter',
        resolved: false,
      );
      expect(() => FlutterProject.read(bare), _failure('no version'));
      final broken = await flutterApp({}, pubspec: 'name: [', resolved: false);
      expect(() => FlutterProject.read(broken), _failure('not valid YAML'));
      final list = await flutterApp({}, pubspec: '- a\n', resolved: false);
      expect(() => FlutterProject.read(list), _failure('keys and values'));
    },
  );

  Future<String> configured(String yaml) =>
      flutterApp({'contract_broker.yaml': yaml}, resolved: false);

  // covers: REQ-197
  test('the settings have the defaults of the Java plugin', () async {
    final none = Config.read((await flutterApp({}, resolved: false)));
    expect(none.mode, Mode.fail);
    expect(none.branch, 'main');
    expect(none.broker, isNull);
    final root = await configured(
      'broker: https://broker.example\nservice: shop\nenvironment: test\n'
      'mode: WARN\nbranch: release\ncaCertificate: ca.crt\n',
    );
    final all = Config.read(root);
    expect(
      [all.broker, all.service, all.environment, all.branch, all.caCertificate],
      ['https://broker.example', 'shop', 'test', 'release', 'ca.crt'],
    );
    expect(all.mode, Mode.warn);
    final over = Config.read(root, {'environment': 'prod', 'mode': 'ignore'});
    expect(over.environment, 'prod');
    expect(over.mode, Mode.ignore);
    expect(Config.read(await configured('# nothing\n')).mode, Mode.fail);
  });

  // covers: REQ-197
  test(
    'a token in the settings file is refused without being repeated',
    () async {
      for (final key in ['token', 'teamToken', 'CONTRACT_BROKER_TOKEN']) {
        final root = await configured('$key: cbt_secret_value\n');
        expect(
          () => Config.read(root),
          throwsA(
            isA<ToolFailure>().having(
              (e) => e.message,
              'message',
              allOf(contains(tokenVariable), isNot(contains('cbt_secret'))),
            ),
          ),
        );
      }
    },
  );

  test('unknown keys, values and modes are refused', () async {
    for (final (yaml, text) in [
      ('brokr: x\n', 'unknown key "brokr"'),
      ('broker: [a]\n', 'must be a text'),
      ('mode: loud\n', 'fail, warn or ignore'),
    ]) {
      final root = await configured(yaml);
      expect(() => Config.read(root), _failure(text), reason: yaml);
    }
  });

  test('plain HTTP is accepted only to this machine', () {
    expect(
      parseBrokerAddress('https://broker.example/').toString(),
      'https://broker.example',
    );
    expect(parseBrokerAddress('http://127.0.0.1:8080').port, 8080);
    for (final (url, text) in [
      (null, 'no broker URL'),
      ('ftp://a', 'http or https'),
      ('nonsense', 'http or https'),
      ('http://broker.example', 'must start with https'),
      ('http://localhost:8080', 'must start with https'),
      ('https://user:pw@a', 'credentials'),
      ('https://a?x=1', 'query'),
    ]) {
      expect(() => parseBrokerAddress(url), _failure(text), reason: '$url');
    }
  });

  // covers: REQ-197
  test('the branch is read from .git, also through a worktree pointer', () {
    final root = Directory.systemTemp.createTempSync('branch');
    addTearDown(() => root.deleteSync(recursive: true));
    void write(String path, String text) => File(p.join(root.path, path))
      ..createSync(recursive: true)
      ..writeAsStringSync(text);
    write('repo/.git/HEAD', 'ref: refs/heads/main\n');
    write('repo/app/pubspec.yaml', '');
    expect(detectBranch(p.join(root.path, 'repo', 'app')), 'main');
    write('real/HEAD', 'ref: refs/heads/feature/x\n');
    write('tree/.git', 'gitdir: ../real\n');
    expect(detectBranch(p.join(root.path, 'tree')), 'feature/x');
    write('detached/.git/HEAD', '0123456789abcdef\n');
    expect(detectBranch(p.join(root.path, 'detached')), isNull);
    write('odd/.git', 'something else\n');
    expect(detectBranch(p.join(root.path, 'odd')), isNull);
    write('empty/.git/config', '');
    expect(detectBranch(p.join(root.path, 'empty')), isNull);
  });
}
