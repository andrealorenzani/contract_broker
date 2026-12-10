// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/element/element.dart';

/// The classes and functions declared in the app, found by their element.
class SourceIndex {
  final Map<String, ClassDeclaration> _classes = {};
  final Map<String, FunctionDeclaration> _functions = {};

  /// Adds the declarations of one file.
  void add(CompilationUnit unit) {
    for (final declaration in unit.declarations) {
      if (declaration is ClassDeclaration) {
        final key = _key(declaration.declaredFragment?.element);
        if (key != null) _classes[key] = declaration;
      } else if (declaration is FunctionDeclaration) {
        final key = _key(declaration.declaredFragment?.element);
        if (key != null) _functions[key] = declaration;
      }
    }
  }

  /// The declaration of a class of the app.
  ClassDeclaration? classOf(Element? element) => _classes[_key(element)];

  /// The declaration of a top-level function of the app.
  FunctionDeclaration? functionOf(Element? element) =>
      _functions[_key(element)];

  static String? _key(Element? element) {
    final name = element?.name;
    final library = element?.library?.uri;
    return name == null || library == null ? null : '$library#$name';
  }
}

/// The members of a class.
List<ClassMember> membersOf(ClassDeclaration declaration) {
  final body = declaration.body;
  return body is BlockClassBody ? body.members : const [];
}
