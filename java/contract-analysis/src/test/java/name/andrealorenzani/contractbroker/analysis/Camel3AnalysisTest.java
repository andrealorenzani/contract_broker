// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.describe;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.failure;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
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

/** Apache Camel 3 in a plain Java project, and the camel-ahc component. */
class Camel3AnalysisTest {
  private static final String IMPORTS =
      """
      import name.andrealorenzani.contractbroker.ContractProvider;
      import org.apache.camel.ProducerTemplate;
      import org.apache.camel.builder.RouteBuilder;
      import org.apache.camel.component.ahc.AhcComponent;
      """;

  private static List<Path> libraries() throws IOException {
    List<Path> libraries = new ArrayList<>();
    try (Stream<Path> files = Files.list(Path.of("target/camel3"))) {
      files.sorted().forEach(libraries::add);
    }
    FixtureProject.classpath().stream()
        .filter(p -> p.toString().contains("contract-annotations"))
        .forEach(libraries::add);
    return libraries;
  }

  // covers: REQ-162, REQ-163, REQ-161
  @Test
  void routesInJavaXmlAndYamlAndAhcEndpointsAreCalls(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .against(libraries(), IMPORTS)
            .resource(
                "routes.xml",
                """
                <routes xmlns="http://camel.apache.org/schema/spring">
                  <route id="xml"><from uri="timer:t"/><to uri="http://alone/xml"/></route>
                  <route id="xmlAhc"><from uri="timer:u"/><to uri="ahc:http://alone/xml-ahc"/></route>
                </routes>
                """)
            .resource(
                "routes.yaml",
                """
                - route:
                    id: yaml
                    from:
                      uri: timer:t
                      steps:
                        - to: http://alone/yaml
                """)
            .type(
                """
                @ContractProvider("inventory")
                public class Routes extends RouteBuilder {
                  @Override
                  public void configure() {
                    plain(); secure(); bare(); computed(System.getProperty("h"));
                    rest("/books").get("/{id}").to("direct:get");
                  }

                  void plain() {
                    from("timer:a").to("ahc:http://inventory/plain?bufferSize=1&sku=2");
                  }

                  void secure() {
                    from("timer:b")
                        .toD("ahc:https://inventory:8443/secure?clientConfig.maxRetry=1&httpMethod=PUT");
                  }

                  void bare() {
                    from("timer:c").to("ahc:inventory:8080/bare");
                  }

                  void computed(String host) {
                    from("timer:d").to("ahc:http://" + host);
                  }
                }
                """)
            .type(
                """
                public class Sender {
                  private ProducerTemplate template;
                  @ContractProvider("ledger")
                  public void post(String body) {
                    template.sendBody("ahc:http://ledger/entries", body);
                  }
                }
                """);
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(project.compile(directory), libraries(), "billing", "1.0.0");
    assertEquals(List.of(), result.warnings());
    assertEquals("GET /plain?sku -> inventory", describe(call(result, "plain")));
    assertEquals("camel-ahc", call(result, "plain").library());
    assertEquals("PUT /secure -> inventory", describe(call(result, "secure")));
    assertEquals("GET /bare -> inventory", describe(call(result, "bare")));
    assertEquals("camel-ahc", failure(result, "computed").library());
    assertEquals("POST /entries -> ledger", describe(call(result, "post")));
    assertEquals("camel-ahc", call(result, "post").library());
    assertEquals("camel", call(result, "xml").library());
    assertEquals("camel-ahc", call(result, "xmlAhc").library());
    assertEquals("GET /xml-ahc -> null", describe(call(result, "xmlAhc")));
    assertEquals("GET /yaml -> null", describe(call(result, "yaml")));
    assertFalse(result.endpoints().path("paths").path("/books/{id}").path("get").isMissingNode());
  }

  // covers: REQ-163
  @Test
  void theProviderOfAnAhcComponentBeanNamesItsCalls(@TempDir Path directory) throws Exception {
    List<Path> libraries = libraries();
    libraries.addAll(
        FixtureProject.classpath().stream()
            .filter(p -> p.toString().contains("spring-"))
            .toList());
    FixtureProject project =
        new FixtureProject()
            .against(libraries, IMPORTS + "import org.springframework.context.annotation.Bean;\n")
            .type(
                """
                public class Components {
                  @Bean
                  @ContractProvider("inventory")
                  public AhcComponent ahc() { return new AhcComponent(); }
                }
                """)
            .type(
                """
                public class Routes extends RouteBuilder {
                  @Override
                  public void configure() {
                    from("timer:a").to("ahc:http://somewhere/items");
                  }
                }
                """);
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(project.compile(directory), libraries, "billing", "1.0.0");
    assertTrue(
        AnalysisSupport.calls(result).contains("GET /items -> inventory"),
        result.clients().toString());
  }
}
