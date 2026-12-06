// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Apache Camel 4 in a plain Java project: no Spring on the compile classpath. */
class CamelStandaloneTest {
  private static final String IMPORTS =
      """
      import name.andrealorenzani.contractbroker.ContractProvider;
      import org.apache.camel.builder.RouteBuilder;
      import org.apache.camel.model.rest.RestParamType;
      """;

  // covers: REQ-127
  @Test
  void aRouteBuilderWithoutSpringGivesCallsAndEndpoints(@TempDir Path directory) throws Exception {
    List<Path> libraries =
        FixtureProject.classpath().stream()
            .filter(p -> !p.getFileName().toString().toLowerCase().contains("spring"))
            .toList();
    assertTrue(libraries.stream().anyMatch(p -> p.toString().contains("camel-core-model")));
    FixtureProject project =
        new FixtureProject()
            .against(libraries, IMPORTS)
            .type(
                """
                @ContractProvider("inventory")
                public class StandaloneRoutes extends RouteBuilder {
                  @Override
                  public void configure() {
                    stock(); dynamic();
                    rest("/books").get("/{id}")
                        .param().name("id").type(RestParamType.path).dataType("integer").endParam()
                        .to("direct:get");
                  }

                  void stock() {
                    from("timer:t").to("http://inventory/stock/items?sku=1");
                  }

                  void dynamic() {
                    from("direct:d").toD("https://inventory:8443/stock");
                  }
                }
                """);
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(project.compile(directory), libraries, "billing", "1.0.0");
    assertEquals(List.of(), result.warnings());
    assertEquals("GET /stock/items?sku -> inventory", AnalysisSupport.describe(call(result, "stock")));
    assertEquals("camel", call(result, "stock").library());
    assertTrue(AnalysisSupport.describe(call(result, "dynamic")).endsWith(" /stock -> inventory"));
    JsonNode get = result.endpoints().path("paths").path("/books/{id}").path("get");
    assertFalse(get.isMissingNode(), result.endpoints().toString());
    assertEquals("integer", get.path("parameters").get(0).path("schema").path("type").asText());
  }
}
