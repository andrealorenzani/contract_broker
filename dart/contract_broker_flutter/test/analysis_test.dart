// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'package:contract_broker_flutter/contract_broker_flutter.dart';
import 'package:contract_broker_flutter/src/scan/url.dart' as url;
import 'package:test/test.dart';

import 'support/app.dart';

const _string = {'type': 'string'};
const _integer = {'type': 'integer'};
const _number = {'type': 'number'};
const _boolean = {'type': 'boolean'};

Map<String, Object?> _object(Map<String, Object?> properties) => {
  'type': 'object',
  'properties': properties,
};

Map<String, Object?> _array(Object items) => {'type': 'array', 'items': items};

final _line = _object({'sku': _string, 'quantity': _integer});
final _order = _object({
  'id': _integer,
  'total': _number,
  'paid': _boolean,
  'buyer': _object({'email': _string}),
  'lines': _array(_line),
});
final _receipt = _object({'number': _string, 'amount': _integer});

void main() {
  late ClientDefinition definition;

  // One reading of the fixture app serves every test: it takes the longest.
  setUpAll(() async {
    final root = await flutterApp(await fixture('shop_app'));
    definition = await scanProject(root, service: 'shop_app', version: '1.4.0');
  });

  Map<String, Object?> call(String method) {
    final found = definition.calls.where((c) => c.location.method == method);
    expect(found, hasLength(1), reason: method);
    return found.single.toJson();
  }

  List<String> params(Map<String, Object?> call, String key) => [
    for (final p in call[key]! as List<Object?>)
      '${(p! as Map)['name']}:${((p as Map)['schema'] as Map)['type'] ?? '-'}',
  ];

  // covers: REQ-196, REQ-199
  test('a call of package:http carries the provider of its annotation', () {
    final order = call('order');
    expect(order['library'], 'dart-http');
    expect(order['provider'], 'orders');
    expect(order['providerSource'], 'annotation');
    expect(order['method'], 'GET');
    expect(order['path'], '/orders/{id}');
    expect(params(order, 'pathParams'), ['id:integer']);
    expect(order['requestBody'], isNull);
    expect(order['response'], _order);
    expect(order['location'], {
      'className': 'lib/orders_client.dart:OrdersClient',
      'method': 'order',
      'line': 22,
    });
    // The annotation nearest to the call wins over the one of the class.
    expect(call('receipts')['provider'], 'billing');
  });

  // covers: REQ-199
  test('query parameters and headers are read from the URL and from maps', () {
    final search = call('search');
    expect(search['path'], '/orders');
    expect(params(search, 'queryParams'), [
      'status:string',
      'page:integer',
      'all:-',
    ]);
    expect(params(search, 'headers'), ['X-Client:-']);
    expect(search['response'], _array(_order));
    final create = call('create');
    expect(create['path'], '/orders');
    expect(params(create, 'queryParams'), ['trace:string']);
    final profile = call('profile');
    expect(profile['library'], 'dart-dio');
    expect(profile['path'], '/users/{userId}/profile');
    expect(params(profile, 'pathParams'), ['userId:integer']);
    expect(params(profile, 'queryParams'), ['full:-', 'version:-']);
    expect(params(profile, 'headers'), ['X-Tenant:-']);
  });

  // covers: REQ-199
  test('a request body comes from toJson, written by hand or generated', () {
    expect(
      call('create')['requestBody'],
      _object({
        'reference': _string,
        'lines': _array(_line),
        'tags': _array(_string),
        'note': _string,
        'express': _boolean,
      }),
    );
    expect(call('update')['requestBody'], _receipt);
    expect(call('note')['requestBody'], _object({'text': {}, 'count': {}}));
    expect(call('save')['requestBody'], _line);
  });

  // covers: REQ-199
  test('the fields read from a response follow it to its fromJson', () {
    expect(call('create')['response'], _receipt);
    expect(call('lines')['response'], _object({'items': _array(_line)}));
    expect(
      call('receipts')['response'],
      _object({'receipts': _array(_receipt)}),
    );
    expect(call('profile')['response'], _object({'email': _string}));
    expect(call('byAddress')['response'], _object({'email': _string}));
    // Only the status is looked at.
    expect(call('exists')['response'], isNull);
  });

  test('every method and form of the two libraries is read', () {
    expect(
      {
        for (final c in definition.calls)
          if (!c.location.className.contains('unresolved'))
            '${c.location.method} ${c.signature}',
      },
      {
        'order GET /orders/{id}',
        'search GET /orders',
        'create POST /orders',
        'update PUT /orders/{id}',
        'note PATCH /orders/{id}/note',
        'lines GET /orders/{id}/lines',
        'exists HEAD /orders/{id}',
        'cancel DELETE /orders/{id}',
        'receipts GET /receipts',
        'profile GET /users/{userId}/profile',
        'save POST /users/favourite',
        'forget DELETE /users/{userId}',
        'byAddress GET /users/by/mail',
      },
    );
    final ids = [for (final c in definition.calls) c.id];
    expect(ids.toSet(), hasLength(ids.length));
  });

  // covers: REQ-199
  test('what cannot be read is listed with its reason, never guessed', () {
    final reasons = {
      for (final u in definition.unresolved) u.location.method: u.reason,
    };
    expect(reasons, {
      'anonymous': Unresolved.noProvider,
      'remoteAddress': 'the URL is only known when the app runs',
      'givenUri': 'the URL is only known when the app runs',
      'passedOn': 'the request passed to send() is built elsewhere',
      'download': 'calls made with Dio.download are not read',
      'anyMethod': 'the method of Dio.request is not a constant',
      'openQuery': 'the query parameters are not a map with constant keys',
      'openHeaders': 'the headers are not a map with constant keys',
      'openBody': 'the fields of the request body cannot be told',
      'rawText':
          'the response is read without the fromJson of a class of the app',
      'handedBack': 'the response is returned to the caller: the fields read are not known',
      'unreadable': 'the fields read by Opaque.fromJson cannot be told',
    });
    final anonymous = definition.unresolved.first.toJson();
    expect(anonymous['provider'], isNull);
    expect(anonymous['library'], 'dart-http');
    // No call is made up for a URL that cannot be read.
    expect(
      definition.calls.map((c) => c.location.method),
      isNot(contains(anyOf('anonymous', 'remoteAddress', 'givenUri'))),
    );
  });

  test('a link in lib/ that leaves the project is not read', () async {
    final outside = await flutterApp({
      'secret.dart': 'const secret = 1;',
    }, resolved: false);
    final root = await flutterApp({'lib/empty.dart': ''});
    await linkInto(root, 'lib/outside.dart', '$outside/secret.dart');
    final read = await scanProject(root, service: 'a', version: '1');
    expect(read.calls, isEmpty);
    expect(read.unresolved, isEmpty);
  });

  test(
    'a project without lib/ or without resolved packages is refused',
    () async {
      final bare = await flutterApp({});
      final unresolved = await flutterApp({'lib/a.dart': ''}, resolved: false);
      Future<void> refused(String root, String text) => expectLater(
        scanProject(root, service: 'a', version: '1'),
        throwsA(
          isA<ToolFailure>().having(
            (e) => e.message,
            'message',
            contains(text),
          ),
        ),
      );
      await refused(bare, 'no lib/ folder');
      await refused(unresolved, 'flutter pub get');
    },
  );

  group('the path of a URL', () {
    url.Part text(String value) => url.Text(value);
    url.Part hole(String name) => url.Hole(name, const {'type': 'string'});
    String? path(List<url.Part> parts) => url.template(parts).template?.path;

    test('drops the scheme, the host and the base URL', () {
      expect(path([text('https://a.example:8443/v1/orders')]), '/v1/orders');
      expect(path([text('https://a.example')]), '/');
      expect(
        path([text('https://'), hole('host'), text('/orders')]),
        '/orders',
      );
      expect(path([hole('scheme'), text('://a.example/orders')]), '/orders');
      expect(path([hole('base'), text('/orders/')]), '/orders/');
      expect(path([hole('apiUrl'), text('orders')]), '/orders');
      expect(path([text('orders//1#top')]), '/orders/1');
    });

    test('keeps holes as parameters, mixed ones too', () {
      final read = url.template([
        text('/files/'),
        hole('name'),
        text('.json?v='),
        hole('v'),
        text('&flag'),
      ]).template!;
      expect(read.path, '/files/{name}.json');
      expect(read.pathParams.single.name, 'name');
      expect([for (final p in read.queryParams) p.name], ['v', 'flag']);
    });

    test('is unknown when the start is only known at run time', () {
      expect(path([hole('address')]), isNull);
      expect(path([hole('id'), text('suffix')]), isNull);
      expect(path([]), isNull);
      expect(url.template([text('/a?'), hole('query')]).reason, isNotNull);
    });
  });
}
