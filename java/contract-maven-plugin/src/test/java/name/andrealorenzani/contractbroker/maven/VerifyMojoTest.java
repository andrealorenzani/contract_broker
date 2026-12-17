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
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class VerifyMojoTest {
  private static final String POST =
      "POST /services/billing/versions/1.0.0-SNAPSHOT/verifications";
  private static final String CONSUMERS = "GET /services/billing/consumers?environment=test";
  private static final String PAYMENTS =
      "GET /services/billing/versions/1.0.0-SNAPSHOT/external/payments/swagger";

  @TempDir static Path directory;
  private static Path classes;

  private FakeBroker broker;
  private MavenFixture maven;

  @BeforeAll
  static void compile() throws Exception {
    classes = MavenFixture.billing().compile(directory);
  }

  private static String definition(String consumer, String path, String field) {
    return """
        {"service":"%s","version":"7","source":"deployed","definition":{
         "schemaVersion":1,"service":"%s","version":"7","calls":[
          {"id":"a","library":"restclient","provider":"billing","providerSource":"annotation",
           "method":"GET","path":"%s","response":{"type":"object",
           "properties":{"%s":{"type":"integer"}}}},
          {"id":"b","method":"GET","path":"/other","provider":"someone-else"}]}}
        """
        .formatted(consumer, consumer, path, field);
  }

  private static String resolved(String service, String openApi) {
    return "{\"service\":\"" + service + "\",\"version\":\"3\",\"source\":\"latest\","
        + "\"definition\":" + openApi + "}";
  }

  private static final String ORDERS =
      """
      {"openapi":"3.0.3","paths":{"/orders/{orderId}":{"get":{
        "parameters":[{"name":"orderId","in":"path","required":true,
                       "schema":{"type":"integer","format":"int64"}}],
        "responses":{"200":{"content":{"application/json":{"schema":{"type":"object",
          "properties":{"id":{"type":"integer","format":"int64"},
                        "state":{"type":"string"}}}}}}}}}}}
      """;

  private static final String MAIL =
      "{\"openapi\":\"3.0.3\",\"paths\":{\"/queue\":{\"delete\":{\"responses\":{}}}}}";

  private static final String PAY =
      "{\"openapi\":\"3.0.3\",\"paths\":{\"/charges\":{\"post\":{\"responses\":"
          + "{\"200\":{\"content\":{\"text/plain\":{\"schema\":{\"type\":\"string\"}}}}}}}}}";

  @BeforeEach
  void start() throws Exception {
    broker = new FakeBroker();
    maven = new MavenFixture(directory, classes);
    broker.answer(
        CONSUMERS,
        200,
        "{\"consumers\":[" + definition("shop", "/invoices/{n}", "id") + ","
            + definition("audit", "/invoices/{n}", "removed") + "]}");
    broker.answer(
        "GET /services/orders/endpoints/resolve?environment=test", 200,
        resolved("orders", ORDERS));
    broker.answer(
        "GET /services/mail/endpoints/resolve?environment=test", 200, resolved("mail", MAIL));
    broker.answer(PAYMENTS, 200, PAY);
    broker.answer(POST, 201, "{\"id\":1}");
  }

  @AfterEach
  void stop() {
    broker.close();
  }

  private VerifyMojo goal() {
    return maven.goal(new VerifyMojo(), broker.url());
  }

  private JsonNode posted() {
    return broker.requests.stream()
        .filter(r -> r.method().equals("POST"))
        .findFirst()
        .orElseThrow()
        .json();
  }

  private static List<String> findings(JsonNode run) {
    List<String> lines = new ArrayList<>();
    run.path("findings")
        .forEach(
            f ->
                lines.add(
                    f.path("status").asText() + " " + f.path("check").asText() + " "
                        + f.path("consumer").asText() + " " + f.path("provider").asText() + " "
                        + f.path("counterpartVersion").asText()));
    return lines;
  }

  // covers: REQ-018, REQ-019, REQ-020, REQ-021, REQ-022, REQ-024, REQ-026, REQ-027, REQ-028, REQ-207
  @Test
  void bothDirectionsAreCheckedReportedAndFailTheBuild() {
    MojoFailureException failure =
        assertThrows(MojoFailureException.class, () -> goal().execute());
    assertTrue(failure.getMessage().contains("3 problem(s)"), maven.log.text());
    JsonNode run = posted();
    assertEquals("test", run.path("environment").asText());
    assertEquals("fail", run.path("outcome").asText());
    List<String> lines = findings(run);
    for (String expected :
        List.of(
            // Consumers of this build, at the version the broker chose.
            "pass broken_contract shop billing 7 (deployed)",
            "fail broken_contract audit billing 7 (deployed)",
            // Calls of this build: provider definition, external file.
            "pass broken_contract billing orders 3 (latest)",
            "pass broken_contract billing mail 3 (latest)",
            "pass broken_contract billing payments external file",
            "fail unannotated_call billing null null",
            "fail unresolved_call billing null null")) {
      assertTrue(lines.contains(expected), expected + " in " + lines);
    }
    assertEquals(8, lines.size(), lines.toString());
    // The provider nobody defines is a warning (REQ-207), not a failure.
    assertTrue(lines.stream().anyMatch(l -> l.startsWith("warn provider_not_defined billing ghost")));
    assertTrue(
        maven.log.text().contains("provider ghost is not defined"), maven.log.text());
    assertTrue(
        maven.log.text().contains("response.removed is read but the provider no longer has it"));
    assertEquals(
        "Bearer cbt_env",
        broker.requests.get(broker.requests.size() - 1).authorization());
    assertTrue(
        broker.requests.stream()
            .filter(r -> r.method().equals("GET"))
            .allMatch(r -> r.authorization() == null));
    assertFalse(maven.log.text().contains("cbt_env"));
  }

  // covers: REQ-072
  @Test
  void theServiceIsRegisteredBeforeAnythingElse() throws Exception {
    VerifyMojo goal = goal();
    assertThrows(MojoFailureException.class, goal::execute);
    assertEquals("PUT /services/billing/registration", broker.lines().get(0));
    broker.requests.clear();
    broker.answer("PUT /services/billing/registration", 403, "{\"message\":\"not yours\"}");
    MojoExecutionException refused =
        assertThrows(MojoExecutionException.class, () -> goal().execute());
    assertTrue(refused.getMessage().contains("not yours"), refused.getMessage());
    assertEquals(List.of("PUT /services/billing/registration"), broker.lines());
  }

  // covers: REQ-054
  @Test
  void aConsumerThatCallsByTheAliasIsChecked(@TempDir Path other) throws Exception {
    Path compiled =
        MavenFixture.billing()
            .type("@ContractServiceName(\"BillingEngine\")\npublic class BillingApplication {}")
            .compile(other);
    maven = new MavenFixture(other, compiled);
    broker.answer(
        CONSUMERS,
        200,
        "{\"consumers\":["
            + definition("audit", "/invoices/{n}", "removed")
                .replace("\"provider\":\"billing\"", "\"provider\":\"BillingEngine\"")
            + "]}");
    VerifyMojo goal = goal();
    assertThrows(MojoFailureException.class, goal::execute);
    List<String> lines = findings(posted());
    assertTrue(
        lines.contains("fail broken_contract audit billing 7 (deployed)"), lines.toString());
  }

  // covers: REQ-199
  @Test
  void aFieldAFlutterAppReadsThatTheServiceNoLongerHasFailsTheServiceBuild() throws Exception {
    // The client definition as the Dart command line publishes it.
    broker.answer(
        CONSUMERS,
        200,
        """
        {"consumers":[{"service":"shop_app","version":"1.4.0","source":"latest","definition":{
         "schemaVersion":1,"service":"shop_app","version":"1.4.0","unresolved":[],"calls":[
          {"id":"lib/api.dart#invoice:9","library":"dart-http","provider":"billing",
           "providerSource":"annotation","method":"GET","path":"/invoices/{n}",
           "pathParams":[{"name":"n","schema":{}}],"queryParams":[],"headers":[],
           "requestBody":null,
           "response":{"type":"object","properties":{"removed":{"type":"integer"}}},
           "location":{"className":"lib/api.dart:Api","method":"invoice","line":9}}]}}]}
        """);
    VerifyMojo goal = goal();
    // Only broken contracts may fail, so the failure is the app's.
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    assertThrows(MojoFailureException.class, goal::execute);
    List<String> lines = findings(posted());
    assertTrue(
        lines.contains("fail broken_contract shop_app billing 1.4.0 (latest)"), lines.toString());
    assertTrue(
        maven.log.text().contains("response.removed is read but the provider no longer has it"),
        maven.log.text());
    assertTrue(maven.log.text().contains("lib/api.dart:Api.invoice:9"), maven.log.text());
  }

  // covers: REQ-024
  @Test
  void eachModeLowersItsOwnCheck() throws Exception {
    VerifyMojo goal = goal();
    goal.brokenContract = "warn";
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "warn";
    goal.execute();
    JsonNode run = posted();
    assertEquals("warn", run.path("outcome").asText());
    List<String> lines = findings(run);
    assertTrue(lines.stream().noneMatch(l -> l.contains("unannotated")), lines.toString());
    assertTrue(lines.stream().anyMatch(l -> l.startsWith("warn unresolved_call")));
    assertTrue(lines.stream().anyMatch(l -> l.startsWith("warn broken_contract audit")));
  }

  // covers: REQ-018, REQ-019
  @Test
  void anExternalProviderWithoutAFileIsNotValidatedAndThePomCanDeclareOne() throws Exception {
    broker.answer(PAYMENTS, 404, "{}");
    broker.answer(CONSUMERS, 200, "{\"consumers\":[{\"service\":\"odd\",\"definition\":5}]}");
    VerifyMojo goal = goal();
    goal.externalProviders = List.of("ghost");
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    goal.brokenContract = "warn";
    goal.execute();
    List<String> lines = findings(posted());
    for (String undefined : List.of("ghost", "payments")) {
      assertTrue(
          lines.stream().anyMatch(l -> l.startsWith("warn provider_not_defined billing " + undefined)),
          lines.toString());
    }
    assertTrue(lines.stream().anyMatch(l -> l.startsWith("warn broken_contract odd")));
    assertTrue(maven.log.text().contains("provider payments is not defined"), maven.log.text());
    assertFalse(
        broker.lines().contains("GET /services/ghost/endpoints/resolve?environment=test"));
  }

  private static String swagger(String path) {
    return """
        swagger: "2.0"
        info: {title: pay, version: "1"}
        paths:
          %s:
            post:
              produces: [text/plain]
              responses:
                200: {description: ok, schema: {type: string}}
        """
        .formatted(path);
  }

  /** A goal where only the contract checks can fail the build. */
  private VerifyMojo withPaymentsFile(String file) {
    VerifyMojo goal = goal();
    goal.externalSwaggers = Map.of("payments", file);
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    return goal;
  }

  // covers: REQ-009, REQ-019
  @Test
  void theFileOfThePomValidatesTheCallsOfANeverPublishedBuild() throws Exception {
    Files.writeString(directory.resolve("pay.yaml"), swagger("/charges"));
    // The broker knows nothing of this version yet: no file, no consumers.
    broker.answer(PAYMENTS, 404, "{}");
    broker.answer(CONSUMERS, 200, "{\"consumers\":[]}");
    withPaymentsFile("pay.yaml").execute();
    assertTrue(
        findings(posted()).contains("pass broken_contract billing payments POM file"),
        maven.log.text());
    assertTrue(maven.log.text().contains("pay.yaml: Swagger 2.0 was converted"));
    assertFalse(broker.lines().contains(PAYMENTS));
  }

  // covers: REQ-009, REQ-019
  @Test
  void theFileOfThePomWinsOverTheOneOfTheBroker() throws Exception {
    // The broker's file would accept the call; the file of this build no longer has the path.
    Files.writeString(directory.resolve("moved.yaml"), swagger("/payments"));
    broker.answer(CONSUMERS, 200, "{\"consumers\":[]}");
    VerifyMojo goal = withPaymentsFile("moved.yaml");
    assertThrows(MojoFailureException.class, goal::execute);
    assertTrue(
        findings(posted()).contains("fail broken_contract billing payments POM file"),
        maven.log.text());
    assertTrue(maven.log.text().contains("no path /charges"), maven.log.text());
    assertFalse(broker.lines().contains(PAYMENTS));
  }

  // covers: REQ-019, REQ-024
  @Test
  void aFileOfThePomThatCannotBeUsedFollowsTheContractMode() throws Exception {
    Files.writeString(directory.resolve("bad.yaml"), "nothing: here\n");
    broker.answer(CONSUMERS, 200, "{\"consumers\":[]}");
    Map<String, String> reasons =
        Map.of(
            "bad.yaml", "bad.yaml is not usable: unknown format",
            "absent.yaml", "cannot read absent.yaml (NoSuchFileException)",
            " ", "no file path is written");
    for (var file : reasons.entrySet()) {
      broker.requests.clear();
      VerifyMojo goal = withPaymentsFile(file.getKey());
      assertThrows(MojoFailureException.class, goal::execute);
      assertTrue(maven.log.text().contains(file.getValue()), maven.log.text());
      assertTrue(
          findings(posted()).contains("fail broken_contract billing payments POM file"));
      // The stored file never replaces the declared one, and no local path leaves the machine.
      assertFalse(broker.lines().contains(PAYMENTS));
      assertFalse(posted().toString().contains(directory.toString()));
      broker.requests.clear();
      goal.brokenContract = "warn";
      goal.execute();
      assertTrue(
          findings(posted()).contains("warn broken_contract billing payments POM file"));
      broker.requests.clear();
      goal.brokenContract = "ignore";
      goal.execute();
      assertTrue(findings(posted()).stream().noneMatch(l -> l.contains("payments")));
    }
  }

  // covers: REQ-019, REQ-023
  @Test
  void theFileOfThePomIsCheckedWhenTheBrokerCannotBeReached() throws Exception {
    Files.writeString(directory.resolve("gone.yaml"), swagger("/payments"));
    broker.answer(CONSUMERS, 503, "");
    VerifyMojo goal = withPaymentsFile("gone.yaml");
    goal.unreachableBroker = "ignore";
    assertThrows(MojoFailureException.class, goal::execute);
    assertTrue(maven.log.text().contains("no path /charges"), maven.log.text());
  }

  // covers: REQ-023, REQ-024
  @Test
  void anUnreachableBrokerFailsUnlessTheModeSaysOtherwise() throws Exception {
    broker.answer(CONSUMERS, 503, "");
    MojoFailureException failure =
        assertThrows(
            MojoFailureException.class,
            () -> {
              VerifyMojo goal = goal();
              goal.unannotatedCall = "ignore";
              goal.unresolvedCall = "ignore";
              goal.execute();
            });
    assertTrue(failure.getMessage().contains("1 problem"), maven.log.text());
    assertTrue(maven.log.text().contains("unreachable_broker"));
    assertFalse(broker.lines().contains(POST));
    for (String mode : List.of("warn", "ignore")) {
      VerifyMojo goal = goal();
      goal.unannotatedCall = "ignore";
      goal.unresolvedCall = "ignore";
      goal.unreachableBroker = mode;
      goal.execute();
    }
  }

  // covers: REQ-023, REQ-026
  @Test
  void resultsThatCannotBeSentAreTold() throws Exception {
    broker.answer(POST, 503, "");
    VerifyMojo goal = goal();
    goal.brokenContract = "ignore";
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    assertThrows(MojoFailureException.class, goal::execute);
    goal.unreachableBroker = "warn";
    goal.execute();
    broker.answer(POST, 403, "{\"message\":\"not yours\"}");
    MojoExecutionException refused =
        assertThrows(MojoExecutionException.class, goal::execute);
    assertTrue(refused.getMessage().contains("403"), refused.getMessage());
    // Without a token the checks run and the results stay local.
    broker.requests.clear();
    goal.environmentVariables = name -> null;
    goal.execute();
    assertFalse(broker.lines().contains(POST));
    assertTrue(maven.log.text().contains("not sent"), maven.log.text());
  }

  // covers: REQ-015, REQ-021
  @Test
  void anEnvironmentIsRequired() {
    VerifyMojo goal = goal();
    goal.environment = " ";
    assertThrows(MojoFailureException.class, goal::execute);
    assertEquals(List.of(), broker.requests);
  }

  // covers: REQ-188, REQ-207
  @Test
  void aBuildThatCallsAProviderNobodyDeclaredPassesWithAWarning() throws Exception {
    VerifyMojo goal = goal();
    goal.brokenContract = "ignore";
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    // The retired option is ignored, whatever it says.
    goal.undeclaredProvider = "fail";
    goal.execute();
    String log = maven.log.text();
    assertTrue(log.contains("undeclaredProvider has no effect"), log);
    assertEquals(1, log.split("provider ghost is not defined", -1).length - 1, log);
    assertTrue(
        findings(posted()).stream().anyMatch(l -> l.startsWith("warn provider_not_defined")), log);
  }

  // covers: REQ-210
  @Test
  void aFieldFlaggedExpectedByThePreviousVersionMustStay() throws Exception {
    broker.answer(
        "GET /services/billing/endpoints/resolve?environment=test", 200,
        resolved(
            "billing",
            """
            {"openapi":"3.0.3","paths":{"/invoices/{id}":{"get":{"responses":{"200":{"content":
             {"application/json":{"schema":{"type":"object","properties":{
               "id":{"type":"integer"},"currency":{"type":"string","x-contract-expected":true}}}}}}}}}}}
            """));
    VerifyMojo goal = goal();
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    MojoFailureException failure = assertThrows(MojoFailureException.class, goal::execute);
    assertTrue(failure.getMessage().contains("problem(s)"), failure.getMessage());
    assertTrue(
        findings(posted()).stream().anyMatch(l -> l.startsWith("fail broken_contract billing billing")),
        findings(posted()).toString());
    assertTrue(
        maven.log.text().contains("response.currency is flagged EXPECTED"), maven.log.text());
  }

  // covers: REQ-188, REQ-019
  @Test
  void everyFileOfTheFolderValidatesTheCallsToItsProvider() throws Exception {
    Path folder = Files.createDirectories(directory.resolve("apis"));
    Files.writeString(folder.resolve("payments.yaml"), swagger("/charges"));
    Files.writeString(folder.resolve("orders.json"), ORDERS);
    Files.writeString(folder.resolve("mail.yml"), swagger("/moved"));
    Files.writeString(folder.resolve("notes.txt"), "not an API file");
    Files.writeString(folder.resolve("not a name.json"), "{}");
    broker.answer(CONSUMERS, 200, "{\"consumers\":[]}");
    VerifyMojo goal = goal();
    goal.externalSwaggerDirectory = "apis";
    goal.unannotatedCall = "ignore";
    goal.unresolvedCall = "ignore";
    assertThrows(MojoFailureException.class, goal::execute);
    List<String> lines = findings(posted());
    for (String expected :
        List.of(
            "pass broken_contract billing payments POM file",
            "pass broken_contract billing orders POM file",
            "fail broken_contract billing mail POM file")) {
      assertTrue(lines.contains(expected), expected + " in " + lines);
    }
    assertEquals(4, lines.size(), lines.toString());
    assertTrue(maven.log.text().contains("not a name.json is not named"), maven.log.text());
    assertTrue(maven.log.text().contains("provider ghost is not defined"));

    // A file declared one by one wins over the folder.
    Files.writeString(directory.resolve("moved.yaml"), swagger("/payments"));
    goal.externalSwaggers = Map.of("payments", "moved.yaml");
    broker.requests.clear();
    assertThrows(MojoFailureException.class, goal::execute);
    assertTrue(
        findings(posted()).contains("fail broken_contract billing payments POM file"),
        maven.log.text());
  }

  // covers: REQ-188
  @Test
  void aFolderThatLeavesTheProjectOrIsAmbiguousFailsTheGoal(@TempDir Path outside)
      throws Exception {
    Files.writeString(outside.resolve("secret.yaml"), swagger("/charges"));
    Path linked = Files.createDirectories(directory.resolve("linked"));
    Files.createSymbolicLink(linked.resolve("payments.yaml"), outside.resolve("secret.yaml"));
    Files.createSymbolicLink(directory.resolve("away"), outside);
    Path twice = Files.createDirectories(directory.resolve("twice"));
    Files.writeString(twice.resolve("payments.yaml"), swagger("/charges"));
    Files.writeString(twice.resolve("payments.json"), "{}");
    Map<String, String> reasons =
        Map.of(
            "..", "must be a folder inside the project",
            outside.toString(), "must be a folder inside the project",
            "absent", "is not a folder",
            "away", "leads out of the project",
            "linked", "leads out of the project",
            "twice", "more than one file for payments");
    for (var folder : reasons.entrySet()) {
      VerifyMojo goal = goal();
      goal.externalSwaggerDirectory = folder.getKey();
      MojoFailureException refused = assertThrows(MojoFailureException.class, goal::execute);
      assertTrue(refused.getMessage().contains(folder.getValue()), refused.getMessage());
    }
    assertTrue(broker.requests.isEmpty());
  }
}
