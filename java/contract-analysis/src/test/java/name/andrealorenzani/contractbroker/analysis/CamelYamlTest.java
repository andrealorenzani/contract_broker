// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.describe;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.failure;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Apache Camel routes written in the YAML DSL. */
class CamelYamlTest {
  private static final String ROUTES =
      """
      - route:
          id: stock
          from:
            uri: timer:t
            steps:
              - to: "http://inventory/stock/items?sku=1&bridgeEndpoint=true"
      - route:
          id: post
          from:
            uri: direct:p
            steps:
              - setHeader:
                  name: CamelHttpMethod
                  constant: post
              - setHeader:
                  name: X-Trace
                  expression:
                    simple:
                      expression: t
              - toD:
                  uri: https://inventory:8443/stock
      - route:
          id: parameters
          from:
            uri: direct:q
            steps:
              - choice:
                  when:
                    - simple: "${header.a} == 1"
                      steps:
                        - to:
                            uri: http://inventory/chosen
                            parameters:
                              httpMethod: PUT
                              size: 2
      - from:
          uri: direct:b
          steps:
            - setBody:
                constant: x
            - to: "{{ledger.url}}/entries"
      - route:
          id: missing
          from:
            uri: direct:m
            steps:
              - to: "{{absent.url}}/x"
      - route:
          id: runtime
          from:
            uri: direct:r
            steps:
              - toD: "http://svc/${body}"
      - rest:
          path: /books
          get:
            - path: /{id}
              outType: fixture.Book
              param:
                - name: id
                  type: path
                  dataType: integer
              to: direct:get
          post:
            - type: fixture.Book
              to: direct:create
      """;

  private static FixtureProject project() {
    return new FixtureProject()
        .resource("application.properties", "ledger.url=http://ledger:9000/api\n")
        .resource("camel/routes.yaml", ROUTES)
        .resource("application.yml", "server:\n  port: 1\n")
        .resource("list.yaml", "- name: not\n- name: routes\n")
        .resource("broken.yml", "- from:\n    uri: [\n")
        .resource("huge.yaml", "- from:\n    uri: direct:x\n" + "#".repeat(1_100_000))
        .type("public record Book(Long id, String title) {}")
        .type(
            """
            @ContractProvider("inventory")
            public class Loader extends org.apache.camel.builder.RouteBuilder {
              static final String ROUTES = "classpath:camel/routes.yaml";
              @Override public void configure() {}
            }
            """);
  }

  // covers: REQ-161
  @Test
  void yamlRoutesAreReadAsXmlOnesAre(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project().compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals("GET /stock/items?sku -> inventory", describe(call(result, "stock")));
    assertEquals("camel/routes.yaml", call(result, "stock").location().className());
    assertTrue(call(result, "stock").location().line() > 1);
    assertEquals("camel", call(result, "stock").library());
    assertEquals("POST /stock -> inventory", describe(call(result, "post")));
    assertEquals(
        List.of("X-Trace"), call(result, "post").headers().stream().map(p -> p.name()).toList());
    assertEquals("PUT /chosen?size -> inventory", describe(call(result, "parameters")));
    assertEquals("POST /api/entries -> inventory", describe(call(result, "to")));
    assertTrue(failure(result, "missing").reason().contains("configuration key"));
    assertTrue(failure(result, "runtime").reason().contains("simple language"));
    JsonNode get = result.endpoints().path("paths").path("/books/{id}").path("get");
    assertFalse(get.isMissingNode(), result.endpoints().toString());
    assertEquals("integer", get.path("parameters").get(0).path("schema").path("type").asText());
    assertTrue(result.endpoints().path("paths").path("/books").has("post"));
    String warnings = String.join("\n", result.warnings());
    assertTrue(warnings.contains("broken.yml"), warnings);
    assertTrue(warnings.contains("skipped, too large: huge.yaml"), warnings);
    assertFalse(warnings.contains("list.yaml"), warnings);
  }
}
