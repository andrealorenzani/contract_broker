// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

/// The part of a booking that this app reads.
class Booking {
  Booking({required this.id, required this.guest});

  factory Booking.fromJson(Map<String, dynamic> json) =>
      Booking(id: json['id'] as int, guest: json['guest'] as String);

  final int id;
  final String guest;
}
