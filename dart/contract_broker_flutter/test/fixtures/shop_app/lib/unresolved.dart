// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:dio/dio.dart';
import 'package:http/http.dart' as http;

import 'models.dart';

Future<void> anonymous(http.Client client) async {
  await client.get(Uri.parse('https://shop.example.org/anonymous'));
}

@ContractProvider('orders')
class Dynamic {
  Dynamic(this.client, this.dio);

  final http.Client client;
  final Dio dio;

  Future<void> remoteAddress(String address) async {
    await client.get(Uri.parse(address));
  }

  Future<void> givenUri(Uri uri) async {
    await client.get(uri);
  }

  Future<void> passedOn(http.BaseRequest request) async {
    await client.send(request);
  }

  Future<void> download() async {
    await dio.download('/files/report', '/tmp/report');
  }

  Future<void> anyMethod(String method) async {
    await dio.request('/orders', options: Options(method: method));
  }

  Future<void> openQuery(Map<String, dynamic> filters) async {
    await dio.get('/orders', queryParameters: filters);
  }

  Future<void> openHeaders(Map<String, String> headers) async {
    await client.delete(
      Uri.parse('https://shop.example.org/orders/1'),
      headers: headers,
    );
  }

  Future<void> openBody(Opaque value) async {
    await client.post(
      Uri.parse('https://shop.example.org/opaque'),
      body: jsonEncode(value),
    );
  }

  Future<String> rawText() async {
    final response = await client.get(
      Uri.parse('https://shop.example.org/text'),
    );
    return response.body;
  }

  Future<http.Response> handedBack() {
    return client.get(Uri.parse('https://shop.example.org/back'));
  }

  Future<Opaque> unreadable() async {
    final response = await client.get(
      Uri.parse('https://shop.example.org/all'),
    );
    return Opaque.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
  }
}
