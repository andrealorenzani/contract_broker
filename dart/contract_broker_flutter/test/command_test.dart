// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';
import 'dart:io';

import 'package:contract_broker_flutter/contract_broker_flutter.dart';
import 'package:test/test.dart';

import 'support/app.dart';
import 'support/broker.dart';

const _token = 'cbt_secret_value';

const _client = '''
import 'dart:convert';

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:http/http.dart' as http;

class Order {
  Order.fromJson(Map<String, dynamic> json) : total = json['total'] as num;

  final num total;
}

@ContractProvider('orders')
class Orders {
  Future<Order> order(int id) async {
    final response = await http.get(Uri.parse('https://shop.example/orders/\$id'));
    return Order.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
  }
}
''';

const _history = '''
@ContractProvider('orders')
Future<void> history() async {
  await http.delete(Uri.parse('https://shop.example/history'));
}
''';

Map<String, Object?> _provider({String field = 'total'}) => {
  'service': 'orders',
  'version': '7',
  'source': 'latest',
  'definition': {
    'openapi': '3.0.3',
    'paths': {
      '/orders/{id}': {
        'get': {
          'responses': {
            '200': {
              'content': {
                'application/json': {
                  'schema': {
                    'type': 'object',
                    'properties': {
                      field: {'type': 'number'},
                    },
                  },
                },
              },
            },
          },
        },
      },
    },
  },
};

const _resolve = 'GET /api/v1/services/orders/endpoints/resolve';
const _runs = 'POST /api/v1/services/shop_app/versions/1.4.0/verifications';
const _clients = 'PUT /api/v1/services/shop_app/versions/1.4.0/clients';

class _Result {
  _Result(this.code, this.out);

  final int code;
  final String out;
}

Future<_Result> _run(
  String app,
  List<String> arguments, {
  Map<String, String> environment = const {'CONTRACT_BROKER_TOKEN': _token},
}) async {
  final lines = <String>[];
  final code = await runCommand(
    arguments,
    environment: environment,
    directory: app,
    out: lines.add,
    err: lines.add,
    backOff: const Duration(milliseconds: 1),
  );
  return _Result(code, lines.join('\n'));
}

void main() {
  late FakeBroker broker;

  setUp(() async => broker = await FakeBroker.start());

  Future<String> app({String source = _client, String mode = 'fail'}) =>
      flutterApp({
        'lib/orders.dart': source,
        'contract_broker.yaml':
            'broker: ${broker.url}\nenvironment: test\nmode: $mode\n',
        '.git/HEAD': 'ref: refs/heads/main\n',
      });

  // covers: REQ-197, REQ-198
  test(
    'publish registers the app and sends its calls under name and version',
    () async {
      final root = await app();
      final first = await _run(root, ['publish']);
      expect(first.code, 0, reason: first.out);
      expect(first.out, contains('Published shop_app 1.4.0: 1 call(s)'));
      expect(first.out, isNot(contains(_token)));
      expect(
        [for (final r in broker.received) r.line],
        ['PUT /api/v1/services/shop_app/registration', _clients],
      );
      expect(
        broker.received.every((r) => r.authorization == 'Bearer $_token'),
        isTrue,
      );
      final sent = broker.received.last.json;
      expect(sent['schemaVersion'], 1);
      expect(sent['service'], 'shop_app');
      // The version of pubspec.yaml without the build number.
      expect(sent['version'], '1.4.0');
      expect((sent['calls'] as List).single['provider'], 'orders');

      // A rebuild of the same version replaces what was published: same address, same body.
      final second = await _run(root, ['publish']);
      expect(second.code, 0);
      expect(broker.received.last.line, _clients);
      expect(broker.received.last.body, broker.received[1].body);
    },
  );

  // covers: REQ-197
  test('publication happens from the publication branch only', () async {
    final root = await app();
    final other = await _run(root, ['publish', '--current-branch', 'feature']);
    expect(other.code, 0);
    expect(other.out, contains('Nothing is published from branch feature'));
    File('$root/.git/HEAD').writeAsStringSync('0123abc\n');
    final detached = await _run(root, ['publish']);
    expect(detached.code, 0);
    expect(detached.out, contains('the branch cannot be told'));
    expect(broker.received, isEmpty);
  });

  // covers: REQ-197
  test('publication needs the token of the environment', () async {
    final result = await _run(await app(), ['publish'], environment: {});
    expect(result.code, 1);
    expect(result.out, contains('CONTRACT_BROKER_TOKEN'));
    expect(broker.received, isEmpty);
  });

  test('a refusal of the broker is shown without the token', () async {
    broker.answers['PUT /api/v1/services/shop_app/registration'] = [
      (403, {'message': 'the service belongs to another team, not $_token'}),
    ];
    final result = await _run(await app(), ['publish']);
    expect(result.code, 1);
    expect(result.out, contains('HTTP 403'));
    expect(result.out, contains('another team, not <token>'));
    expect(broker.received, hasLength(1));
  });

  test(
    'a request is tried again after a server error, then given up',
    () async {
      const registration = 'PUT /api/v1/services/shop_app/registration';
      broker.answers[registration] = [(503, null), (502, null), (204, null)];
      final root = await app();
      final recovered = await _run(root, ['publish']);
      expect(recovered.code, 0, reason: recovered.out);
      expect(broker.received, hasLength(4));

      broker.received.clear();
      broker.answers[registration] = [(503, null)];
      final lost = await _run(root, ['publish']);
      expect(lost.code, 1);
      expect(lost.out, contains('not available (HTTP 503)'));
      // The request and three retries.
      expect(broker.received, hasLength(4));
      final warned = await _run(root, ['publish', '--mode', 'warn']);
      expect(warned.code, 0);
      expect(warned.out, contains('The publication is not complete'));
      expect((await _run(root, ['publish', '--mode', 'ignore'])).code, 0);

      broker.received.clear();
      broker.answers[registration] = [
        (500, {'message': 'broken'}),
      ];
      final failed = await _run(root, ['publish']);
      expect(failed.out, contains('HTTP 500: broken'));
    },
  );

  // covers: REQ-199, REQ-201
  test(
    'verify passes and reports a run when the services deliver what is read',
    () async {
      broker.answers[_resolve] = [(200, _provider())];
      broker.answers[_runs] = [
        (201, {'id': 1}),
      ];
      final result = await _run(await app(), ['verify']);
      expect(result.code, 0, reason: result.out);
      expect(result.out, contains('1 passed, 0 warning(s), 0 failure(s)'));
      expect(broker.received[1].line, '$_resolve?environment=test');
      // Reads carry no token.
      expect(broker.received[1].authorization, isNull);
      final run = broker.received.last.json;
      expect(run['environment'], 'test');
      expect(run['outcome'], 'pass');
      expect(run['findings'], [
        {
          'check': 'broken_contract',
          'status': 'pass',
          'consumer': 'shop_app',
          'provider': 'orders',
          'call': 'GET /orders/{id}',
          'counterpartVersion': '7 (latest)',
          'message': 'the call matches',
        },
      ]);
    },
  );

  // covers: REQ-197, REQ-199
  test(
    'a call to a path the service does not expose fails the app build',
    () async {
      broker.answers[_resolve] = [(200, _provider())];
      broker.answers[_runs] = [
        (201, {'id': 1}),
      ];
      final root = await app(source: '$_client$_history');
      final result = await _run(root, ['verify']);
      expect(result.code, 1);
      expect(result.out, contains('the provider has no path /history'));
      expect(broker.received.last.json['outcome'], 'fail');
      // The provider is asked once, however many calls name it.
      expect(
        broker.received.where((r) => r.path.contains('resolve')),
        hasLength(1),
      );

      // warn reports and passes; ignore does not report.
      final warned = await _run(root, ['verify', '--mode', 'warn']);
      expect(warned.code, 0, reason: warned.out);
      expect(warned.out, contains('WARN broken_contract'));
      expect(broker.received.last.json['outcome'], 'warn');
      final ignored = await _run(root, ['verify', '--mode', 'ignore']);
      expect(ignored.code, 0);
      expect(broker.received.last.json['findings'], isEmpty);
    },
  );

  // covers: REQ-199
  test(
    'a field the app reads that the service removed fails the app build',
    () async {
      broker.answers[_resolve] = [(200, _provider(field: 'amount'))];
      final result = await _run(await app(), ['verify'], environment: {});
      expect(result.code, 1);
      expect(
        result.out,
        contains('response.total is read but the provider no longer has it'),
      );
      expect(result.out, contains('not sent to the broker'));
      expect(broker.received.map((r) => r.method), everyElement('GET'));
    },
  );

  test('unresolved and unnamed calls are reported by their check', () async {
    const unreadable = '''
Future<void> anonymous() async => http.delete(Uri.parse('https://a/x'));

@ContractProvider('orders')
Future<void> remote(String address) async {
  await http.delete(Uri.parse(address));
}
''';
    broker.answers[_resolve] = [(200, _provider())];
    broker.answers[_runs] = [
      (201, {'id': 1}),
    ];
    final result = await _run(await app(source: '$_client$unreadable'), [
      'verify',
    ]);
    expect(result.code, 1);
    expect(
      [
        for (final f in broker.received.last.json['findings'] as List)
          '${f['check']} ${f['status']}',
      ],
      ['unannotated_call fail', 'unresolved_call fail', 'broken_contract pass'],
    );
  });

  test('a provider the broker does not know is external: file or nothing', () async {
    final root = await app();
    final unknown = await _run(root, ['verify'], environment: {});
    expect(unknown.code, 0, reason: unknown.out);
    expect(unknown.out, contains('external provider orders are not validated'));
    broker.answers['GET /api/v1/services/shop_app/versions/1.4.0/external/orders/swagger'] =
        [(200, _provider(field: 'amount')['definition'])];
    final checked = await _run(root, ['verify'], environment: {});
    expect(checked.code, 1);
    expect(checked.out, contains('no longer has it'));
  });

  test('a broker that cannot be reached follows the mode', () async {
    final root = await app();
    final closed = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final nobody = 'http://127.0.0.1:${closed.port}';
    await closed.close();
    final failed = await _run(root, ['verify', '--broker', nobody]);
    expect(failed.code, 1);
    expect(failed.out, contains('FAIL unreachable_broker'));
    final warned = await _run(root, [
      'verify',
      '--broker',
      nobody,
      '--mode',
      'warn',
    ]);
    expect(warned.code, 0);
    expect(warned.out, contains('cannot be reached'));
  });

  test('verify needs an environment', () async {
    final root = await flutterApp({'lib/a.dart': ''});
    final result = await _run(root, ['verify']);
    expect(result.code, 1);
    expect(result.out, contains('no environment'));
  });

  test('an answer that is not JSON and a token that cannot be sent', () async {
    broker.answers[_resolve] = [(200, 'not json')];
    final root = await app();
    final garbled = await _run(root, ['verify'], environment: {});
    expect(garbled.out, contains('not JSON'));
    final bad = await _run(
      root,
      ['publish'],
      environment: {'CONTRACT_BROKER_TOKEN': 'secret\nvalue'},
    );
    expect(bad.code, 1);
    expect(bad.out, contains('characters that cannot be sent'));
    expect(bad.out, isNot(contains('secret')));
  });

  test('a certificate file that cannot be read is named', () async {
    final root = await flutterApp({
      'lib/a.dart': '',
      'bad.crt': 'not a certificate',
      'contract_broker.yaml': 'broker: https://127.0.0.1:1\nenvironment: test\ncaCertificate: bad.crt\n',
    });
    final result = await _run(root, ['verify']);
    expect(result.code, 1);
    expect(result.out, contains('bad.crt cannot be read'));
    // The variable of the machine wins over the file named in the project.
    final given = await _run(
      root,
      ['verify'],
      environment: {'CONTRACT_BROKER_CA_CERTIFICATE': 'other.crt'},
    );
    expect(given.out, contains('other.crt cannot be read'));
  });

  // covers: REQ-197
  test('scan prints the calls and contacts nobody', () async {
    final result = await _run(await app(), ['scan'], environment: {});
    expect(result.code, 0, reason: result.out);
    final printed = jsonDecode(result.out) as Map<String, dynamic>;
    expect((printed['calls'] as List).single['path'], '/orders/{id}');
    expect(broker.received, isEmpty);
  });

  test(
    'wrong usage explains itself, and a folder that is no app stops',
    () async {
      for (final arguments in [
        <String>[],
        ['deploy'],
        ['verify', 'twice'],
        ['--nonsense'],
      ]) {
        final result = await _run('.', arguments);
        expect(result.code, 64, reason: '$arguments');
        expect(result.out, contains('Usage:'));
      }
      expect((await _run('.', ['--help'])).code, 0);
      final dartPackage = await _run(await packageRoot(), ['verify']);
      expect(dartPackage.code, 1);
      expect(dartPackage.out, contains('not a Flutter project'));
    },
  );
}
