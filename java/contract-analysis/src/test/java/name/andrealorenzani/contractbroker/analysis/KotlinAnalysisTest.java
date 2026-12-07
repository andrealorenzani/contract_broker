// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** A Spring Boot service written in Kotlin, compiled from src/fixtures/kotlin by the build. */
class KotlinAnalysisTest {
  private static List<String> parameters(JsonNode operation) {
    List<String> found = new ArrayList<>();
    operation
        .path("parameters")
        .forEach(
            p ->
                found.add(
                    p.path("in").asText() + " " + p.path("name").asText()
                        + (p.path("required").asBoolean() ? " required" : "")));
    return found;
  }

  private static JsonNode response(JsonNode operation) {
    return operation.path("responses").path("200").path("content").path("application/json")
        .path("schema");
  }

  // covers: REQ-165
  @Test
  void suspendFunctionsDataClassesAndCompanionConstantsAreRead() throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            Path.of("target/kotlin-fixtures"), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals(List.of(), result.warnings());
    JsonNode paths = result.endpoints().path("paths");

    JsonNode one = paths.path("/books/{id}").path("get");
    assertEquals(
        List.of("path id required", "query lang"), parameters(one), result.endpoints().toString());
    assertEquals("#/components/schemas/Book", response(one).path("$ref").asText());

    JsonNode all = paths.path("/books").path("get");
    assertEquals("array", response(all).path("type").asText(), all.toString());
    assertEquals("#/components/schemas/Book", response(all).path("items").path("$ref").asText());

    JsonNode add = paths.path("/books").path("post");
    assertEquals("#/components/schemas/Book", response(add).path("$ref").asText());
    assertEquals(List.of(), parameters(add), add.toString());
    assertTrue(add.path("requestBody").path("required").asBoolean(), add.toString());

    JsonNode touch = paths.path("/books/touch").path("post");
    assertTrue(touch.path("responses").path("200").path("content").isMissingNode());
    assertEquals(List.of(), parameters(touch), touch.toString());

    JsonNode search = paths.path("/books/search").path("get");
    assertEquals(List.of("query query"), parameters(search), search.toString());
    assertEquals("array", response(search).path("type").asText());

    JsonNode book = result.endpoints().path("components").path("schemas").path("Book");
    JsonNode properties = book.path("properties");
    assertEquals("int64", properties.path("id").path("format").asText(), book.toString());
    assertEquals("string", properties.path("sub_title").path("type").asText(), book.toString());
    assertEquals("array", properties.path("tags").path("type").asText());
    assertFalse(properties.has("secret"), book.toString());
    assertFalse(properties.has("subtitle"), book.toString());

    assertEquals(
        List.of("GET /stock/{id} -> inventory"), AnalysisSupport.calls(result),
        result.clients().toString());
  }
}
