// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.sun.net.httpserver.HttpServer;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.check.Status;
import name.andrealorenzani.contractbroker.core.check.VerificationRun;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class BrokerClientTest {
  private static final String TOKEN = "cbt_secret-token";

  private record Received(String method, String path, String authorization, String body) {}

  private final List<Received> received = new ArrayList<>();
  private HttpServer server;
  private int status = 200;
  private String answer = "{}";

  @BeforeEach
  void start() throws IOException {
    server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.createContext(
        "/",
        exchange -> {
          received.add(
              new Received(
                  exchange.getRequestMethod(),
                  exchange.getRequestURI().toString(),
                  exchange.getRequestHeaders().getFirst("Authorization"),
                  new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8)));
          byte[] bytes = answer.getBytes(StandardCharsets.UTF_8);
          exchange.getResponseHeaders().add("Location", "http://127.0.0.1:1/elsewhere");
          exchange.sendResponseHeaders(status, bytes.length == 0 ? -1 : bytes.length);
          exchange.getResponseBody().write(bytes);
          exchange.close();
        });
    server.start();
  }

  @AfterEach
  void stop() {
    server.stop(0);
  }

  private BrokerClient client(String token) {
    URI base =
        BrokerAddress.parse("http://127.0.0.1:" + server.getAddress().getPort() + "/broker/");
    return new BrokerClient(base, token, Duration.ofSeconds(5));
  }

  // covers: REQ-004, REQ-009, REQ-010, REQ-026
  @Test
  void writesSendTheTokenOnlyAsABearerHeader() throws Exception {
    status = 204;
    answer = "";
    JsonNode document = Json.mapper().readTree("{\"openapi\":\"3.0.3\"}");
    try (BrokerClient client = client(" " + TOKEN + " ")) {
      client.publishEndpoints("billing", "1.0.0-SNAPSHOT", document);
      client.publishClients(ClientDefinition.of("billing", "1", List.of(), List.of()));
      client.publishExternal("billing", "1", "pay me", document);
      client.postVerification(
          "billing", "1", new VerificationRun("test", Status.PASS, List.of()));
    }
    String base = "/broker/api/v1/services/billing/versions/";
    assertEquals(
        List.of(
            "PUT " + base + "1.0.0-SNAPSHOT/endpoints",
            "PUT " + base + "1/clients",
            "PUT " + base + "1/external/pay%20me/swagger",
            "POST " + base + "1/verifications"),
        received.stream().map(r -> r.method() + " " + r.path()).toList());
    for (Received request : received) {
      assertEquals("Bearer " + TOKEN, request.authorization());
      assertFalse(request.body().contains(TOKEN));
      assertFalse(request.path().contains(TOKEN));
    }
    assertEquals(document, Json.mapper().readTree(received.get(0).body()));
    assertEquals(
        "test", Json.mapper().readTree(received.get(3).body()).path("environment").asText());
  }

  // covers: REQ-019, REQ-020, REQ-021, REQ-022
  @Test
  void readsNeedNoTokenAndReturnTheChosenVersions() throws Exception {
    try (BrokerClient client = client(null)) {
      answer =
          "{\"service\":\"orders\",\"version\":\"2\",\"source\":\"deployed\","
              + "\"definition\":{\"openapi\":\"3.0.3\"}}";
      Resolved resolved = client.resolveEndpoints("orders", "pre prod").orElseThrow();
      assertEquals("2 (deployed)", resolved.describeVersion());
      assertEquals("3.0.3", resolved.definition().path("openapi").asText());
      answer = "{\"environment\":\"test\",\"consumers\":[" + answer + "]}";
      assertEquals("orders", client.consumers("billing", "test").get(0).service());
      answer = "{\"openapi\":\"3.0.3\"}";
      assertTrue(client.external("billing", "1", "pay").isPresent());
      status = 404;
      assertEquals(Optional.empty(), client.external("billing", "1", "pay"));
      assertEquals(Optional.empty(), client.resolveEndpoints("orders", "test"));
      assertThrows(BrokerException.class, () -> client.consumers("billing", "test"));
    }
    assertEquals(
        "/broker/api/v1/services/orders/endpoints/resolve?environment=pre+prod",
        received.get(0).path());
    assertEquals(
        "/broker/api/v1/services/billing/consumers?environment=test", received.get(1).path());
    assertEquals(
        "/broker/api/v1/services/billing/versions/1/external/pay/swagger",
        received.get(2).path());
    assertTrue(received.stream().allMatch(r -> r.authorization() == null));
  }

  // covers: REQ-004
  @Test
  void errorsAreReportedWithoutTheToken() throws Exception {
    try (BrokerClient client = client(TOKEN)) {
      status = 403;
      answer = "{\"error\":\"forbidden\",\"message\":\"not for " + TOKEN + "\"}";
      BrokerException refused =
          assertThrows(
              BrokerException.class,
              () -> client.publishEndpoints("a", "1", Json.mapper().createObjectNode()));
      assertEquals(403, refused.status());
      assertTrue(refused.getMessage().contains("not for <token>"), refused.getMessage());
      assertFalse(refused.getMessage().contains(TOKEN));
      // Redirects are not followed: the token never goes elsewhere.
      status = 302;
      answer = "moved";
      assertEquals(
          302,
          assertThrows(
                  BrokerException.class,
                  () -> client.publishEndpoints("a", "1", Json.mapper().createObjectNode()))
              .status());
      assertThrows(BrokerException.class, () -> client.external("a", "1", "p"));
      status = 200;
      assertThrows(BrokerException.class, () -> client.external("a", "1", "p"));
      assertThrows(BrokerException.class, () -> client.external("..", "1", "p"));
      assertThrows(BrokerException.class, () -> client.external("a", "", "p"));
    }
    try (BrokerClient client = client("  ")) {
      BrokerException missing =
          assertThrows(
              BrokerException.class,
              () -> client.publishEndpoints("a", "1", Json.mapper().createObjectNode()));
      assertTrue(missing.getMessage().contains("CONTRACTBROKER_TOKEN"));
    }
    try (BrokerClient client = client("bad\ntoken-value")) {
      BrokerException invalid =
          assertThrows(
              BrokerException.class,
              () -> client.publishEndpoints("a", "1", Json.mapper().createObjectNode()));
      assertFalse(invalid.getMessage().contains("token-value"), invalid.getMessage());
    }
  }

  // covers: REQ-023
  @Test
  void anUnreachableBrokerIsToldApart() throws Exception {
    for (int gateway : new int[] {502, 503, 504}) {
      status = gateway;
      try (BrokerClient client = client(TOKEN)) {
        assertThrows(UnreachableBrokerException.class, () -> client.consumers("a", "test"));
      }
    }
    int closed;
    try (ServerSocket socket = new ServerSocket(0)) {
      closed = socket.getLocalPort();
    }
    URI nobody = BrokerAddress.parse("http://localhost:" + closed);
    try (BrokerClient client = new BrokerClient(nobody, TOKEN, Duration.ofSeconds(5))) {
      UnreachableBrokerException error =
          assertThrows(
              UnreachableBrokerException.class, () -> client.consumers("a", "test"));
      assertTrue(error.getMessage().contains("cannot be reached"), error.getMessage());
      Thread.currentThread().interrupt();
      assertThrows(UnreachableBrokerException.class, () -> client.consumers("a", "test"));
      Thread.interrupted();
    }
  }

  // covers: REQ-015, REQ-045
  @Test
  void plainHttpIsAcceptedAndToldWhenItLeavesTheMachine() {
    for (String url :
        List.of(
            "https://broker.example.com", "http://localhost:8080", "http://127.0.0.1",
            "http://[::1]:80/")) {
      assertFalse(BrokerAddress.isPlainToAnotherMachine(BrokerAddress.parse(url)), url);
    }
    for (String url :
        List.of("http://broker.example.com", "HTTP://127.example.com", "http://10.0.0.1")) {
      assertTrue(BrokerAddress.isPlainToAnotherMachine(BrokerAddress.parse(url)), url);
    }
    for (String url :
        List.of(
            "ftp://localhost", "localhost:8080", "https://user:pw@host", "https://host?x=1",
            "https://host#f", "https://a b", "")) {
      assertThrows(IllegalArgumentException.class, () -> BrokerAddress.parse(url), url);
    }
    assertThrows(IllegalArgumentException.class, () -> BrokerAddress.parse(null));
    assertEquals(
        "http://broker.example.com",
        BrokerAddress.parse("http://broker.example.com/").toString());
  }

  // covers: REQ-072
  @Test
  void aRegistrationSendsTheAliasOnlyWhenThereIsOne() throws Exception {
    status = 201;
    try (BrokerClient client = client(TOKEN)) {
      client.register("billing", null);
      client.register("billing", "BillingEngine");
      status = 403;
      answer = "{\"message\":\"not yours\"}";
      BrokerException refused =
          assertThrows(BrokerException.class, () -> client.register("billing", null));
      assertTrue(refused.getMessage().contains("not yours"), refused.getMessage());
    }
    assertEquals(
        "PUT /broker/api/v1/services/billing/registration",
        received.get(0).method() + " " + received.get(0).path());
    assertEquals("{}", received.get(0).body());
    assertEquals("{\"alias\":\"BillingEngine\"}", received.get(1).body());
    assertEquals("Bearer " + TOKEN, received.get(0).authorization());
  }
}
