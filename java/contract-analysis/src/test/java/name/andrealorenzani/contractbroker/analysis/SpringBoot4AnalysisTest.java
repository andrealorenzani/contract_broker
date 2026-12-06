// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SpringBoot4AnalysisTest {
  private static final String IMPORTS =
      """
      import com.fasterxml.jackson.annotation.*;
      import name.andrealorenzani.contractbroker.ContractProvider;
      import org.springframework.web.bind.annotation.*;
      import org.springframework.web.client.*;
      import tools.jackson.databind.PropertyNamingStrategies;
      import tools.jackson.databind.annotation.JsonNaming;
      """;

  /** Spring Boot 4, Jackson 3 and the annotations of this project. */
  private static List<Path> libraries() throws IOException {
    List<Path> jars = new ArrayList<>();
    try (Stream<Path> copied = Files.list(Path.of("target", "boot4"))) {
      copied.forEach(jars::add);
    }
    FixtureProject.classpath().stream()
        .filter(p -> p.toString().contains("contract-annotations"))
        .forEach(jars::add);
    return jars;
  }

  // covers: REQ-102
  @Test
  void aSpringBoot4ProjectWithJackson3IsReadAsBefore(@TempDir Path directory) throws Exception {
    List<Path> libraries = libraries();
    FixtureProject project =
        new FixtureProject()
            .against(libraries, IMPORTS)
            .type(
                """
                @JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy.class)
                public record Order(
                    long orderId, @JsonProperty("who") String customer, @JsonIgnore String secret) {}
                """)
            .type(
                """
                @RestController
                @RequestMapping("/orders")
                public class OrderController {
                  @GetMapping("/{id}")
                  public Order one(@PathVariable long id) { return null; }
                }
                """)
            .type(
                """
                @ContractProvider("stock")
                public class StockClient {
                  private final RestClient client = RestClient.create("http://stock");
                  public Order read(long id) {
                    return client.get().uri("/items/{id}", id).retrieve().body(Order.class);
                  }
                }
                """);
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project.compile(directory), libraries, "billing", "1.0.0");
    assertEquals(List.of(), result.warnings());
    assertEquals(List.of("GET /items/{id} -> stock"), AnalysisSupport.calls(result));
    String endpoints = result.endpoints().toString();
    assertTrue(endpoints.contains("/orders/{id}"), endpoints);
    assertTrue(endpoints.contains("order_id"), endpoints);
    assertTrue(endpoints.contains("who"), endpoints);
    assertTrue(!endpoints.contains("secret"), endpoints);
  }
}
