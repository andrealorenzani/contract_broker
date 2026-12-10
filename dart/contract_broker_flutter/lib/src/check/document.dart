// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// Safe reading of an OpenAPI document: a value of the wrong kind counts as absent.
library;

/// The mapping, or an empty one.
Map<String, Object?> asMap(Object? value) =>
    value is Map<String, Object?> ? value : const {};

/// The list, or an empty one.
List<Object?> asList(Object? value) =>
    value is List<Object?> ? value : const [];

/// The text, or the empty text.
String asText(Object? value) => value is String ? value : '';

const _maxChain = 32;

/// The node itself, or what its local `$ref` points to; unknown targets are empty. References to
/// other documents are never followed.
Map<String, Object?> resolve(Map<String, Object?> document, Object? node) {
  var current = asMap(node);
  for (var i = 0; i < _maxChain; i++) {
    final reference = current[r'$ref'];
    if (reference is! String) return current;
    if (!reference.startsWith('#/')) break;
    Object? target = document;
    for (final raw in reference.substring(2).split('/')) {
      final key = raw.replaceAll('~1', '/').replaceAll('~0', '~');
      if (target is Map) {
        target = target[key];
      } else if (target is List) {
        final index = int.tryParse(key);
        target = index != null && index >= 0 && index < target.length
            ? target[index]
            : null;
      } else {
        target = null;
      }
    }
    current = asMap(target);
  }
  return const {};
}
