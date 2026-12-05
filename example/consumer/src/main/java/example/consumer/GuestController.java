// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.consumer;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.client.RestTemplate;

/** Reads a booking from the producer. */
@RestController
public class GuestController {
  /** The part of a booking that this service reads. */
  public record Booking(long id, String guest) {}

  private final RestTemplate bookings;
  private final String address;

  public GuestController(RestTemplate bookings, @Value("${booking.url}") String address) {
    this.bookings = bookings;
    this.address = address;
  }

  @GetMapping("/guests/{booking}")
  public String guest(@PathVariable("booking") long booking) {
    Booking found =
        bookings.getForObject(address + "/bookings/{id}", Booking.class, booking);
    return found == null ? "" : found.guest();
  }
}
