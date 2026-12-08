// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import java.util.stream.Stream;
import org.apache.maven.plugin.MojoFailureException;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.Arguments;
import org.junit.jupiter.params.provider.MethodSource;

/** A response field that a provider removes fails verify, whatever library reads it. */
class VerifyResponseFieldTest {
  private static final String ANSWER =
      "GET /services/orders/endpoints/resolve?environment=test";

  private static String route(String uri) {
    return """
        @ContractProvider("orders")
        public class OrderRoutes extends org.apache.camel.builder.RouteBuilder {
          @Override
          public void configure() {
            from("direct:order").toD("%s").unmarshal().json(Order.class);
          }
        }
        """
        .formatted(uri);
  }

  static Stream<Arguments> libraries() {
    return Stream.of(
        Arguments.of(
            "httpclient5",
            """
            public class OrderClient {
              private final org.apache.hc.client5.http.impl.classic.CloseableHttpClient client =
                  org.apache.hc.client5.http.impl.classic.HttpClients.createDefault();
              private final com.fasterxml.jackson.databind.ObjectMapper mapper =
                  new com.fasterxml.jackson.databind.ObjectMapper();

              @ContractProvider("orders")
              public Order order() throws Exception {
                return client.execute(
                    new org.apache.hc.client5.http.classic.methods.HttpGet("http://orders/orders/1"),
                    response -> mapper.readValue(response.getEntity().getContent(), Order.class));
              }
            }
            """),
        Arguments.of("camel-http", route("http://orders/orders/1")),
        Arguments.of("camel-ahc", route("ahc:http://orders/orders/1")));
  }

  private static String orders(String properties) {
    return "{\"service\":\"orders\",\"version\":\"3\",\"source\":\"latest\",\"definition\":"
        + "{\"openapi\":\"3.0.3\",\"paths\":{\"/orders/1\":{\"get\":{\"responses\":{\"200\":"
        + "{\"content\":{\"application/json\":{\"schema\":{\"type\":\"object\",\"properties\":{"
        + properties
        + "}}}}}}}}}}}";
  }

  // covers: REQ-181
  @ParameterizedTest(name = "{0}")
  @MethodSource("libraries")
  void aRemovedResponseFieldFailsTheBuild(
      String library, String source, @TempDir Path directory) throws Exception {
    Path classes =
        new FixtureProject()
            .type("public record Order(long id, String state) {}")
            .type(source)
            .compile(directory);
    MavenFixture maven = new MavenFixture(directory, classes);
    try (FakeBroker broker = new FakeBroker()) {
      broker.answer("GET /services/billing/consumers?environment=test", 200, "{\"consumers\":[]}");
      broker.answer("POST /services/billing/versions/1.0.0-SNAPSHOT/verifications", 201, "{}");
      String id = "\"id\":{\"type\":\"integer\",\"format\":\"int64\"}";
      broker.answer(ANSWER, 200, orders(id + ",\"state\":{\"type\":\"string\"}"));
      maven.goal(new VerifyMojo(), broker.url()).execute();

      broker.answer(ANSWER, 200, orders(id));
      VerifyMojo goal = maven.goal(new VerifyMojo(), broker.url());
      assertThrows(MojoFailureException.class, goal::execute);
      assertTrue(
          maven.log.text().contains("response.state is read but the provider no longer has it"),
          maven.log.text());
    }
  }
}
