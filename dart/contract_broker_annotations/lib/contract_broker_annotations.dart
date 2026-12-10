// SPDX-License-Identifier: BSD-3-Clause
// Copyright (C) 2026 Andrea Lorenzani

/// The annotations that contract_broker reads in the source of a Dart or Flutter app.
///
/// They are constant metadata: the compiler drops them, and nothing here runs in the app.
library;

/// Names the service that the annotated API client, or call, talks to.
///
/// Put it on a class or on a method; the one nearest to a call wins.
///
/// ```dart
/// @ContractProvider('orders')
/// class OrdersClient {
///   Future<Order> order(String id) async { ... }
/// }
/// ```
final class ContractProvider {
  /// Names the provider by its service name, or its alias, in the broker.
  const ContractProvider(this.name);

  /// The service name, or alias, of the provider.
  final String name;
}
