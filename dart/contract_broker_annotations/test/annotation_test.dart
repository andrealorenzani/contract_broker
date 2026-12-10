// SPDX-License-Identifier: BSD-3-Clause
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:test/test.dart';

@ContractProvider('orders')
class _Annotated {}

/// The folder of this package.
Future<Directory> _package() async {
  final library = await Isolate.resolvePackageUri(
    Uri.parse(
      'package:contract_broker_annotations/contract_broker_annotations.dart',
    ),
  );
  return File.fromUri(library!).parent.parent;
}

/// The `dart` program of the SDK that runs this test.
String _dart() {
  final folder = File(Platform.resolvedExecutable).parent.path;
  return '$folder/${Platform.isWindows ? 'dart.exe' : 'dart'}';
}

void main() {
  // covers: REQ-196
  test('the annotation is a constant that carries the provider name', () {
    const annotation = ContractProvider('orders');
    expect(annotation.name, 'orders');
    expect(identical(annotation, const ContractProvider('orders')), isTrue);
    expect(_Annotated(), isNotNull);
  });

  // covers: REQ-196, REQ-201
  test('the package holds no code that runs and nothing that reaches a '
      'network', () async {
    final root = await _package();
    final sources = Directory.fromUri(root.uri.resolve('lib/'))
        .listSync(recursive: true)
        .whereType<File>()
        .toList();
    expect(sources, hasLength(1));
    final source = sources.single.readAsStringSync();
    expect(
      RegExp(r'^\s*(import|export|part)\s', multiLine: true).hasMatch(source),
      isFalse,
    );
    // No dependency, no program, nothing a build runs.
    final pubspec = File.fromUri(root.uri.resolve('pubspec.yaml'))
        .readAsStringSync();
    expect(
      pubspec,
      isNot(contains(RegExp(r'^dependencies:', multiLine: true))),
    );
    expect(pubspec, isNot(contains('executables:')));
    expect(Directory.fromUri(root.uri.resolve('bin/')).existsSync(), isFalse);
    expect(Directory.fromUri(root.uri.resolve('hook/')).existsSync(), isFalse);
  });

  // covers: REQ-196, REQ-201
  test('a release build of an annotated program holds nothing of the '
      'annotation', () async {
    final root = await _package();
    final work = Directory.systemTemp.createTempSync('release_build');
    addTearDown(() => work.deleteSync(recursive: true));
    const marker = 'zz-provider-that-must-not-ship';

    Future<List<int>> build(String name, String annotation) async {
      final folder = Directory('${work.path}/$name')..createSync();
      File('${folder.path}/.dart_tool/package_config.json')
        ..createSync(recursive: true)
        ..writeAsStringSync(
          jsonEncode({
            'configVersion': 2,
            'packages': [
              {
                'name': 'contract_broker_annotations',
                'rootUri': root.uri.toString(),
                'packageUri': 'lib/',
                'languageVersion': '3.14',
              },
              {
                'name': 'app',
                'rootUri': '../',
                'packageUri': './',
                'languageVersion': '3.14',
              },
            ],
          }),
        );
      File('${folder.path}/main.dart').writeAsStringSync('''
import 'package:contract_broker_annotations/contract_broker_annotations.dart';

$annotation
class Orders {
  String path(int id) => '/orders/\$id';
}

// The import is used in both builds.
const Type unused = ContractProvider;

void main(List<String> arguments) {
  print(Orders().path(arguments.length));
}
''');
      final result = await Process.run(_dart(), [
        '--suppress-analytics',
        'compile',
        'aot-snapshot',
        '--output',
        'app.aot',
        'main.dart',
      ], workingDirectory: folder.path);
      expect(result.exitCode, 0, reason: '${result.stdout}${result.stderr}');
      return File('${folder.path}/app.aot').readAsBytesSync();
    }

    final builds = await Future.wait([
      build('with', "@ContractProvider('$marker')"),
      build('none', '// no annotation here'),
    ]);
    final text = latin1.decode(builds.first);
    expect(text, isNot(contains(marker)));
    expect(builds.first.length, builds.last.length);
    // The check would see a string that does ship.
    expect(text, contains('/orders/'));
  }, timeout: const Timeout(Duration(minutes: 3)));
}
