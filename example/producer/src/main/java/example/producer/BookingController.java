// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.producer;

import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;

/** One endpoint, published as the contract of the service. */
@RestController
public class BookingController {
  /** A booking. */
  public record Booking(long id, String guest) {}

  @GetMapping("/bookings/{id}")
  public Booking booking(@PathVariable("id") long id) {
    return new Booking(id, "Ada");
  }
}
