// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The client definition, wire format `schemaVersion` 1, as the Java plugin writes it.
library;

/// A schema object of OpenAPI. An empty one means "present, type unknown".
typedef Schema = Map<String, Object?>;

/// Where a call is written.
class Location {
  /// A place in the source of the app.
  const Location(this.className, this.method, this.line);

  /// The file, and the class when the call is in one.
  final String className;

  /// The function or method.
  final String method;

  /// The line, from 1.
  final int line;

  /// The wire form.
  Map<String, Object?> toJson() => {
    'className': className,
    'method': method,
    'line': line,
  };

  @override
  String toString() => '$className.$method:$line';
}

/// A path parameter, query parameter or header sent by a call.
class Param {
  /// A parameter with the schema of its value.
  const Param(this.name, this.schema);

  /// Its name.
  final String name;

  /// What is sent.
  final Schema schema;

  /// The wire form.
  Map<String, Object?> toJson() => {'name': name, 'schema': schema};
}

/// One outgoing call.
class Call {
  /// A call towards a named provider.
  const Call({
    required this.id,
    required this.library,
    required this.provider,
    required this.method,
    required this.path,
    required this.location,
    this.pathParams = const [],
    this.queryParams = const [],
    this.headers = const [],
    this.requestBody,
    this.response,
  });

  /// Unique within the definition.
  final String id;

  /// `dart-http` or `dart-dio`.
  final String library;

  /// The name given by `@ContractProvider`.
  final String provider;

  /// The HTTP method, upper case.
  final String method;

  /// The path template, such as `/orders/{id}`.
  final String path;

  /// The parameters of the template, in the order of the path.
  final List<Param> pathParams;

  /// The query parameters sent.
  final List<Param> queryParams;

  /// The headers sent.
  final List<Param> headers;

  /// The body sent, or null when none is.
  final Schema? requestBody;

  /// The fields read from the answer, or null when none are.
  final Schema? response;

  /// Where the call is written.
  final Location location;

  /// The method and path, as shown in findings.
  String get signature => '$method $path';

  /// The wire form.
  Map<String, Object?> toJson() => {
    'id': id,
    'library': library,
    'provider': provider,
    'providerSource': 'annotation',
    'method': method,
    'path': path,
    'pathParams': [for (final p in pathParams) p.toJson()],
    'queryParams': [for (final p in queryParams) p.toJson()],
    'headers': [for (final p in headers) p.toJson()],
    'requestBody': requestBody,
    'response': response,
    'location': location.toJson(),
  };
}

/// A call, or a part of one, that cannot be read from the code. It is reported, never guessed.
class Unresolved {
  /// An entry of the definition.
  const Unresolved(this.library, this.provider, this.reason, this.location);

  /// The reason of a call without `@ContractProvider`.
  static const noProvider =
      'no provider: no @ContractProvider on the method or the class that makes the call';

  /// `dart-http` or `dart-dio`.
  final String library;

  /// The provider, when it is known.
  final String? provider;

  /// What cannot be read.
  final String reason;

  /// Where.
  final Location location;

  /// The wire form.
  Map<String, Object?> toJson() => {
    'library': library,
    'provider': provider,
    'reason': reason,
    'location': location.toJson(),
  };
}

/// The outgoing calls of one version of an app.
class ClientDefinition {
  /// A definition of the calls of [service] at [version].
  const ClientDefinition(
    this.service,
    this.version,
    this.calls,
    this.unresolved,
  );

  /// The app's name in the broker.
  final String service;

  /// The version of `pubspec.yaml`, without the build number.
  final String version;

  /// The calls that could be read.
  final List<Call> calls;

  /// What could not be read.
  final List<Unresolved> unresolved;

  /// The wire form.
  Map<String, Object?> toJson() => {
    'schemaVersion': 1,
    'service': service,
    'version': version,
    'calls': [for (final call in calls) call.toJson()],
    'unresolved': [for (final entry in unresolved) entry.toJson()],
  };
}
