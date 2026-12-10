// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// Small helpers over the resolved syntax tree.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/element/element.dart';

/// The expression without parentheses, casts, `await` and `!`.
Expression bare(Expression expression) => switch (expression) {
  ParenthesizedExpression() => bare(expression.expression),
  AsExpression() => bare(expression.expression),
  AwaitExpression() => bare(expression.expression),
  PostfixExpression() when expression.operator.lexeme == '!' => bare(
    expression.operand,
  ),
  _ => expression,
};

/// The value of an argument, named or not.
Expression valueOf(Argument argument) => argument.argumentExpression;

/// The positional arguments.
List<Expression> positional(ArgumentList arguments) => [
  for (final argument in arguments.arguments)
    if (argument is! NamedArgument) valueOf(argument),
];

/// The value of a named argument.
Expression? named(ArgumentList arguments, String name) {
  for (final argument in arguments.arguments) {
    if (argument is NamedArgument && argument.name.lexeme == name) {
      return argument.argumentExpression;
    }
  }
  return null;
}

/// The variable an expression names: a local, a parameter, a field or a top-level one.
Element? variableOf(Expression expression) {
  final element = switch (expression) {
    SimpleIdentifier() => expression.element,
    PrefixedIdentifier() => expression.identifier.element,
    PropertyAccess() => expression.propertyName.element,
    _ => null,
  };
  return element is PropertyAccessorElement ? element.variable : element;
}

/// The initializers of the local variables declared under a node.
class LocalVariables extends RecursiveAstVisitor<void> {
  LocalVariables._();

  final Map<Element, Expression> _initializers = {};

  /// The variables of [root].
  static Map<Element, Expression> of(AstNode root) {
    final visitor = LocalVariables._();
    root.accept(visitor);
    return visitor._initializers;
  }

  @override
  void visitVariableDeclaration(VariableDeclaration node) {
    final element = node.declaredFragment?.element;
    final initializer = node.initializer;
    if (element != null && initializer != null) {
      _initializers[element] = initializer;
    }
    super.visitVariableDeclaration(node);
  }
}

/// The initializer of a local variable that is declared once and never assigned again.
Expression? localInitializer(Expression expression) {
  final element = variableOf(expression);
  if (element is! LocalVariableElement ||
      !(element.isFinal || element.isConst)) {
    return null;
  }
  final body = expression.thisOrAncestorOfType<FunctionBody>();
  return body == null ? null : LocalVariables.of(body)[element];
}

/// The expression a function returns, when its body is one expression or one `return`.
Expression? returnedExpression(FunctionBody body) {
  if (body is ExpressionFunctionBody) return body.expression;
  if (body is BlockFunctionBody) {
    final returns = [
      for (final statement in body.block.statements)
        if (statement is ReturnStatement) statement,
    ];
    if (returns.length == 1) return returns.single.expression;
  }
  return null;
}
