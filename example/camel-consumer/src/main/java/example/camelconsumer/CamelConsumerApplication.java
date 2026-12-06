// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package example.camelconsumer;

import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;

/** A Camel service that calls the booking service by its alias. */
@SpringBootApplication
public class CamelConsumerApplication {
  public static void main(String[] args) {
    SpringApplication.run(CamelConsumerApplication.class, args);
  }
}
