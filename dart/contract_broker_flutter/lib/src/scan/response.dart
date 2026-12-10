// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// What the code reads from the answer of a call: it follows the result to the `fromJson` that
/// decodes it.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/element/element.dart';

import '../model.dart';
import 'ast.dart';
import 'schemas.dart';

/// A step into a list.
const _item = '[]';

/// The fields read, or the reason they cannot be told.
typedef ResponseRead = ({Schema? schema, String? reason});

/// Reads what the code does with the answer of [call]. With [isBody] the result of the call is
/// the body itself, as `read` returns it.
ResponseRead readResponse(
  MethodInvocation call,
  Schemas schemas, {
  bool isBody = false,
}) {
  final body = call.thisOrAncestorOfType<FunctionBody>();
  if (body == null) return (schema: null, reason: null);
  final reader = _Reader(call, schemas, isBody);
  body.accept(reader);
  if (reader.schema != null) return (schema: reader.schema, reason: null);
  if (reader.unreadableClass != null) {
    return (
      schema: null,
      reason:
          'the fields read by ${reader.unreadableClass}.fromJson cannot be told',
    );
  }
  if (reader.returned || _isReturned(call)) {
    return (
      schema: null,
      reason: 'the response is returned to the caller: the fields read are not known',
    );
  }
  if (reader.bodyUsed) {
    return (
      schema: null,
      reason: 'the response is read without the fromJson of a class of the app',
    );
  }
  return (schema: null, reason: null);
}

bool _isReturned(Expression call) {
  var node = call.parent;
  while (node is AwaitExpression || node is ParenthesizedExpression) {
    node = node!.parent;
  }
  return node is ReturnStatement || node is ExpressionFunctionBody;
}

/// Walks the function in source order, keeping the variables that hold a part of the answer.
class _Reader extends GeneralizingAstVisitor<void> {
  _Reader(this.call, this.schemas, this.isBody);

  final MethodInvocation call;
  final Schemas schemas;
  final bool isBody;

  /// Where each variable comes from, as steps from the body of the answer.
  final Map<Element, List<String>> holders = {};
  Schema? schema;
  String? unreadableClass;
  bool bodyUsed = false;
  bool returned = false;

  /// The steps from the body to the value of an expression; null when it is not from the answer.
  List<String>? origin(Expression expression) {
    final value = bare(expression);
    if (identical(value, call)) return const [];
    if (value is SimpleIdentifier) return holders[variableOf(value)];
    if (value is PrefixedIdentifier) {
      return _property(value.prefix, value.identifier.name);
    }
    if (value is PropertyAccess) {
      return _property(value.realTarget, value.propertyName.name);
    }
    if (value is IndexExpression) {
      final target = value.target;
      final from = target == null ? null : origin(target);
      if (from == null) return null;
      final key = value.index;
      return [...from, key is SimpleStringLiteral ? key.value : _item];
    }
    if (value is MethodInvocation) {
      final name = value.methodName.name;
      final arguments = positional(value.argumentList);
      if ((name == 'jsonDecode' || name == 'decode' || name == 'from') &&
          arguments.isNotEmpty) {
        return origin(arguments.first);
      }
      final target = value.realTarget;
      if (target != null &&
          const ['cast', 'toList', 'where', 'map'].contains(name)) {
        return origin(target);
      }
    }
    if (value is InstanceCreationExpression) {
      final arguments = positional(value.argumentList);
      if (value.constructorName.name?.name == 'from' && arguments.isNotEmpty) {
        return origin(arguments.first);
      }
    }
    if (value is BinaryExpression && value.operator.lexeme == '??') {
      return origin(value.leftOperand);
    }
    return null;
  }

  List<String>? _property(Expression target, String name) {
    final from = origin(target);
    if (from == null) return null;
    if (const ['body', 'data', 'bodyBytes'].contains(name)) {
      bodyUsed = true;
      return from;
    }
    return null;
  }

  @override
  void visitVariableDeclaration(VariableDeclaration node) {
    final initializer = node.initializer;
    final element = node.declaredFragment?.element;
    if (initializer != null && element != null) {
      final from = origin(initializer);
      if (from != null) holders[element] = from;
      if (isBody && identical(bare(initializer), call)) bodyUsed = true;
    }
    super.visitVariableDeclaration(node);
  }

  @override
  void visitAssignmentExpression(AssignmentExpression node) {
    final left = node.leftHandSide;
    final from = origin(node.rightHandSide);
    if (from != null && left is SimpleIdentifier) {
      final element = node.writeElement;
      if (element != null) {
        holders[element is PropertyAccessorElement
                ? element.variable
                : element] =
            from;
      }
    }
    super.visitAssignmentExpression(node);
  }

  @override
  void visitForStatement(ForStatement node) {
    final parts = node.forLoopParts;
    if (parts is ForEachPartsWithDeclaration) {
      final from = origin(parts.iterable);
      final element = parts.loopVariable.declaredFragment?.element;
      if (from != null && element != null) holders[element] = [...from, _item];
    }
    super.visitForStatement(node);
  }

  @override
  void visitPrefixedIdentifier(PrefixedIdentifier node) {
    origin(node);
    super.visitPrefixedIdentifier(node);
  }

  @override
  void visitPropertyAccess(PropertyAccess node) {
    origin(node);
    super.visitPropertyAccess(node);
  }

  @override
  void visitReturnStatement(ReturnStatement node) {
    final value = node.expression;
    if (value != null && bare(value) is SimpleIdentifier) {
      final from = origin(value);
      if (from != null && from.isEmpty && !bodyUsed) returned = true;
    }
    super.visitReturnStatement(node);
  }

  @override
  void visitMethodInvocation(MethodInvocation node) {
    final target = node.realTarget;
    final name = node.methodName.name;
    if (target != null && (name == 'map' || name == 'forEach')) {
      final from = origin(target);
      final argument = positional(node.argumentList).firstOrNull;
      if (from != null && argument is FunctionExpression) {
        final element = argument
            .parameters
            ?.parameters
            .firstOrNull
            ?.declaredFragment
            ?.element;
        if (element != null) holders[element] = [...from, _item];
      } else if (from != null && argument != null) {
        // The tear-off: `.map(Order.fromJson)`.
        _decoded(argument, [...from, _item]);
      }
    }
    if (name == 'fromJson') _built(node, node.argumentList);
    super.visitMethodInvocation(node);
  }

  @override
  void visitInstanceCreationExpression(InstanceCreationExpression node) {
    if (node.constructorName.name?.name == 'fromJson') {
      _built(node, node.argumentList);
    }
    super.visitInstanceCreationExpression(node);
  }

  void _built(Expression node, ArgumentList arguments) {
    final argument = positional(arguments).firstOrNull;
    if (argument == null) return;
    final from = origin(argument) ?? (_holdsCall(argument) ? const [] : null);
    if (from != null) _decoded(node, from);
  }

  bool _holdsCall(AstNode node) =>
      call.offset >= node.offset && call.end <= node.end;

  /// A `fromJson` of the answer, [steps] below its body.
  void _decoded(AstNode node, List<String> steps) {
    final declaration = schemas.builtBy(node);
    if (declaration == null) return;
    var found = schemas.fromJsonSchema(declaration);
    if (found == null) {
      unreadableClass = declaration.namePart.typeName.lexeme;
      return;
    }
    for (final step in steps.reversed) {
      found = step == _item
          ? {'type': 'array', 'items': found}
          : {
              'type': 'object',
              'properties': {step: found},
            };
    }
    schema = schema == null ? found : _merge(schema!, found!);
  }
}

/// Both reads: the properties of objects and the items of arrays are joined.
Schema _merge(Schema one, Schema other) {
  final properties = one['properties'];
  final more = other['properties'];
  if (properties is Map<String, Object?> && more is Map<String, Object?>) {
    final joined = Map<String, Object?>.of(properties);
    for (final entry in more.entries) {
      final known = joined[entry.key];
      joined[entry.key] = known is Schema
          ? _merge(known, entry.value! as Schema)
          : entry.value;
    }
    return {...one, 'properties': joined};
  }
  final items = one['items'];
  final moreItems = other['items'];
  if (items is Schema && moreItems is Schema) {
    return {...one, 'items': _merge(items, moreItems)};
  }
  return one.length >= other.length ? one : other;
}
