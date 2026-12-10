// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The breaking-change rules: what in a call of the app no longer works with a provider's OpenAPI
/// document. A port of `ContractValidator.java`; the fixtures in `tests/fixtures/mobile/` run on
/// both, so the two cannot disagree without a failing test.
library;

import 'document.dart';
import 'path_template.dart' as template;
import 'schema_compatibility.dart';

/// Headers every HTTP client may send without the provider declaring them.
const _standardHeaders = {
  'accept',
  'accept-charset',
  'accept-encoding',
  'accept-language',
  'authorization',
  'cache-control',
  'connection',
  'content-length',
  'content-type',
  'cookie',
  'host',
  'if-match',
  'if-modified-since',
  'if-none-match',
  'origin',
  'pragma',
  'referer',
  'user-agent',
};

/// Headers that HTTP clients set by themselves, so requiring them breaks nobody.
const _automaticHeaders = {
  'accept',
  'accept-encoding',
  'content-length',
  'content-type',
  'host',
  'user-agent',
};

/// The problems of a call, in its wire form, against the document; empty when the contract holds.
List<String> validateCall(
  Map<String, Object?> call,
  Map<String, Object?> document,
) {
  final path = asText(call['path']);
  final method = asText(call['method']);
  final match = _findPath(path, document);
  if (match == null) {
    return ['the provider has no path $path (removed or renamed)'];
  }
  final operation = match.item[method.toLowerCase()];
  if (operation is! Map<String, Object?>) {
    return [
      'the provider has no method $method on ${match.path} (removed or renamed)',
    ];
  }
  final problems = <String>[];
  final schemas = SchemaCompatibility(document, problems);
  final declared = _parameters(document, match.item, operation);
  _checkPathParameters(call, match.path, declared, schemas);
  _checkQuery(call, operation, declared, schemas, problems);
  _checkHeaders(call, document, operation, declared, schemas, problems);
  _checkRequestBody(call, document, operation, schemas, problems);
  _checkResponse(call, document, operation, schemas, problems);
  return problems;
}

class _Match {
  const _Match(this.path, this.item);

  final String path;
  final Map<String, Object?> item;
}

/// The best matching path, trying the base paths of the servers as prefixes too.
_Match? _findPath(String path, Map<String, Object?> document) {
  final sent = template.segments(path);
  final bases = {
    '',
    for (final server in asList(document['servers']))
      _basePath(asText(asMap(server)['url'])),
  };
  _Match? best;
  var bestScore = -1;
  for (final entry in asMap(document['paths']).entries) {
    for (final base in bases) {
      final score = template.score(
        sent,
        template.segments('$base${entry.key}'),
      );
      if (score > bestScore) {
        bestScore = score;
        best = _Match('$base${entry.key}', resolve(document, entry.value));
      }
    }
  }
  return best;
}

String _basePath(String url) {
  // A server URL with variables has no base path that can be known.
  if (url.contains('{')) return '';
  return Uri.tryParse(url)?.path.replaceAll(RegExp(r'/+$'), '') ?? '';
}

String _key(String location, String name) =>
    '$location:${location == 'header' ? name.toLowerCase() : name}';

/// Parameters of the path item, replaced by those of the operation.
Map<String, Map<String, Object?>> _parameters(
  Map<String, Object?> document,
  Map<String, Object?> item,
  Map<String, Object?> operation,
) {
  final parameters = <String, Map<String, Object?>>{};
  for (final list in [item['parameters'], operation['parameters']]) {
    for (final entry in asList(list)) {
      final parameter = resolve(document, entry);
      parameters[_key(asText(parameter['in']), asText(parameter['name']))] =
          parameter;
    }
  }
  return parameters;
}

Object? _schemaOf(Map<String, Object?> parameter) {
  final schema = parameter['schema'];
  if (schema != null) return schema;
  final content = asMap(parameter['content']);
  return content.isEmpty ? null : asMap(content.values.first)['schema'];
}

List<Map<String, Object?>> _sent(Map<String, Object?> call, String key) => [
  for (final entry in asList(call[key])) asMap(entry),
];

void _checkPathParameters(
  Map<String, Object?> call,
  String providerPath,
  Map<String, Map<String, Object?>> declared,
  SchemaCompatibility schemas,
) {
  final sent = template.segments(asText(call['path']));
  final accepted = template.segments(providerPath);
  final values = _sent(call, 'pathParams');
  var hole = 0;
  for (var i = 0; i < sent.length; i++) {
    if (template.isVariable(sent[i]) &&
        template.isVariable(accepted[i]) &&
        hole < values.length) {
      final name = accepted[i].substring(1, accepted[i].length - 1);
      final parameter = declared[_key('path', name)];
      if (parameter != null) {
        schemas.request(
          'path parameter $name',
          values[hole]['schema'],
          _schemaOf(parameter),
        );
      }
    }
    hole += '{'.allMatches(sent[i]).length;
  }
}

void _checkQuery(
  Map<String, Object?> call,
  Map<String, Object?> operation,
  Map<String, Map<String, Object?>> declared,
  SchemaCompatibility schemas,
  List<String> problems,
) {
  final open = operation['x-open-query'] == true;
  final sent = <String>{};
  for (final param in _sent(call, 'queryParams')) {
    final name = asText(param['name']);
    sent.add(name);
    final parameter = declared[_key('query', name)];
    if (parameter != null) {
      schemas.request(
        'query parameter $name',
        param['schema'],
        _schemaOf(parameter),
      );
    } else if (!open) {
      problems.add(
        'the provider has no query parameter $name (removed or renamed)',
      );
    }
  }
  for (final parameter in declared.values) {
    final name = asText(parameter['name']);
    if (parameter['in'] == 'query' &&
        parameter['required'] == true &&
        !sent.contains(name)) {
      problems.add(
        'the provider requires the query parameter $name, which is not sent',
      );
    }
  }
}

void _checkHeaders(
  Map<String, Object?> call,
  Map<String, Object?> document,
  Map<String, Object?> operation,
  Map<String, Map<String, Object?>> declared,
  SchemaCompatibility schemas,
  List<String> problems,
) {
  final open = operation['x-open-headers'] == true;
  final schemes = asMap(asMap(document['components'])['securitySchemes']);
  final security = {
    for (final scheme in schemes.values)
      if (asMap(scheme)['in'] == 'header')
        asText(asMap(scheme)['name']).toLowerCase(),
  };
  final sent = <String>{};
  for (final header in _sent(call, 'headers')) {
    final name = asText(header['name']).toLowerCase();
    sent.add(name);
    final parameter = declared[_key('header', name)];
    if (parameter != null) {
      schemas.request(
        'header ${header['name']}',
        header['schema'],
        _schemaOf(parameter),
      );
    } else if (!open &&
        !_standardHeaders.contains(name) &&
        !security.contains(name)) {
      problems.add(
        'the provider has no header ${header['name']} (removed or renamed)',
      );
    }
  }
  for (final parameter in declared.values) {
    final name = asText(parameter['name']);
    final lower = name.toLowerCase();
    if (parameter['in'] == 'header' &&
        parameter['required'] == true &&
        !sent.contains(lower) &&
        !_automaticHeaders.contains(lower)) {
      problems.add('the provider requires the header $name, which is not sent');
    }
  }
}

/// The schema of the JSON content, else of the first content; null when none is declared.
Object? _contentSchema(Object? content) {
  Map<String, Object?>? chosen;
  for (final media in asMap(content).entries) {
    if (media.key.contains('json')) return asMap(media.value)['schema'];
    chosen ??= asMap(media.value);
  }
  return chosen?['schema'];
}

void _checkRequestBody(
  Map<String, Object?> call,
  Map<String, Object?> document,
  Map<String, Object?> operation,
  SchemaCompatibility schemas,
  List<String> problems,
) {
  final body = resolve(document, operation['requestBody']);
  final sent = call['requestBody'];
  if (sent == null) {
    if (body['required'] == true) {
      problems.add('the provider requires a request body, which is not sent');
    }
    return;
  }
  final schema = _contentSchema(body['content']);
  if (schema != null) schemas.request('request body', sent, schema);
}

/// The first success response, else the default one.
Object? _successResponse(Map<String, Object?> responses) {
  final codes = [
    for (final code in responses.keys)
      if (code.startsWith('2')) code,
  ]..sort();
  return codes.isEmpty ? responses['default'] : responses[codes.first];
}

void _checkResponse(
  Map<String, Object?> call,
  Map<String, Object?> document,
  Map<String, Object?> operation,
  SchemaCompatibility schemas,
  List<String> problems,
) {
  final read = asMap(call['response']);
  // A schema without any information reads nothing that could be removed.
  if (read.isEmpty) return;
  final response = resolve(
    document,
    _successResponse(asMap(operation['responses'])),
  );
  final schema = _contentSchema(response['content']);
  if (schema == null) {
    problems.add('a response body is read but the provider declares none');
  } else {
    schemas.response('response', read, schema);
  }
}
