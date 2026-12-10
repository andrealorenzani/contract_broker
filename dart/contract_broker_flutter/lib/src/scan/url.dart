// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The URL of a call, read as text with holes where the code puts a value.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/element/element.dart';

import '../model.dart';
import 'ast.dart';
import 'schemas.dart';

/// A piece of a URL.
sealed class Part {}

/// Text that is written in the code.
class Text extends Part {
  Text(this.text);

  final String text;
}

/// A value known only when the app runs.
class Hole extends Part {
  Hole(this.name, this.schema);

  final String name;
  final Schema schema;
}

/// How many variables are followed to find a string.
const _maxFollow = 4;

/// The pieces of a string expression.
List<Part> stringParts(Expression expression, [int depth = 0]) {
  final value = bare(expression);
  if (value is SimpleStringLiteral) return [Text(value.value)];
  if (value is AdjacentStrings) {
    return [for (final part in value.strings) ...stringParts(part, depth)];
  }
  if (value is StringInterpolation) {
    return [
      for (final element in value.elements)
        if (element is InterpolationString)
          Text(element.value)
        else if (element is InterpolationExpression)
          ...stringParts(element.expression, depth),
    ];
  }
  if (value is BinaryExpression && value.operator.lexeme == '+') {
    return [
      ...stringParts(value.leftOperand, depth),
      ...stringParts(value.rightOperand, depth),
    ];
  }
  final constant = constantString(value);
  if (constant != null) return [Text(constant)];
  final initializer = localInitializer(value);
  if (initializer != null && depth < _maxFollow) {
    final inner = bare(initializer);
    if (inner is StringLiteral || inner is BinaryExpression) {
      return stringParts(inner, depth + 1);
    }
  }
  return [Hole(_nameOf(value), valueSchema(value))];
}

/// The value of a reference to a constant string.
String? constantString(Expression expression) {
  final element = variableOf(expression);
  if (element is VariableElement && element.isConst) {
    return element.computeConstantValue()?.toStringValue();
  }
  return null;
}

String _nameOf(Expression expression) {
  if (expression is MethodInvocation) {
    final target = expression.realTarget;
    // `id.toString()` and `Uri.encodeComponent(id)` are the value they are given.
    if (expression.methodName.name == 'toString' && target != null) {
      return _nameOf(target);
    }
    final arguments = positional(expression.argumentList);
    if (arguments.length == 1) return _nameOf(arguments.single);
  }
  final name = switch (expression) {
    SimpleIdentifier() => expression.name,
    PrefixedIdentifier() => expression.identifier.name,
    PropertyAccess() => expression.propertyName.name,
    _ => 'param',
  };
  return name.replaceAll(RegExp('^_+'), '');
}

/// The pieces of an expression of type `Uri`, and the query map given to its constructor; null
/// when the way it is built cannot be read.
({List<Part> parts, Expression? query})? uriParts(
  Expression expression, [
  int depth = 0,
]) {
  final value = bare(expression);
  if (value is MethodInvocation) {
    final arguments = positional(value.argumentList);
    final name = value.methodName.name;
    if (arguments.isEmpty) return null;
    final target = value.realTarget;
    if ((name == 'parse' || name == 'tryParse') && '$target' == 'Uri') {
      return (parts: stringParts(arguments.first), query: null);
    }
    // `base.resolve('orders')`: the path is the argument.
    if (name == 'resolve' && target?.staticType?.element?.name == 'Uri') {
      return (parts: stringParts(arguments.first), query: null);
    }
    return null;
  }
  if (value is InstanceCreationExpression) {
    final type = value.constructorName.type;
    final constructor = value.constructorName.name?.name;
    final arguments = positional(value.argumentList);
    if (type.name.lexeme != 'Uri' ||
        (constructor != 'https' && constructor != 'http') ||
        arguments.length < 2) {
      return null;
    }
    final path = stringParts(arguments[1]);
    final first = path.isNotEmpty ? path.first : null;
    return (
      parts: [
        if (!(first is Text && first.text.startsWith('/'))) Text('/'),
        ...path,
      ],
      query: arguments.length > 2 ? arguments[2] : null,
    );
  }
  final initializer = localInitializer(value);
  if (initializer != null && depth < _maxFollow) {
    return uriParts(initializer, depth + 1);
  }
  return null;
}

/// A path template with its parameters.
typedef Template = ({
  String path,
  List<Param> pathParams,
  List<Param> queryParams,
});

final _baseName = RegExp(
  'base|url|uri|host|endpoint|server|root|origin|api|prefix',
  caseSensitive: false,
);

/// Turns the pieces of a URL into the path template and the parameters; the scheme, host and base
/// URL are dropped, the provider being named by the annotation. Returns the reason when the pieces
/// do not tell a path.
({Template? template, String? reason}) template(List<Part> parts) {
  const unreadable = 'the URL is only known when the app runs';
  var rest = _merged(parts);
  if (rest.isEmpty) return (template: null, reason: 'the URL is empty');

  // `https://host/path`, also with the host in a variable.
  final scheme = rest.indexWhere((p) => p is Text && p.text.contains('://'));
  if (scheme >= 0 && scheme <= 1) {
    final after = (rest[scheme] as Text).text;
    rest = [
      Text(after.substring(after.indexOf('://') + 3)),
      ...rest.skip(scheme + 1),
    ];
    var found = false;
    while (rest.isNotEmpty && !found) {
      final head = rest.first;
      final slash = head is Text ? head.text.indexOf('/') : -1;
      if (slash >= 0) {
        rest[0] = Text((head as Text).text.substring(slash));
        found = true;
      } else {
        rest.removeAt(0);
      }
    }
    if (!found) rest = [Text('/')];
  } else if (rest.first is Hole) {
    // `$baseUrl/orders`: a leading value followed by a path is the base URL.
    final base = rest.first as Hole;
    final next = rest.length > 1 ? rest[1] : null;
    final isBase =
        next is Text &&
        (next.text.startsWith('/') || _baseName.hasMatch(base.name));
    if (!isBase) return (template: null, reason: unreadable);
    rest = rest.sublist(1);
  }

  final path = <Part>[];
  final query = <Part>[];
  var inQuery = false;
  for (final part in rest) {
    if (part is Text && !inQuery) {
      final text = part.text.split('#').first;
      final mark = text.indexOf('?');
      if (mark < 0) {
        path.add(Text(text));
      } else {
        path.add(Text(text.substring(0, mark)));
        query.add(Text(text.substring(mark + 1)));
        inQuery = true;
      }
    } else {
      (inQuery ? query : path).add(part);
    }
  }

  final pathParams = <Param>[];
  final buffer = StringBuffer();
  for (final part in path) {
    if (part is Text) {
      buffer.write(part.text);
    } else if (part is Hole) {
      buffer.write('{${part.name}}');
      pathParams.add(Param(part.name, part.schema));
    }
  }
  var text = buffer.toString();
  if (!text.startsWith('/')) text = '/$text';
  text = text.replaceAll(RegExp('/{2,}'), '/');

  final queryParams = _queryString(query);
  if (queryParams == null) {
    return (template: null, reason: 'a query parameter name is not constant');
  }
  return (
    template: (path: text, pathParams: pathParams, queryParams: queryParams),
    reason: null,
  );
}

/// Adjacent texts joined, empty ones dropped.
List<Part> _merged(List<Part> parts) {
  final merged = <Part>[];
  for (final part in parts) {
    if (part is Text) {
      if (part.text.isEmpty) continue;
      final last = merged.isEmpty ? null : merged.last;
      if (last is Text) {
        merged.last = Text(last.text + part.text);
        continue;
      }
    }
    merged.add(part);
  }
  return merged;
}

/// The parameters of a literal query string.
List<Param>? _queryString(List<Part> parts) {
  final entries = <List<Part>>[[]];
  for (final part in parts) {
    if (part is Text) {
      final pieces = part.text.split('&');
      for (var i = 0; i < pieces.length; i++) {
        if (i > 0) entries.add([]);
        if (pieces[i].isNotEmpty) entries.last.add(Text(pieces[i]));
      }
    } else {
      entries.last.add(part);
    }
  }
  final params = <Param>[];
  for (final entry in entries) {
    if (entry.isEmpty) continue;
    final first = entry.first;
    if (first is! Text) return null;
    final equals = first.text.indexOf('=');
    if (equals < 0 && entry.length > 1) return null;
    final name = equals < 0 ? first.text : first.text.substring(0, equals);
    final value = entry.length == 2 && first.text.endsWith('=')
        ? entry[1]
        : null;
    params.add(Param(name, value is Hole ? value.schema : const {}));
  }
  return params;
}
