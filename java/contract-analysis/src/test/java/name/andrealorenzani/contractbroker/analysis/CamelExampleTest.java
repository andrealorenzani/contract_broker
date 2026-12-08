// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The Camel example of the repository, analysed as a user's build would. */
class CamelExampleTest {
  private static final Path EXAMPLE = Path.of("..", "..", "example");

  /** The example class without its package line: the fixture compiler adds its own. */
  private static String source(String project, String file) throws IOException {
    return Files.readString(EXAMPLE.resolve(project).resolve("src/main/java/example").resolve(file))
        .replaceFirst("(?m)^package .*;\\n", "");
  }

  private static String properties(String project) throws IOException {
    return Files.readString(EXAMPLE.resolve(project).resolve("src/main/resources/application.properties"));
  }

  // covers: REQ-122
  @Test
  void theCamelProducerExposesTheBookingAndTheConsumerCallsItByItsAlias(
      @TempDir Path producer, @TempDir Path consumer) throws Exception {
    ProjectAnalyzer.Result exposed =
        AnalysisSupport.analyse(
            new FixtureProject()
                .type(source("camel-producer", "camelproducer/BookingRoutes.java")),
            producer);
    JsonNode get = exposed.endpoints().path("paths").path("/bookings/{id}").path("get");
    assertEquals("integer", get.path("parameters").get(0).path("schema").path("type").asText());
    assertTrue(
        get.path("responses").path("200").path("content").path("application/json").has("schema"));

    ProjectAnalyzer.Result calling =
        AnalysisSupport.analyse(
            new FixtureProject()
                .resource("application.properties", properties("camel-consumer"))
                .type(source("camel-consumer", "camelconsumer/GuestRoutes.java")),
            consumer);
    List<Call> calls = calling.clients().calls();
    assertEquals(1, calls.size(), calls + " / " + calling.clients().unresolved());
    assertEquals("GET /bookings/{booking} -> CamelBookingEngine", AnalysisSupport.describe(calls.get(0)));
  }
}
