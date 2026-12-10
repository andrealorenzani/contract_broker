// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// A broker that records what it is sent, on this machine.
library;

import 'dart:convert';
import 'dart:io';

import 'package:test/test.dart';

/// One request received.
class Received {
  Received(this.method, this.path, this.authorization, this.body);

  final String method;
  final String path;
  final String? authorization;
  final String body;

  String get line => '$method $path';

  Map<String, dynamic> get json => jsonDecode(body) as Map<String, dynamic>;
}

/// An answer: the status and the JSON body.
typedef Answer = (int, Object?);

class FakeBroker {
  FakeBroker._(this._server);

  final HttpServer _server;
  final List<Received> received = [];

  /// Answers by the start of "METHOD path"; each use takes the next one, the last one stays.
  final Map<String, List<Answer>> answers = {};

  String get url => 'http://127.0.0.1:${_server.port}';

  static Future<FakeBroker> start() async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    final broker = FakeBroker._(server);
    server.listen(broker._handle);
    addTearDown(() => server.close(force: true));
    return broker;
  }

  Future<void> _handle(HttpRequest request) async {
    final body = await utf8.decodeStream(request);
    final uri = request.uri;
    final path = '${uri.path}${uri.hasQuery ? '?${uri.query}' : ''}';
    received.add(
      Received(
        request.method,
        path,
        request.headers.value(HttpHeaders.authorizationHeader),
        body,
      ),
    );
    final line = '${request.method} $path';
    final key = answers.keys.where(line.startsWith).firstOrNull;
    var (status, reply) = (
      request.method == 'GET' ? 404 : 204,
      null as Object?,
    );
    if (key != null) {
      final list = answers[key]!;
      (status, reply) = list.length > 1 ? list.removeAt(0) : list.first;
    }
    request.response.statusCode = status;
    if (reply != null) {
      request.response.write(reply is String ? reply : jsonEncode(reply));
    }
    await request.response.close();
  }
}
