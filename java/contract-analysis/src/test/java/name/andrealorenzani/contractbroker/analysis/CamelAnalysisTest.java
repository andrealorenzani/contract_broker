// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.failure;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.schema;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.nio.file.Path;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Apache Camel 4: the routes of a RouteBuilder, producer templates and the REST DSL. */
class CamelAnalysisTest {
  private static final String IMPORTS =
      """
      import org.apache.camel.CamelContext;
      import org.apache.camel.Exchange;
      import org.apache.camel.FluentProducerTemplate;
      import org.apache.camel.ProducerTemplate;
      import org.apache.camel.builder.RouteBuilder;
      import org.apache.camel.component.http.HttpComponent;
      import org.apache.camel.model.rest.RestParamType;
      """;

  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource(
                "application.properties",
                "ledger.url=http://ledger:9000/api\ncamel.rest.context-path=/camel\n")
            .type("public record Book(Long id, String title) {}")
            .type(
                IMPORTS
                    + """
                    @ContractProvider("class-level")
                    public class OrderRoutes extends RouteBuilder {
                      @Override
                      public void configure() {
                        plain(); postCall(); bodyCall(); annotated(); simpleCall(); runtime(); placeholder();
                        missing(); internal(); userinfo(); secret(); dynamicHeader(); computed("http://x/y");
                      }

                      void plain() {
                        from("timer:t").to("http://inventory/stock/items?sku=1&bridgeEndpoint=true");
                      }

                      void postCall() {
                        from("direct:p").setHeader(Exchange.HTTP_METHOD, constant("POST"))
                            .setHeader("X-Trace", simple("t")).to("https://inventory:8443/stock");
                      }

                      void bodyCall() {
                        from("direct:b").setBody(constant("x")).toD("http://inventory/body");
                      }

                      @ContractProvider("method-level")
                      void annotated() {
                        from("direct:m").to("http:other/m");
                      }

                      void simpleCall() {
                        from("direct:d").toD("${header.target}");
                      }

                      void runtime() {
                        from("direct:r").toD("http://svc/items/${header.id}/${body}");
                      }

                      void placeholder() {
                        from("direct:h").toD("{{ledger.url}}/entries/${header.entry}");
                      }

                      void missing() {
                        from("direct:k").to("{{absent.url}}/x");
                      }

                      void internal() {
                        from("direct:x").to("direct:y").to("file:out").to("seda:z");
                      }

                      void userinfo() {
                        from("direct:u").to("http://user:secret@auth/login?httpMethod=POST");
                      }

                      void secret() {
                        from("direct:s").setHeader("Authorization", constant("Bearer abc"))
                            .to("http://vault/open");
                      }

                      void dynamicHeader() {
                        from("direct:q").setHeader(Exchange.HTTP_PATH, simple("${header.p}"))
                            .to("http://paths/base");
                      }

                      void computed(String target) {
                        from("direct:c").to(target + "/z");
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public class Templates {
                      private final ProducerTemplate template;
                      private final FluentProducerTemplate fluent;

                      public Templates(ProducerTemplate template, FluentProducerTemplate fluent) {
                        this.template = template;
                        this.fluent = fluent;
                      }

                      @ContractProvider("shipping")
                      public void send(Book book) {
                        template.sendBody("https://shipping/parcels", book);
                      }

                      @ContractProvider("shipping")
                      public void ask() {
                        template.requestBody("https://shipping/parcels/1", null, Book.class);
                      }

                      @ContractProvider("shipping")
                      public void header() {
                        template.sendBodyAndHeader("http://shipping/h", "x", Exchange.HTTP_METHOD, "PUT");
                      }

                      @ContractProvider("shipping")
                      public void other() {
                        template.sendBody("jms:queue:a", "x");
                        template.sendBody("direct:b", "x");
                      }

                      @ContractProvider("shipping")
                      public void fluentCall(Book book) {
                        fluent.to("http://shipping/fluent").withBody(book).withHeader("X-F", "1").request(Book.class);
                      }

                      public void unnamed(String uri) {
                        template.sendBody(uri, "x");
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    @Configuration
                    public class Beans {
                      @Bean
                      @ContractProvider("component-level")
                      public HttpComponent http() {
                        return new HttpComponent();
                      }

                      @Bean
                      @ContractProvider("template-level")
                      public ProducerTemplate producer(CamelContext context) {
                        return context.createProducerTemplate();
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public class Defaults extends RouteBuilder {
                      @Override
                      public void configure() {
                        target();
                      }

                      void target() {
                        from("direct:z").to("http://default/target");
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public class UsesTemplate {
                      private final ProducerTemplate template;
                      public UsesTemplate(ProducerTemplate template) { this.template = template; }
                      public void viaBean() { template.sendBody("http://tmpl/x", "x"); }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public class BookRest extends RouteBuilder {
                      @Override
                      public void configure() {
                        rest("/books").consumes("application/json").produces("application/json")
                            .get("/{id}")
                                .param().name("id").type(RestParamType.path).dataType("integer").endParam()
                                .param().name("verbose").type(RestParamType.query).dataType("boolean").endParam()
                                .outType(Book.class).to("direct:get")
                            .post().type(Book.class)
                                .param().name("X-Tenant").type(RestParamType.header).required(true).endParam()
                                .to("direct:create")
                            .delete("/{id}").produces("text/plain").to("direct:delete");
                        bridge();
                      }

                      void bridge() {
                        rest().get("/ping").to("http://backend/ping");
                      }
                    }
                    """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  // covers: REQ-116, REQ-117
  @Test
  void httpEndpointsOfRoutesAreCalls() {
    assertEquals("GET /stock/items?sku -> class-level", line("plain"));
    assertEquals("camel", call(result, "plain").library());
    assertEquals("POST /stock -> class-level", line("postCall"));
    assertTrue(schema(call(result, "postCall").headers(), "X-Trace").contains("string"));
    assertEquals("POST /body -> class-level", line("bodyCall"));
    assertEquals("GET /api/entries/{entry} -> class-level", line("placeholder"));
    assertEquals("POST /login -> class-level", line("userinfo"));
    assertFalse(call(result, "userinfo").path().contains("secret"));
  }

  // covers: REQ-117
  @Test
  void otherSchemesAreNotCallsAndRuntimeUrisAreUnresolved() {
    assertTrue(
        result.clients().calls().stream().noneMatch(c -> c.location().method().equals("internal")));
    assertTrue(
        result.clients().unresolved().stream().noneMatch(c -> c.location().method().equals("internal")));
    assertTrue(failure(result, "simpleCall").reason().contains("simple language"));
    assertTrue(failure(result, "runtime").reason().contains("simple language"));
    assertTrue(failure(result, "missing").reason().contains("configuration key"));
    assertTrue(failure(result, "dynamicHeader").reason().contains("header"));
    assertTrue(failure(result, "unnamed").reason().contains("run time"));
  }

  // covers: REQ-117
  @Test
  void aConstantAuthorizationValueIsNotPublished() {
    Call secret = call(result, "secret");
    assertEquals("GET /open -> class-level", AnalysisSupport.describe(secret));
    assertFalse(secret.headers().toString().contains("Bearer"));
    assertFalse(secret.headers().toString().contains("abc"));
  }

  // covers: REQ-117, REQ-119
  @Test
  void producerTemplatesAreCalls() {
    assertEquals("POST /parcels -> shipping", line("send"));
    assertTrue(call(result, "send").requestBody().toString().contains("title"));
    Call ask = call(result, "ask");
    assertEquals("POST /parcels/1 -> shipping", AnalysisSupport.describe(ask));
    assertTrue(ask.response().path("properties").has("title"));
    assertEquals("PUT /h -> shipping", line("header"));
    assertEquals("POST /fluent -> shipping", line("fluentCall"));
    assertTrue(schema(call(result, "fluentCall").headers(), "X-F").contains("string"));
    assertNull(call(result, "send").response());
    assertEquals(
        0,
        result.clients().calls().stream().filter(c -> c.location().method().equals("other")).count());
  }

  // covers: REQ-119
  @Test
  void theNearestProviderWinsOnRoutesAndComponents() {
    assertEquals("GET /m -> method-level", line("annotated"));
    assertEquals("GET /target -> component-level", line("target"));
    assertEquals("GET /y/z -> class-level", line("computed"));
  }

  // covers: REQ-119
  @Test
  void aProducerTemplateBeanNamesItsProvider() {
    assertEquals("POST /x -> template-level", line("viaBean"));
  }

  // covers: REQ-116, REQ-118
  @Test
  void theRestDslIsTheEndpointDefinition() {
    JsonNode paths = result.endpoints().path("paths");
    JsonNode get = paths.path("/camel/books/{id}").path("get");
    assertTrue(get.path("operationId").asText().startsWith("rest.get"));
    assertEquals("integer", parameter(get, "id", "path").path("schema").path("type").asText());
    assertTrue(parameter(get, "id", "path").path("required").asBoolean());
    assertEquals("boolean", parameter(get, "verbose", "query").path("schema").path("type").asText());
    assertEquals(
        "#/components/schemas/Book",
        get.path("responses").path("200").path("content").path("application/json")
            .path("schema").path("$ref").asText());
    JsonNode post = paths.path("/camel/books").path("post");
    assertTrue(parameter(post, "X-Tenant", "header").path("required").asBoolean());
    assertEquals(
        "#/components/schemas/Book",
        post.path("requestBody").path("content").path("application/json").path("schema")
            .path("$ref").asText());
    JsonNode delete = paths.path("/camel/books/{id}").path("delete");
    assertFalse(delete.path("responses").path("200").has("content"));
    assertTrue(paths.path("/camel/ping").has("get"));
    assertTrue(result.endpoints().path("components").path("schemas").has("Book"));
  }

  private static JsonNode parameter(JsonNode operation, String name, String in) {
    for (JsonNode parameter : operation.path("parameters")) {
      if (parameter.path("name").asText().equals(name) && parameter.path("in").asText().equals(in)) {
        return parameter;
      }
    }
    return com.fasterxml.jackson.databind.node.MissingNode.getInstance();
  }

  // covers: REQ-118
  @Test
  void aRestRouteThatBridgesToHttpIsACall() {
    assertEquals("GET /ping -> component-level", line("bridge"));
  }
}
