// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The schemas of what a call sends and reads, from the types and the `toJson` and `fromJson` of
/// the classes of the app.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:analyzer/dart/element/type.dart';

import '../model.dart';
import 'ast.dart';
import 'index.dart';

/// Deeper structures are not read: a class may refer to itself.
const _maxDepth = 6;

/// The schema of a core type; empty for every other one.
Schema typeSchema(DartType? type) {
  if (type == null) return {};
  if (type.isDartCoreString) return {'type': 'string'};
  if (type.isDartCoreInt) return {'type': 'integer'};
  if (type.isDartCoreDouble || type.isDartCoreNum) return {'type': 'number'};
  if (type.isDartCoreBool) return {'type': 'boolean'};
  if (type.isDartCoreList || type.isDartCoreSet || type.isDartCoreIterable) {
    final items = type is InterfaceType && type.typeArguments.length == 1
        ? typeSchema(type.typeArguments.single)
        : <String, Object?>{};
    return {'type': 'array', 'items': items};
  }
  if (type.isDartCoreMap) return {'type': 'object'};
  return {};
}

/// The schema of a parameter or header value. A constant gives no type, and a value turned into
/// text keeps the type it had.
Schema valueSchema(Expression expression) {
  final value = bare(expression);
  if (value is Literal && value is! StringInterpolation) return {};
  if (value is StringInterpolation) {
    final inner = [
      for (final element in value.elements)
        if (element is InterpolationExpression) element.expression,
    ];
    final alone = value.elements.every(
      (e) => e is! InterpolationString || e.value.isEmpty,
    );
    return alone && inner.length == 1
        ? valueSchema(inner.single)
        : {'type': 'string'};
  }
  if (value is MethodInvocation &&
      value.methodName.name == 'toString' &&
      value.realTarget != null) {
    return valueSchema(value.realTarget!);
  }
  return typeSchema(value.staticType);
}

/// Reads the schemas of the classes of the app.
class Schemas {
  Schemas(this.index);

  final SourceIndex index;

  /// What a value becomes in a JSON body; null when it cannot be told.
  Schema? sent(Expression expression, [int depth = 0]) {
    if (depth > _maxDepth) return {};
    final value = bare(expression);
    if (value is SetOrMapLiteral) return _map(value, depth);
    if (value is ListLiteral) {
      final first = value.elements.whereType<Expression>().firstOrNull;
      return {
        'type': 'array',
        'items': first == null ? <String, Object?>{} : sent(first, depth + 1),
      };
    }
    if (value is MethodInvocation) {
      final name = value.methodName.name;
      final target = value.realTarget;
      if (name == 'toJson' && target != null) {
        return _ofType(target.staticType, depth);
      }
      // `lines.map((line) => line.toJson()).toList()` sends the list of the lines.
      if ((name == 'toList' || name == 'map') && target != null) {
        var root = bare(target);
        while (root is MethodInvocation && root.realTarget != null) {
          root = bare(root.realTarget!);
        }
        final type = root.staticType;
        if (type != null && type.isDartCoreList) return _ofType(type, depth);
      }
    }
    if (value is Literal) return {};
    final initializer = localInitializer(value);
    if (initializer != null && bare(initializer) is SetOrMapLiteral) {
      return sent(initializer, depth + 1);
    }
    return _ofType(value.staticType, depth);
  }

  Schema? _ofType(DartType? type, int depth) {
    if (type is InterfaceType) {
      if (type.isDartCoreList || type.isDartCoreSet) {
        final element = type.typeArguments.firstOrNull;
        return {
          'type': 'array',
          'items': _ofType(element, depth + 1) ?? <String, Object?>{},
        };
      }
      final declaration = index.classOf(type.element);
      if (declaration != null && type.element is! EnumElement) {
        return toJsonSchema(declaration, depth + 1);
      }
    }
    return typeSchema(type);
  }

  /// A map literal with constant keys.
  Schema? _map(SetOrMapLiteral literal, int depth) {
    final properties = <String, Object?>{};
    var readable = true;
    void add(CollectionElement element) {
      if (element is MapLiteralEntry) {
        final key = element.key;
        if (key is SimpleStringLiteral) {
          properties[key.value] =
              sent(element.value, depth + 1) ?? <String, Object?>{};
          return;
        }
      } else if (element is IfElement) {
        // Sent some of the time: the provider must accept it.
        add(element.thenElement);
        final otherwise = element.elseElement;
        if (otherwise != null) add(otherwise);
        return;
      }
      readable = false;
    }

    literal.elements.forEach(add);
    return readable ? {'type': 'object', 'properties': properties} : null;
  }

  /// The object the `toJson` of a class builds; null when its keys cannot be told.
  Schema? toJsonSchema(ClassDeclaration declaration, [int depth = 0]) {
    if (depth > _maxDepth) return {};
    final method = membersOf(declaration)
        .whereType<MethodDeclaration>()
        .where((m) => m.name.lexeme == 'toJson')
        .firstOrNull;
    if (method == null) return null;
    var returned = returnedExpression(method.body);
    // Generated code: `toJson() => _$OrderToJson(this)`.
    if (returned is MethodInvocation && returned.realTarget == null) {
      final function = index.functionOf(returned.methodName.element);
      returned = function == null
          ? null
          : returnedExpression(function.functionExpression.body);
    }
    if (returned == null) return null;
    final value = bare(returned);
    return value is SetOrMapLiteral ? _map(value, depth) : null;
  }

  /// The fields the `fromJson` of a class reads; null when none can be found.
  Schema? fromJsonSchema(ClassDeclaration declaration, [int depth = 0]) {
    if (depth > _maxDepth) return {};
    FormalParameterList? parameters;
    final nodes = <AstNode>[];
    for (final member in membersOf(declaration)) {
      if (member is ConstructorDeclaration &&
          member.name?.lexeme == 'fromJson') {
        parameters = member.parameters;
        nodes
          ..addAll(member.initializers)
          ..add(member.body);
        final redirect = member.body;
        // Generated code: `factory Order.fromJson(json) => _$OrderFromJson(json)`.
        final returned = returnedExpression(redirect);
        if (returned is MethodInvocation && returned.realTarget == null) {
          final function = index.functionOf(returned.methodName.element);
          if (function != null) {
            parameters = function.functionExpression.parameters;
            nodes
              ..clear()
              ..add(function.functionExpression.body);
          }
        }
      } else if (member is MethodDeclaration &&
          member.isStatic &&
          member.name.lexeme == 'fromJson') {
        parameters = member.parameters;
        nodes.add(member.body);
      }
    }
    final parameter =
        parameters?.parameters.firstOrNull?.declaredFragment?.element;
    if (parameter == null) return null;
    final reads = _Reads(this, parameter, depth);
    for (final node in nodes) {
      node.accept(reads);
    }
    return reads.properties.isEmpty
        ? null
        : {'type': 'object', 'properties': reads.properties};
  }

  /// The class a `fromJson` call builds, from `X.fromJson(...)` or the tear-off `X.fromJson`.
  ClassDeclaration? builtBy(AstNode node) {
    final Element? element = switch (node) {
      InstanceCreationExpression()
          when node.constructorName.name?.name == 'fromJson' =>
        node.constructorName.type.element,
      MethodInvocation() when node.methodName.name == 'fromJson' => _classNamed(
        node.realTarget,
      ),
      ConstructorReference()
          when node.constructorName.name?.name == 'fromJson' =>
        node.constructorName.type.element,
      PrefixedIdentifier() when node.identifier.name == 'fromJson' =>
        node.prefix.element,
      _ => null,
    };
    return index.classOf(element);
  }

  static Element? _classNamed(Expression? target) => switch (target) {
    SimpleIdentifier() => target.element,
    PrefixedIdentifier() => target.identifier.element,
    _ => null,
  };
}

/// The `json['key']` reads of a `fromJson` body.
class _Reads extends RecursiveAstVisitor<void> {
  _Reads(this.schemas, this.parameter, this.depth);

  final Schemas schemas;
  final Element parameter;
  final int depth;
  final Map<String, Object?> properties = {};

  @override
  void visitIndexExpression(IndexExpression node) {
    final target = node.target;
    final key = node.index;
    if (target != null &&
        variableOf(bare(target)) == parameter &&
        key is SimpleStringLiteral) {
      final found = _schemaOf(node);
      final known = properties[key.value];
      // The read that tells most wins.
      if (known is! Map || found.length > known.length) {
        properties[key.value] = found;
      }
    }
    super.visitIndexExpression(node);
  }

  /// What the code does with the value it reads.
  Schema _schemaOf(Expression read) {
    var node = read;
    Schema schema = {};
    while (true) {
      final parent = node.parent;
      if (parent is AsExpression) {
        final cast = typeSchema(parent.type.type);
        if (cast.isNotEmpty) schema = cast;
        node = parent;
      } else if (parent is ParenthesizedExpression ||
          parent is PostfixExpression) {
        node = parent as Expression;
      } else if (parent is BinaryExpression && parent.operator.lexeme == '??') {
        node = parent;
      } else if (parent is ArgumentList) {
        final nested = _nested(parent.parent);
        return nested ?? schema;
      } else if (parent is MethodInvocation && parent.realTarget == node) {
        if (parent.methodName.name == 'map') {
          final items = _firstBuilt(parent.argumentList);
          if (items != null) return {'type': 'array', 'items': items};
        }
        return schema;
      } else {
        return schema;
      }
    }
  }

  Schema? _nested(AstNode? invocation) {
    if (invocation == null) return null;
    final declaration = schemas.builtBy(invocation);
    return declaration == null
        ? null
        : schemas.fromJsonSchema(declaration, depth + 1);
  }

  Schema? _firstBuilt(AstNode node) {
    final finder = _Builds(schemas);
    node.accept(finder);
    final declaration = finder.found;
    return declaration == null
        ? null
        : schemas.fromJsonSchema(declaration, depth + 1);
  }
}

/// The first class built by a `fromJson` under a node.
class _Builds extends GeneralizingAstVisitor<void> {
  _Builds(this.schemas);

  final Schemas schemas;
  ClassDeclaration? found;

  @override
  void visitNode(AstNode node) {
    found ??= schemas.builtBy(node);
    if (found == null) super.visitNode(node);
  }
}
