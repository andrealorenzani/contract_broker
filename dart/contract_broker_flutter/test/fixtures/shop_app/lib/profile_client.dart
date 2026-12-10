// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:dio/dio.dart';

import 'models.dart';

class ProfileClient {
  ProfileClient(this.dio);

  final Dio dio;

  @ContractProvider('profiles')
  Future<Buyer> profile(int userId) async {
    final response = await dio.get<Map<String, dynamic>>(
      '/users/${userId}/profile',
      queryParameters: {'full': true, 'version': 2},
      options: Options(headers: {'X-Tenant': 'shop'}),
    );
    return Buyer.fromJson(response.data!);
  }

  @ContractProvider('profiles')
  Future<void> save(Line favourite) async {
    await dio.post('users/favourite', data: favourite.toJson());
  }

  @ContractProvider('profiles')
  Future<void> forget(String userId) async {
    await dio.request('/users/$userId', options: Options(method: 'delete'));
  }

  @ContractProvider('profiles')
  Future<Buyer> byAddress(Uri address) async {
    final response = await dio.getUri(Uri.parse('/users/by/mail'));
    return Buyer.fromJson(response.data as Map<String, dynamic>);
  }
}
