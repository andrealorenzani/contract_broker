// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.apache.maven.plugin.MojoFailureException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class PublishMojoTest {
  private static final String BASE = "/services/billing/versions/1.0.0-SNAPSHOT/";

  @TempDir static Path directory;
  private static Path classes;

  private FakeBroker broker;
  private MavenFixture maven;

  @BeforeAll
  static void compile() throws Exception {
    classes = MavenFixture.billing().compile(directory);
    Files.writeString(
        directory.resolve("payments.yaml"),
        """
        swagger: "2.0"
        info: {title: pay, version: "1"}
        paths:
          /charges:
            post:
              responses:
                200: {description: ok}
        """);
    Files.writeString(directory.resolve("broken.yaml"), "nothing: here\n");
  }

  @BeforeEach
  void start() throws Exception {
    broker = new FakeBroker();
    maven = new MavenFixture(directory, classes);
  }

  @AfterEach
  void stop() {
    broker.close();
  }

  private PublishMojo goal() {
    return maven.goal(new PublishMojo(), broker.url());
  }

  // covers: REQ-004, REQ-009, REQ-010, REQ-011, REQ-013, REQ-032
  @Test
  void theDefinitionsAndTheExternalFilesArePublished() throws Exception {
    PublishMojo goal = goal();
    goal.externalSwaggers = Map.of("payments", "payments.yaml");
    goal.externalProviders = List.of("mail");
    goal.execute();
    assertEquals(
        List.of(
            "PUT /services/billing/registration",
            "PUT " + BASE + "endpoints",
            "PUT /services/billing/alias",
            "PUT " + BASE + "clients",
            "PUT " + BASE + "external/payments/swagger"),
        broker.lines());
    assertTrue(
        broker.requests.stream().allMatch(r -> r.authorization().equals("Bearer cbt_env")));
    assertTrue(broker.requests.get(0).json().isEmpty(), broker.requests.get(0).body());
    JsonNode endpoints = broker.requests.get(1).json();
    assertTrue(endpoints.path("paths").has("/invoices/{id}"), endpoints.toString());
    // No class names the service: the broker is told there is no alias.
    assertTrue(broker.requests.get(2).json().path("alias").isNull());
    assertTrue(broker.requests.get(2).json().has("alias"));
    JsonNode clients = broker.requests.get(3).json();
    assertEquals(1, clients.path("schemaVersion").asInt());
    assertEquals("1.0.0-SNAPSHOT", clients.path("version").asText());
    assertEquals("billing", clients.path("service").asText());
    for (JsonNode call : clients.path("calls")) {
      String provider = call.path("provider").asText();
      String source = call.path("providerSource").asText();
      switch (provider) {
        case "payments" -> assertEquals("external", source);
        case "mail" -> assertEquals("pom", source);
        case "orders", "ghost" -> assertEquals("annotation", source);
        default -> assertTrue(call.path("provider").isNull(), call.toString());
      }
    }
    assertEquals(1, clients.path("unresolved").size());
    JsonNode external = broker.requests.get(4).json();
    assertTrue(external.path("openapi").asText().startsWith("3."), external.toString());
    assertTrue(maven.log.text().contains("converted"), maven.log.text());
    assertFalse(maven.log.text().contains("cbt_env"));
  }

  // covers: REQ-031, REQ-072
  @Test
  void aRefusedRegistrationPublishesNothing() {
    broker.answer("PUT /services/billing/registration", 403, "{\"message\":\"not yours\"}");
    MojoFailureException refused =
        assertThrows(MojoFailureException.class, () -> goal().execute());
    assertTrue(refused.getMessage().contains("not yours"), refused.getMessage());
    assertEquals(List.of("PUT /services/billing/registration"), broker.lines());
  }

  // covers: REQ-053, REQ-054
  @Test
  void theAliasOfTheApplicationClassIsPublishedBeforeTheCalls(@TempDir Path other)
      throws Exception {
    Path compiled =
        MavenFixture.billing()
            .type(
                """
                @ContractServiceName("BillingEngine")
                public class BillingApplication {}
                """)
            .type(
                """
                public class ByAlias {
                  private final RestTemplate template = new RestTemplate();

                  @ContractProvider("BookingEngine")
                  public void book() { template.delete("https://booking/x"); }
                }
                """)
            .compile(other);
    maven = new MavenFixture(other, compiled);
    goal().execute();
    assertEquals(
        List.of(
            "PUT /services/billing/registration",
            "PUT " + BASE + "endpoints",
            "PUT /services/billing/alias",
            "PUT " + BASE + "clients"),
        broker.lines());
    assertEquals("BillingEngine", broker.requests.get(0).json().path("alias").asText());
    assertEquals("BillingEngine", broker.requests.get(2).json().path("alias").asText());
    // The name in the annotation is sent as written; the broker resolves it.
    assertTrue(broker.requests.get(3).body().contains("\"BookingEngine\""));

    broker.requests.clear();
    broker.answer("PUT /services/billing/alias", 409, "{\"message\":\"already taken\"}");
    MojoFailureException refused =
        assertThrows(MojoFailureException.class, () -> goal().execute());
    assertTrue(refused.getMessage().contains("already taken"), refused.getMessage());
    assertEquals(3, broker.requests.size(), "no calls are published");
  }

  // covers: REQ-068
  @Test
  void theSeverityOfEachProviderIsPublished(@TempDir Path other) throws Exception {
    Path compiled =
        MavenFixture.billing()
            .type(
                """
                public class Severe {
                  private final RestTemplate template = new RestTemplate();

                  @ContractProvider(value = "mail", severity = ContractProvider.Severity.CRITICAL)
                  public void send() { template.delete("https://mail/x"); }
                }
                """)
            .compile(other);
    maven = new MavenFixture(other, compiled);
    goal().execute();
    String clients = broker.requests.get(broker.requests.size() - 1).body();
    assertTrue(clients.contains("\"severity\":\"CRITICAL\""), clients);
  }

  // covers: REQ-009
  @Test
  void anUnreadableExternalFileFailsAndIsNotUploaded() {
    for (String file : List.of("broken.yaml", "missing.yaml")) {
      PublishMojo goal = goal();
      goal.externalSwaggers = Map.of("payments", file);
      MojoFailureException failure =
          assertThrows(MojoFailureException.class, goal::execute);
      assertTrue(failure.getMessage().contains("payments"), failure.getMessage());
    }
    assertTrue(broker.lines().stream().noneMatch(l -> l.contains("external")));
  }

  // covers: REQ-015, REQ-016
  @Test
  void onlyTheConfiguredBranchPublishes() throws Exception {
    PublishMojo goal = goal();
    goal.publish = false;
    goal.execute();
    goal.publish = true;
    goal.currentBranch = "feature";
    goal.execute();
    // No property and no .git directory above the project: nothing is published.
    goal.currentBranch = null;
    Files.createDirectories(directory.resolve(".git"));
    Files.writeString(directory.resolve(".git/HEAD"), "0123456789\n");
    goal.execute();
    assertEquals(List.of(), broker.requests);
    assertTrue(maven.log.text().contains("cannot be told"), maven.log.text());
    Files.writeString(directory.resolve(".git/HEAD"), "ref: refs/heads/release\n");
    goal.publishBranch = "release";
    goal.execute();
    assertEquals(4, broker.requests.size());
    Files.delete(directory.resolve(".git/HEAD"));
    Files.delete(directory.resolve(".git"));
  }

  // covers: REQ-004, REQ-023, REQ-024
  @Test
  void aMissingTokenARefusalAndAnUnreachableBrokerAreTold() throws Exception {
    PublishMojo anonymous = goal();
    anonymous.environmentVariables = name -> " ";
    assertThrows(MojoFailureException.class, anonymous::execute);
    broker.answer("PUT " + BASE + "endpoints", 401, "{\"message\":\"bad token\"}");
    MojoFailureException refused =
        assertThrows(MojoFailureException.class, () -> goal().execute());
    assertTrue(refused.getMessage().contains("401"), refused.getMessage());
    broker.answer("PUT " + BASE + "endpoints", 503, "");
    PublishMojo goal = goal();
    assertThrows(MojoFailureException.class, goal::execute);
    goal.unreachableBroker = "warn";
    goal.execute();
    assertTrue(maven.log.text().contains("not complete"), maven.log.text());
    goal.unreachableBroker = "ignore";
    goal.execute();
  }
}
