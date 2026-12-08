// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.camelproducer;

import name.andrealorenzani.contractbroker.ContractServiceName;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;

/**
 * The booking service, written with Apache Camel. Other services may call it "CamelBookingEngine":
 * a broker gives one name to one service, and the Spring Boot producer holds "BookingEngine".
 */
@ContractServiceName("CamelBookingEngine")
@SpringBootApplication
public class CamelProducerApplication {
  public static void main(String[] args) {
    SpringApplication.run(CamelProducerApplication.class, args);
  }
}
