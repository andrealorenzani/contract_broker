// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';
import 'dart:io';

import 'package:booking_app/booking_client.dart';
import 'package:booking_app/guest_client.dart';
import 'package:contract_broker_flutter/contract_broker_flutter.dart';
import 'package:dio/dio.dart';
import 'package:http/http.dart' as http;
import 'package:test/test.dart';

/// The endpoint definition that the build of `example/producer` publishes, for the part the app
/// uses. [field] is the name of the guest in a booking; [path] the path of one booking.
Map<String, Object?> producer({
  String field = 'guest',
  String path = '/bookings/{id}',
}) => {
  'openapi': '3.0.3',
  'paths': {
    path: {
      'get': {
        'parameters': [
          {
            'name': 'id',
            'in': 'path',
            'required': true,
            'schema': {'type': 'integer', 'format': 'int64'},
          },
        ],
        'responses': {
          '200': {
            'content': {
              'application/json': {
                'schema': {
                  'type': 'object',
                  'properties': {
                    'id': {'type': 'integer', 'format': 'int64'},
                    field: {'type': 'string'},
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

void main() {
  late ClientDefinition app;

  setUpAll(() async {
    app = await scanProject('.', service: 'booking_app', version: '1');
  });

  List<String> problems(Map<String, Object?> document) => [
    for (final call in app.calls) ...validateCall(call.toJson(), document),
  ];

  test('both clients are read, with the service they call', () {
    expect(
      [for (final c in app.calls) '${c.library} ${c.provider} ${c.signature}'],
      [
        'dart-http BookingEngine GET /bookings/{id}',
        'dart-dio BookingEngine GET /bookings/{id}',
      ],
    );
    expect(app.unresolved, isEmpty);
  });

  test('the app matches the producer as it is', () {
    expect(problems(producer()), isEmpty);
  });

  // covers: REQ-206
  test('a field the app reads that the producer renames is found', () {
    expect(
      problems(producer(field: 'name')),
      everyElement('response.guest is read but the provider no longer has it'),
    );
    expect(problems(producer(field: 'name')), hasLength(2));
  });

  test('a path the producer does not expose is found', () {
    expect(
      problems(producer(path: '/reservations/{id}')),
      everyElement(contains('the provider has no path /bookings/{id}')),
    );
  });

  test('the clients work against a server', () async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    server.listen((request) {
      request.response.headers.contentType = ContentType.json;
      request.response.write(jsonEncode({'id': 7, 'guest': 'Ada'}));
      request.response.close();
    });
    final address = 'http://127.0.0.1:${server.port}';
    final client = http.Client();
    addTearDown(client.close);
    expect((await BookingClient(client, address).booking(7)).guest, 'Ada');
    final dio = Dio(BaseOptions(baseUrl: address));
    addTearDown(dio.close);
    expect(await GuestClient(dio).guestOf(7), 'Ada');
  });
}
