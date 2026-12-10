// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:http/http.dart' as http;

import 'models.dart';

const apiHost = 'https://shop.example.org';
const ordersPath = '/orders';

@ContractProvider('orders')
class OrdersClient {
  OrdersClient(this.client, this.baseUrl);

  final http.Client client;
  final String baseUrl;

  Future<Order> order(int id) async {
    final response = await client.get(Uri.parse('$baseUrl/orders/$id'));
    return Order.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
  }

  Future<List<Order>> search(String status, int page) async {
    final uri = Uri.parse(
      '$apiHost$ordersPath?status=$status&page=$page&all=true',
    );
    final response = await client.get(uri, headers: {'X-Client': 'app'});
    final decoded = jsonDecode(response.body) as List<dynamic>;
    return decoded
        .map((item) => Order.fromJson(item as Map<String, dynamic>))
        .toList();
  }

  Future<Receipt> create(NewOrder order, String trace) async {
    final response = await client.post(
      Uri.https('shop.example.org', 'orders', {'trace': trace}),
      headers: {'content-type': 'application/json'},
      body: jsonEncode(order.toJson()),
    );
    final data = jsonDecode(response.body) as Map<String, dynamic>;
    return Receipt.fromJson(data);
  }

  Future<void> update(String id, Receipt receipt) async {
    await client.put(
      Uri.parse(apiHost + ordersPath + '/' + id),
      body: jsonEncode(receipt),
    );
  }

  Future<void> note(String id) async {
    final body = {'text': 'seen', 'count': 1};
    await client.patch(
      Uri.parse('https://shop.example.org/orders/$id/note'),
      body: jsonEncode(body),
    );
  }

  Future<List<Line>> lines(int id) async {
    final text = await client.read(Uri.parse('$baseUrl/orders/$id/lines'));
    final data = jsonDecode(text) as Map<String, dynamic>;
    final items = data['items'] as List<dynamic>;
    final found = <Line>[];
    for (final item in items) {
      found.add(Line.fromJson(item as Map<String, dynamic>));
    }
    return found;
  }

  Future<bool> exists(int id) async {
    final response = await client.head(Uri.parse('$baseUrl/orders/$id'));
    return response.statusCode == 200;
  }

  Future<void> cancel(int id) async {
    final request = http.Request('DELETE', Uri.parse('$baseUrl/orders/$id'));
    await client.send(request);
  }

  @ContractProvider('billing')
  Future<List<Receipt>> receipts() async {
    final response = await http.get(Uri.parse('$apiHost/receipts'));
    return (jsonDecode(response.body)['receipts'] as List)
        .cast<Map<String, dynamic>>()
        .map(Receipt.fromJson)
        .toList();
  }
}
