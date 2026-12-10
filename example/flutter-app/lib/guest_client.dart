// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:dio/dio.dart';

import 'booking.dart';

/// Reads the name of the guest of a booking with `package:dio`.
class GuestClient {
  GuestClient(this.dio);

  /// Its `baseUrl` is the address of the producer.
  final Dio dio;

  @ContractProvider('BookingEngine')
  Future<String> guestOf(int id) async {
    final response = await dio.get<Map<String, dynamic>>('/bookings/$id');
    return Booking.fromJson(response.data!).guest;
  }
}
