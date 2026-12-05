// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.consumer;

import name.andrealorenzani.contractbroker.ContractProvider;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.context.annotation.Bean;
import org.springframework.web.client.RestTemplate;

/** A service that calls the booking service by its alias. */
@SpringBootApplication
public class ConsumerApplication {
  public static void main(String[] args) {
    SpringApplication.run(ConsumerApplication.class, args);
  }

  /** Every call made with this client goes to "BookingEngine". */
  @Bean
  @ContractProvider("BookingEngine")
  RestTemplate bookings() {
    return new RestTemplate();
  }
}
