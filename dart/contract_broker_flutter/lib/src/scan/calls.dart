// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The HTTP calls of one file: the methods of `package:http` and `package:dio`.
library;

import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:analyzer/dart/element/type.dart';

import '../model.dart';
import 'ast.dart';
import 'response.dart';
import 'schemas.dart';
import 'url.dart';

const _http = 'dart-http';
const _dio = 'dart-dio';
const _methods = {'get', 'post', 'put', 'patch', 'delete', 'head'};

/// Collects the calls of a file into [calls] and [unresolved].
class CallFinder extends RecursiveAstVisitor<void> {
  CallFinder(this.file, this.unit, this.schemas, this.calls, this.unresolved);

  /// The path of the file, relative to the project.
  final String file;
  final CompilationUnit unit;
  final Schemas schemas;
  final List<Call> calls;
  final List<Unresolved> unresolved;

  @override
  void visitMethodInvocation(MethodInvocation node) {
    final library = _libraryOf(node);
    if (library != null) _call(node, library);
    super.visitMethodInvocation(node);
  }

  /// The HTTP library a method call belongs to, told by the type of its receiver.
  String? _libraryOf(MethodInvocation node) {
    final target = node.realTarget;
    final type = target?.staticType;
    if (type is InterfaceType) {
      for (final candidate in [type, ...type.element.allSupertypes]) {
        final name = candidate.element.name;
        final uri = '${candidate.element.library.uri}';
        if (name == 'Client' && uri.startsWith('package:http/')) return _http;
        if (name == 'Dio' && uri.startsWith('package:dio/')) return _dio;
      }
      return null;
    }
    // The functions of `package:http/http.dart`, as in `http.get(uri)`.
    final element = node.methodName.element;
    return element is TopLevelFunctionElement &&
            '${element.library.uri}'.startsWith('package:http/')
        ? _http
        : null;
  }

  void _call(MethodInvocation node, String library) {
    var name = node.methodName.name;
    if (library == _dio && name.endsWith('Uri')) {
      name = name.substring(0, name.length - 3);
    }
    final isRead = library == _http && (name == 'read' || name == 'readBytes');
    final isSend = library == _http && name == 'send';
    final isRequest = library == _dio && name == 'request';
    final isOther = library == _dio && (name == 'fetch' || name == 'download');
    if (!(_methods.contains(name) ||
        isRead ||
        isSend ||
        isRequest ||
        isOther)) {
      return;
    }
    // A client that wraps another one passes requests on: they are read where they are made.
    if (isSend &&
        node.thisOrAncestorOfType<MethodDeclaration>()?.name.lexeme == 'send') {
      return;
    }
    final location = _location(node);
    final provider = _providerOf(node);
    void skip(String reason) =>
        unresolved.add(Unresolved(library, provider, reason, location));
    if (provider == null) return skip(Unresolved.noProvider);

    final arguments = positional(node.argumentList);
    String method;
    Expression? url;
    Expression? body = named(
      node.argumentList,
      library == _dio ? 'data' : 'body',
    );
    Expression? headers = named(node.argumentList, 'headers');
    var query = named(node.argumentList, 'queryParameters');
    final options = named(node.argumentList, 'options');
    if (isOther) {
      return skip('calls made with Dio.$name are not read');
    } else if (isSend) {
      final request = arguments.isEmpty
          ? null
          : _inlineRequest(arguments.first);
      if (request == null) {
        return skip('the request passed to send() is built elsewhere');
      }
      method = request.method;
      url = request.url;
    } else {
      method = isRead ? 'GET' : name.toUpperCase();
      url = arguments.firstOrNull;
    }
    if (options != null) {
      final value = bare(options);
      final arguments = switch (value) {
        InstanceCreationExpression() => value.argumentList,
        MethodInvocation() when value.methodName.name == 'Options' =>
          value.argumentList,
        _ => null,
      };
      if (arguments == null) {
        skip('the options of the call are not written in the call');
      } else {
        headers = named(arguments, 'headers');
        final other = named(arguments, 'method');
        if (isRequest && other != null) {
          final text = _constant(other);
          if (text != null) method = text.toUpperCase();
        }
      }
    }
    if (isRequest && method == 'REQUEST') {
      return skip('the method of Dio.request is not a constant');
    }
    if (url == null) return skip('the call has no URL');

    final List<Part> parts;
    if (url.staticType?.element?.name == 'Uri') {
      final uri = uriParts(url);
      if (uri == null) {
        return skip('the URL is only known when the app runs');
      }
      parts = uri.parts;
      query ??= uri.query;
    } else {
      parts = stringParts(url);
    }
    final read = template(parts);
    final path = read.template;
    if (path == null) return skip(read.reason!);

    final queryParams = [...path.queryParams];
    if (query != null) {
      final found = _entries(query);
      if (found == null) {
        skip('the query parameters are not a map with constant keys');
      } else {
        queryParams.addAll(found);
      }
    }
    var sentHeaders = const <Param>[];
    if (headers != null) {
      final found = _entries(headers);
      if (found == null) {
        skip('the headers are not a map with constant keys');
      } else {
        sentHeaders = found;
      }
    }
    Schema? requestBody;
    if (body != null && bare(body) is! NullLiteral) {
      requestBody = schemas.sent(_unencoded(body));
      if (requestBody == null) {
        skip('the fields of the request body cannot be told');
        requestBody = {};
      }
    }
    final response = method == 'HEAD'
        ? (schema: null, reason: null)
        : readResponse(node, schemas, isBody: isRead);
    if (response.reason != null) skip(response.reason!);

    var id = '$file#${location.method}:${location.line}';
    final same = calls.where((c) => c.id == id || c.id.startsWith('$id#'));
    if (same.isNotEmpty) id = '$id#${same.length + 1}';
    calls.add(
      Call(
        id: id,
        library: library,
        provider: provider,
        method: method,
        path: path.path,
        pathParams: path.pathParams,
        queryParams: queryParams,
        headers: sentHeaders,
        requestBody: requestBody,
        response: response.schema,
        location: location,
      ),
    );
  }

  /// `Request('GET', url)` written as the argument of `send`, or in the variable passed to it.
  ({String method, Expression url})? _inlineRequest(Expression argument) {
    var value = bare(argument);
    final initializer = localInitializer(value);
    if (initializer != null) value = bare(initializer);
    if (value is! InstanceCreationExpression) return null;
    final arguments = positional(value.argumentList);
    if (arguments.length != 2) return null;
    final method = _constant(arguments.first);
    return method == null
        ? null
        : (method: method.toUpperCase(), url: arguments[1]);
  }

  String? _constant(Expression expression) {
    final value = bare(expression);
    return value is SimpleStringLiteral ? value.value : constantString(value);
  }

  /// The body before it is encoded: `jsonEncode(order)` and `json.encode(order)`.
  Expression _unencoded(Expression body) {
    var value = bare(body);
    final initializer = localInitializer(value);
    if (initializer != null) value = bare(initializer);
    if (value is MethodInvocation &&
        (value.methodName.name == 'jsonEncode' ||
            value.methodName.name == 'encode')) {
      return positional(value.argumentList).firstOrNull ?? body;
    }
    return body;
  }

  /// The entries of a map with constant keys: query parameters or headers.
  List<Param>? _entries(Expression expression) {
    var value = bare(expression);
    final initializer = localInitializer(value);
    if (initializer != null) value = bare(initializer);
    if (value is NullLiteral) return [];
    if (value is! SetOrMapLiteral) return null;
    final params = <Param>[];
    var readable = true;
    void add(CollectionElement element) {
      if (element is MapLiteralEntry) {
        final key = _constant(element.key);
        if (key != null) {
          params.add(Param(key, valueSchema(element.value)));
          return;
        }
      } else if (element is IfElement) {
        add(element.thenElement);
        return;
      }
      readable = false;
    }

    value.elements.forEach(add);
    return readable ? params : null;
  }

  /// The name of the nearest `@ContractProvider` around a call.
  String? _providerOf(AstNode node) {
    for (AstNode? at = node; at != null; at = at.parent) {
      if (at is! AnnotatedNode) continue;
      for (final annotation in at.metadata) {
        final value = annotation.elementAnnotation?.computeConstantValue();
        final element = value?.type?.element;
        if (element?.name == 'ContractProvider' &&
            '${element?.library?.uri}'.startsWith(
              'package:contract_broker_annotations/',
            )) {
          final name = value?.getField('name')?.toStringValue();
          if (name != null && name.isNotEmpty) return name;
        }
      }
    }
    return null;
  }

  Location _location(MethodInvocation node) {
    String? method;
    String? type;
    for (AstNode? at = node.parent; at != null; at = at.parent) {
      if (at is MethodDeclaration) method ??= at.name.lexeme;
      if (at is FunctionDeclaration) method ??= at.name.lexeme;
      if (at is ConstructorDeclaration) method ??= at.name?.lexeme ?? 'new';
      if (at is ClassDeclaration) type ??= at.namePart.typeName.lexeme;
    }
    return Location(
      type == null ? file : '$file:$type',
      method ?? '<top level>',
      unit.lineInfo.getLocation(node.methodName.offset).lineNumber,
    );
  }
}
