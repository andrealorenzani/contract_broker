// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'failure.dart';
import 'model.dart';

/// The one host that plain HTTP may name.
const plainHost = '127.0.0.1';

/// The most bytes read from one answer of the broker.
const _maxAnswer = 32 * 1024 * 1024;

/// The broker URL: `https://` to any host, plain `http://` only to [plainHost], so that a token
/// never leaves the machine without encryption.
Uri parseBrokerAddress(String? url) {
  if (url == null || url.trim().isEmpty) {
    throw ToolFailure(
      'no broker URL: set "broker" in contract_broker.yaml or --broker',
    );
  }
  final uri = Uri.tryParse(url.trim().replaceAll(RegExp(r'/+$'), ''));
  if (uri == null ||
      uri.host.isEmpty ||
      !(uri.scheme == 'http' || uri.scheme == 'https')) {
    throw ToolFailure('the broker URL must be an http or https URL');
  }
  if (uri.userInfo.isNotEmpty || uri.hasQuery || uri.hasFragment) {
    throw ToolFailure(
      'the broker URL must not hold credentials, a query or a fragment',
    );
  }
  if (uri.scheme == 'http' && uri.host != plainHost) {
    throw ToolFailure(
      'the broker URL must start with https://; plain http:// is accepted only to $plainHost '
      '(this machine), not to ${uri.host}',
    );
  }
  return uri;
}

/// The broker cannot be reached.
class UnreachableBroker implements Exception {
  /// Creates the failure.
  UnreachableBroker(this.message);

  /// What happened.
  final String message;

  @override
  String toString() => message;
}

/// A definition chosen by the broker.
class Resolved {
  /// A definition of [version], chosen because it is `deployed` or the `latest`.
  const Resolved(this.version, this.source, this.definition);

  /// The version.
  final String version;

  /// `deployed` or `latest`.
  final String source;

  /// The definition.
  final Map<String, Object?> definition;

  /// The version with the reason it was chosen.
  String get description => '$version ($source)';
}

/// The broker REST API. The token is sent only in the `Authorization` header of writes, redirects
/// are not followed, and no message repeats the token.
class BrokerClient {
  /// A client of the broker at [base].
  BrokerClient(
    this.base, {
    String? token,
    SecurityContext? trust,
    this.timeout = const Duration(seconds: 10),
    this.backOff = const Duration(seconds: 1),
  }) : _token = token == null || token.trim().isEmpty ? null : token.trim(),
       _http = HttpClient(context: trust) {
    _http.connectionTimeout = timeout;
    // A proxy of the environment would receive a token sent in plain text to this machine.
    if (base.scheme == 'http') _http.findProxy = (_) => 'DIRECT';
  }

  /// The broker URL.
  final Uri base;

  /// The longest wait for one answer.
  final Duration timeout;

  /// The wait before the first retry; each further one doubles it.
  final Duration backOff;

  final String? _token;
  final HttpClient _http;

  /// Whether writes are possible.
  bool get hasToken => _token != null;

  /// Registers the app to the team of the token.
  Future<void> register(String service) =>
      _write('PUT', '/services/${_segment(service)}/registration', const {});

  /// Publishes the calls of a version; the same version is replaced.
  Future<void> publishClients(ClientDefinition definition) => _write(
    'PUT',
    '${_version(definition.service, definition.version)}/clients',
    definition.toJson(),
  );

  /// Sends a verification run. It is not retried: a second arrival would be a second run.
  Future<void> postVerification(
    String service,
    String version,
    Map<String, Object?> run,
  ) => _write(
    'POST',
    '${_version(service, version)}/verifications',
    run,
    retries: 0,
  );

  /// The endpoint definition of a provider in an environment, if the broker has one.
  Future<Resolved?> resolveEndpoints(
    String provider,
    String environment,
  ) async {
    final found = await _read(
      '/services/${_segment(provider)}/endpoints/resolve'
      '?environment=${Uri.encodeQueryComponent(environment)}',
    );
    if (found == null) return null;
    final definition = found['definition'];
    return Resolved(
      '${found['version']}',
      '${found['source']}',
      definition is Map<String, Object?> ? definition : const {},
    );
  }

  /// The definition attached for an external provider, if any.
  Future<Map<String, Object?>?> external(
    String service,
    String version,
    String provider,
  ) => _read(
    '${_version(service, version)}/external/${_segment(provider)}/swagger',
  );

  /// Closes the connections.
  void close() => _http.close(force: true);

  String _version(String service, String version) =>
      '/services/${_segment(service)}/versions/${_segment(version)}';

  /// One path segment. Values that would change the path are refused.
  static String _segment(String value) {
    if (value.isEmpty || value == '.' || value == '..') {
      throw ToolFailure('invalid name "$value"');
    }
    return Uri.encodeComponent(value);
  }

  Future<void> _write(
    String method,
    String path,
    Map<String, Object?> body, {
    int retries = 3,
  }) async {
    if (_token == null) {
      throw ToolFailure(
        'no team token: set the environment variable CONTRACT_BROKER_TOKEN',
      );
    }
    final answer = await _send(
      method,
      path,
      utf8.encode(jsonEncode(body)),
      retries,
    );
    if (answer.status ~/ 100 != 2) throw _refused(method, path, answer);
  }

  Future<Map<String, Object?>?> _read(String path) async {
    final answer = await _send('GET', path, null, 3);
    if (answer.status == 404) return null;
    if (answer.status != 200) throw _refused('GET', path, answer);
    final body = _json(answer.body);
    if (body == null) {
      throw ToolFailure('the broker answered something that is not JSON');
    }
    return body;
  }

  /// Sends a request, again after a network error or a 5xx answer.
  Future<_Answer> _send(
    String method,
    String path,
    List<int>? body,
    int retries,
  ) async {
    var wait = backOff;
    for (var attempt = 0; ; attempt++) {
      String problem;
      try {
        final answer = await _once(method, path, body).timeout(timeout);
        if (answer.status < 500) return answer;
        if (attempt >= retries) {
          if (const [502, 503, 504].contains(answer.status)) {
            throw UnreachableBroker(
              'the broker at $base is not available (HTTP ${answer.status})',
            );
          }
          return answer;
        }
      } on IOException catch (e) {
        problem = _redact('the broker at $base cannot be reached: $e');
        if (attempt >= retries) throw UnreachableBroker(problem);
      } on TimeoutException {
        problem =
            'the broker at $base did not answer in ${timeout.inSeconds} s';
        if (attempt >= retries) throw UnreachableBroker(problem);
      }
      await Future<void>.delayed(wait);
      wait *= 2;
    }
  }

  Future<_Answer> _once(String method, String path, List<int>? body) async {
    final request = await _http.openUrl(method, Uri.parse('$base/api/v1$path'));
    request.followRedirects = false;
    request.headers.set(HttpHeaders.acceptHeader, 'application/json');
    if (body != null) {
      request.headers.contentType = ContentType.json;
      try {
        request.headers.set(HttpHeaders.authorizationHeader, 'Bearer $_token');
      } on FormatException {
        // The library repeats an invalid header value in its message: that value is the token.
        request.abort();
        throw ToolFailure(
          'the team token holds characters that cannot be sent',
        );
      }
      request.contentLength = body.length;
      request.add(body);
    }
    final response = await request.close();
    final bytes = BytesBuilder(copy: false);
    await for (final chunk in response) {
      bytes.add(chunk);
      if (bytes.length > _maxAnswer) {
        throw ToolFailure('the answer of the broker is too large');
      }
    }
    return _Answer(response.statusCode, bytes.takeBytes());
  }

  static Map<String, Object?>? _json(List<int> body) {
    try {
      final value = jsonDecode(utf8.decode(body));
      return value is Map<String, Object?> ? value : null;
    } on FormatException {
      return null;
    }
  }

  ToolFailure _refused(String method, String path, _Answer answer) {
    final detail = _json(answer.body)?['message'];
    return ToolFailure(
      _redact(
        'the broker refused $method $path with HTTP ${answer.status}'
        '${detail is String ? ': $detail' : ''}',
      ),
    );
  }

  String _redact(String message) =>
      _token == null ? message : message.replaceAll(_token, '<token>');
}

class _Answer {
  const _Answer(this.status, this.body);

  final int status;
  final List<int> body;
}
