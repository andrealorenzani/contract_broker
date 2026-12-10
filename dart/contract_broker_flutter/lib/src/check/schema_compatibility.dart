// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'document.dart';

/// Deeper structures are not compared.
const _maxDepth = 32;

/// Most values compared for one call: self-referring choices would otherwise never end.
const _maxSteps = 20000;

/// Compares the schema a consumer uses (inline) with the schema a provider declares (it may refer
/// to the components of its document). The rules are those of `SchemaCompatibility.java`.
class SchemaCompatibility {
  /// Writes what does not fit into [problems].
  SchemaCompatibility(this.document, this.problems) : _steps = [0];

  SchemaCompatibility._(this.document, this.problems, this._steps);

  /// The provider's document.
  final Map<String, Object?> document;

  /// The problems found so far.
  final List<String> problems;

  final List<int> _steps;

  bool _exhausted(int depth) => depth > _maxDepth || ++_steps[0] > _maxSteps;

  /// The consumer sends a value: the provider must accept it.
  void request(String where, Object? sent, Object? accepted, [int depth = 0]) {
    if (sent == null || _exhausted(depth)) return;
    final alternatives = _alternatives(accepted);
    if (alternatives.length > 1) {
      _anyOf(
        alternatives,
        (shape, found) => found.request(where, sent, shape, depth + 1),
      );
      return;
    }
    final provider = _shape(accepted);
    final schema = asMap(sent);
    final type = _type(schema);
    if (!_assignable(type, schema['format'], provider.type, provider.format)) {
      problems.add(
        '$where has type $type but the provider expects ${provider.description}',
      );
      return;
    }
    if (schema.containsKey('items') && provider.items != null) {
      request('$where[]', schema['items'], provider.items, depth + 1);
    }
    final properties = schema['properties'];
    if (properties is! Map<String, Object?>) return;
    for (final property in properties.entries) {
      final target = provider.properties[property.key];
      // An additional field is ignored by the provider, so it breaks nothing.
      if (target != null) {
        request('$where.${property.key}', property.value, target, depth + 1);
      }
    }
    for (final name in provider.required) {
      if (!properties.containsKey(name)) {
        problems.add(
          '$where.$name is required by the provider and is not sent',
        );
      }
    }
  }

  /// The consumer reads a value: the provider must deliver it.
  void response(
    String where,
    Object? read,
    Object? delivered, [
    int depth = 0,
  ]) {
    if (read == null || _exhausted(depth)) return;
    final alternatives = _alternatives(delivered);
    if (alternatives.length > 1) {
      _anyOf(
        alternatives,
        (shape, found) => found.response(where, read, shape, depth + 1),
      );
      return;
    }
    final provider = _shape(delivered);
    final schema = asMap(read);
    final type = _type(schema);
    if (!_assignable(provider.type, provider.format, type, schema['format'])) {
      problems.add(
        '$where is read as $type but the provider delivers ${provider.description}',
      );
      return;
    }
    if (schema.containsKey('items') && provider.items != null) {
      response('$where[]', schema['items'], provider.items, depth + 1);
    }
    final properties = schema['properties'];
    if (properties is! Map<String, Object?> ||
        (provider.properties.isEmpty && provider.open)) {
      return;
    }
    for (final property in properties.entries) {
      final source = provider.properties[property.key];
      if (source == null) {
        problems.add(
          '$where.${property.key} is read but the provider no longer has it',
        );
      } else {
        response('$where.${property.key}', property.value, source, depth + 1);
      }
    }
  }

  /// With oneOf or anyOf, one matching branch is enough.
  void _anyOf(
    List<Map<String, Object?>> alternatives,
    void Function(Map<String, Object?>, SchemaCompatibility) comparison,
  ) {
    List<String>? first;
    for (final alternative in alternatives) {
      final found = <String>[];
      comparison(alternative, SchemaCompatibility._(document, found, _steps));
      if (found.isEmpty) return;
      first ??= found;
    }
    problems.addAll(first!);
  }

  List<Map<String, Object?>> _alternatives(Object? schema) {
    final target = resolve(document, schema);
    final branches = [
      for (final keyword in const ['oneOf', 'anyOf'])
        for (final branch in asList(target[keyword]))
          if (asMap(branch)['type'] != 'null') asMap(branch),
    ];
    return branches.isEmpty ? [target] : branches;
  }

  _Shape _shape(Object? schema) {
    final shape = _Shape();
    _merge(shape, schema, Set.identity());
    if (shape.type == null && shape.properties.isNotEmpty) {
      shape.type = 'object';
    }
    if (shape.properties.isEmpty &&
        (shape.type == null || shape.type == 'object')) {
      shape.open = true;
    }
    return shape;
  }

  void _merge(_Shape shape, Object? schema, Set<Object> seen) {
    final node = resolve(document, schema);
    if (!seen.add(node)) return;
    final branches = _alternatives(node);
    if (branches.length == 1 && !identical(branches.first, node)) {
      _merge(shape, branches.first, seen);
    }
    shape.type ??= _type(node);
    final format = node['format'];
    if (format is String) shape.format ??= format;
    shape.items ??= node['items'];
    final properties = asMap(node['properties']);
    for (final property in properties.entries) {
      shape.properties.putIfAbsent(property.key, () => property.value);
    }
    for (final name in asList(node['required'])) {
      // A read-only field is never sent by a client, even when it is listed as required.
      if (name is String && asMap(properties[name])['readOnly'] != true) {
        shape.required.add(name);
      }
    }
    for (final part in asList(node['allOf'])) {
      _merge(shape, part, seen);
    }
  }
}

/// The provider's view of one value: composed and referenced schemas merged.
class _Shape {
  String? type;
  String? format;
  Object? items;
  bool open = false;
  final Map<String, Object?> properties = {};
  final Set<String> required = {};

  String get description => format == null ? '$type' : '$type ($format)';
}

/// The type of a schema; OpenAPI 3.1 type arrays count their first type that is not null.
String? _type(Map<String, Object?> schema) {
  final type = schema['type'];
  if (type is String) return type;
  for (final candidate in asList(type)) {
    if (candidate is String && candidate != 'null') return candidate;
  }
  return null;
}

/// Whether every value of the source type fits the target type. Unknown types are accepted.
bool _assignable(
  String? source,
  Object? sourceFormat,
  String? target,
  Object? targetFormat,
) {
  if (source == null || target == null) return true;
  if (source == target) {
    return !(source == 'integer' &&
        sourceFormat == 'int64' &&
        targetFormat == 'int32');
  }
  return source == 'integer' && target == 'number';
}
