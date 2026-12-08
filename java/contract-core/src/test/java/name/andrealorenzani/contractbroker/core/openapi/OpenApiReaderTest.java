// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.openapi;

import static java.nio.charset.StandardCharsets.UTF_8;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.dataformat.yaml.YAMLMapper;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.check.ContractValidator;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

// covers: REQ-009
class OpenApiReaderTest {
  private static final String SWAGGER_YAML =
      """
      swagger: "2.0"
      info: {title: pay, version: "1"}
      host: pay.example.com
      basePath: /v2
      schemes: [https]
      paths:
        /charges:
          post:
            consumes: [application/json]
            produces: [application/json]
            parameters:
              - {name: charge, in: body, required: true, schema: {$ref: '#/definitions/Charge'}}
              - {name: tags, in: query, type: array, items: {type: string}, collectionFormat: csv}
            responses:
              200: {description: ok, schema: {$ref: '#/definitions/Charge'}}
        /upload:
          post:
            consumes: [multipart/form-data]
            parameters:
              - {name: file, in: formData, type: file}
            responses:
              204: {description: ok}
      definitions:
        Charge:
          type: object
          properties:
            amount: {type: integer, format: int64}
      """;

  private static OpenApiReader.Result read(String text) throws ContractFormatException {
    return OpenApiReader.read(text.getBytes(UTF_8));
  }

  @Test
  void swagger2IsConvertedFromYamlAndFromJson() throws Exception {
    String json = Json.mapper().writeValueAsString(new YAMLMapper().readTree(SWAGGER_YAML));
    for (String file : List.of(SWAGGER_YAML, json)) {
      OpenApiReader.Result result = read(file);
      JsonNode document = result.document();
      assertTrue(document.path("openapi").asText().startsWith("3."), document.toString());
      assertFalse(document.has("swagger"));
      assertTrue(
          document.toString().contains("#/components/schemas/Charge"), document.toString());
      assertFalse(document.toString().contains("#/definitions/"));
      String warnings = String.join("\n", result.warnings());
      assertTrue(warnings.contains("types or names may differ"), warnings);
      assertTrue(warnings.contains("'file'"), warnings);
      assertTrue(warnings.contains("collectionFormat"), warnings);
      // The converted document validates calls, base path included.
      Call call =
          new Call(
              "c", "restclient", "pay", "external", "POST", "/v2/charges", null, null, null,
              Json.mapper().readTree("{\"type\":\"object\"}"),
              Json.mapper()
                  .readTree(
                      "{\"type\":\"object\",\"properties\":{\"amount\":{\"type\":\"integer\"}}}"),
              null);
      assertEquals(List.of(), ContractValidator.validate(call, document));
    }
  }

  @Test
  void openApi3IsKeptAsItIs() throws Exception {
    for (String version : List.of("3.0.3", "3.1.0")) {
      String yaml =
          "openapi: " + version + "\ninfo: {title: a, version: '1'}\npaths: {}\nx-own: kept\n";
      JsonNode expected = new YAMLMapper().readTree(yaml);
      assertEquals(expected, read(yaml).document());
      assertEquals(expected, read(expected.toString()).document());
    }
  }

  @Test
  void otherContentIsRefusedWithTheReason() {
    for (String bad :
        List.of(
            "", "just text", "[1, 2]", "{", "a: [", "{\"name\": 1}", "openapi: 2.0",
            "swagger: '1.2'", "swagger: '2.0'")) {
      ContractFormatException error =
          assertThrows(ContractFormatException.class, () -> read(bad), bad);
      assertFalse(error.getMessage().isEmpty());
    }
    assertThrows(
        ContractFormatException.class,
        () -> OpenApiReader.read(new byte[OpenApiReader.MAX_BYTES + 1]));
  }

  @Test
  void largeYamlWithinTheLimitIsReadAndNoObjectIsCreated() throws Exception {
    String large =
        "openapi: 3.0.3\ninfo: {title: a, version: '1'}\npaths: {}\nx-large: "
            + "a".repeat(4 * 1024 * 1024)
            + "\n";
    assertTrue(read(large).document().has("x-large"));
    OpenApiReader.Result tagged =
        read(
            "openapi: 3.0.3\ninfo: {title: a, version: '1'}\npaths: {}\n"
                + "x-tag: !!javax.script.ScriptEngineManager [x]\n");
    assertTrue(tagged.document().path("x-tag").isArray());
  }

  // The broker converts the files imported in the browser itself and checks the same fixtures.
  // covers: REQ-193
  @Test
  void theFixturesSharedWithTheBrokerAreWhatThisConverterWrites() throws Exception {
    Path folder = Path.of("..", "..", "tests", "fixtures", "swagger2");
    List<Path> sources;
    try (Stream<Path> files = Files.list(folder)) {
      sources = files.filter(f -> f.toString().contains(".swagger.")).sorted().toList();
    }
    assertFalse(sources.isEmpty());
    for (Path source : sources) {
      assertEquals(
          expected(source),
          OpenApiReader.read(Files.readAllBytes(source)).document(),
          source.toString());
    }
  }

  private static JsonNode expected(Path source) throws IOException {
    String name = source.getFileName().toString().replaceFirst("\\.swagger\\.[a-z]+$", "");
    return Json.mapper().readTree(Files.readAllBytes(source.resolveSibling(name + ".openapi.json")));
  }
}
