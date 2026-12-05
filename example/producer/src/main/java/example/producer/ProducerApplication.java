// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.producer;

import name.andrealorenzani.contractbroker.ContractServiceName;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;

/** The booking service. Other services may call it "BookingEngine". */
@ContractServiceName("BookingEngine")
@SpringBootApplication
public class ProducerApplication {
  public static void main(String[] args) {
    SpringApplication.run(ProducerApplication.class, args);
  }
}
