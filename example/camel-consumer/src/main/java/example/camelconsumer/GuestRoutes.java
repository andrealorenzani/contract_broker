// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.camelconsumer;

import name.andrealorenzani.contractbroker.ContractProvider;
import org.apache.camel.builder.RouteBuilder;
import org.apache.camel.model.rest.RestParamType;
import org.springframework.stereotype.Component;

/** Reads a booking from the producer. Every HTTP call of these routes goes to "CamelBookingEngine". */
@Component
@ContractProvider("CamelBookingEngine")
public class GuestRoutes extends RouteBuilder {
  @Override
  public void configure() {
    restConfiguration().component("platform-http");
    rest("/guests")
        .get("/{booking}")
        .param().name("booking").type(RestParamType.path).dataType("integer").endParam()
        .to("direct:guest");
    from("direct:guest")
        .removeHeaders("CamelHttp*")
        .toD("{{booking.url}}/bookings/${header.booking}?bridgeEndpoint=true");
  }
}
