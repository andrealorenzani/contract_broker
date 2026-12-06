// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.camelproducer;

import org.apache.camel.builder.RouteBuilder;
import org.apache.camel.model.rest.RestParamType;
import org.springframework.stereotype.Component;

/** One REST endpoint, published as the contract of the service. */
@Component
public class BookingRoutes extends RouteBuilder {
  /** A booking. */
  public record Booking(long id, String guest) {}

  @Override
  public void configure() {
    restConfiguration().component("platform-http");
    rest("/bookings")
        .produces("application/json")
        .get("/{id}")
        .param().name("id").type(RestParamType.path).dataType("integer").endParam()
        .outType(Booking.class)
        .to("direct:booking");
    from("direct:booking")
        .setBody(simple("{\"id\": ${header.id}, \"guest\": \"Ada\"}"))
        .setHeader("Content-Type", constant("application/json"));
  }
}
