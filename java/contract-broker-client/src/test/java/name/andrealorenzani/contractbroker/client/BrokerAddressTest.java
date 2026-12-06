// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

class BrokerAddressTest {
  // covers: REQ-015, REQ-145
  @Test
  void httpsGoesToAnyHostAndPlainHttpOnlyToThisMachineAt127_0_0_1() {
    for (String url :
        List.of(
            "https://broker.example.com",
            "https://10.0.0.5:8443/",
            "https://localhost:8443",
            "https://[::1]:8443",
            "HTTPS://Broker.Example.com")) {
      assertFalse(BrokerAddress.isPlainLoopback(BrokerAddress.parse(url)), url);
    }
    for (String url : List.of("http://127.0.0.1", "http://127.0.0.1:8080/", "HTTP://127.0.0.1:1")) {
      assertTrue(BrokerAddress.isPlainLoopback(BrokerAddress.parse(url)), url);
    }
    assertEquals("http://127.0.0.1:8080", BrokerAddress.parse("http://127.0.0.1:8080/").toString());
  }

  // covers: REQ-015, REQ-045, REQ-145
  @Test
  void everyOtherPlainUrlIsRefusedWithTheRule() {
    for (String url :
        List.of(
            "http://localhost:8080",
            "http://[::1]:80/",
            "http://127.0.0.2",
            "http://10.0.0.5",
            "http://broker",
            "http://broker.example.com",
            "HTTP://127.example.com",
            "http://0.0.0.0")) {
      IllegalArgumentException refused =
          assertThrows(IllegalArgumentException.class, () -> BrokerAddress.parse(url), url);
      assertTrue(refused.getMessage().contains("https://"), refused.getMessage());
      assertTrue(refused.getMessage().contains("127.0.0.1"), refused.getMessage());
    }
  }

  // covers: REQ-015
  @Test
  void malformedAddressesAreRefused() {
    for (String url :
        List.of(
            "ftp://localhost", "localhost:8080", "https://user:pw@host", "https://host?x=1",
            "https://host#f", "https://a b", "")) {
      assertThrows(IllegalArgumentException.class, () -> BrokerAddress.parse(url), url);
    }
    assertThrows(IllegalArgumentException.class, () -> BrokerAddress.parse(null));
    assertEquals(
        "https://broker.example.com", BrokerAddress.parse("https://broker.example.com/").toString());
  }
}
