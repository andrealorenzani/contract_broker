// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

import 'dart:convert';

import 'package:contract_broker_annotations/contract_broker_annotations.dart';
import 'package:http/http.dart' as http;

import 'booking.dart';

/// Reads a booking from the producer with `package:http`.
@ContractProvider('BookingEngine')
class BookingClient {
  BookingClient(this.client, this.baseUrl);

  final http.Client client;
  final String baseUrl;

  Future<Booking> booking(int id) async {
    final response = await client.get(Uri.parse('$baseUrl/bookings/$id'));
    if (response.statusCode != 200) {
      throw http.ClientException('HTTP ${response.statusCode}');
    }
    return Booking.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
  }
}
