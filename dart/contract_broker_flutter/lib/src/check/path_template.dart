// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// Matching of path templates, as the Java plugin does it: template variables are compared by
/// position, not by name.
library;

final _variable = RegExp(r'\{[^/{}]*\}');

/// The segments of a path.
List<String> segments(String path) => [
  for (final segment in path.split('/'))
    if (segment.isNotEmpty) segment,
];

/// True when the segment is exactly one variable.
bool isVariable(String segment) =>
    _variable.matchAsPrefix(segment)?.end == segment.length;

String _shape(String segment) => segment.replaceAll(_variable, '{}');

/// How well a provider path accepts a consumer path: -1 when it does not, else a score where a
/// literal path wins over a template.
int score(List<String> consumer, List<String> provider) {
  if (consumer.length != provider.length) return -1;
  var total = 0;
  for (var i = 0; i < consumer.length; i++) {
    final sent = consumer[i];
    final accepted = provider[i];
    if (_shape(sent) == _shape(accepted)) {
      total += isVariable(accepted) ? 1 : 2;
    } else if (!isVariable(accepted) && !_accepts(accepted, sent)) {
      return -1;
    }
  }
  return total;
}

/// A literal consumer segment may fill a mixed template such as `{name}.json`.
bool _accepts(String template, String literal) {
  if (!_variable.hasMatch(template) || _variable.hasMatch(literal)) {
    return false;
  }
  final pattern = template.split(_variable).map(RegExp.escape).join('.+');
  return RegExp('^$pattern\$').hasMatch(literal);
}
