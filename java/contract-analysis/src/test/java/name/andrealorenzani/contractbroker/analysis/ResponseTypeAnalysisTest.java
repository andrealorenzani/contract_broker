// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The response types of Apache HttpClient 5, camel-http and camel-ahc calls. */
class ResponseTypeAnalysisTest {
  private static final String HC5 =
      """
      import com.fasterxml.jackson.core.type.TypeReference;
      import com.fasterxml.jackson.databind.ObjectMapper;
      import java.io.*;
      import org.apache.hc.client5.http.classic.methods.HttpGet;
      import org.apache.hc.client5.http.impl.classic.BasicHttpClientResponseHandler;
      import org.apache.hc.client5.http.impl.classic.CloseableHttpClient;
      import org.apache.hc.client5.http.impl.classic.CloseableHttpResponse;
      import org.apache.hc.client5.http.impl.classic.HttpClients;
      import org.apache.hc.core5.http.ClassicHttpResponse;
      import org.apache.hc.core5.http.io.HttpClientResponseHandler;
      import org.apache.hc.core5.http.io.entity.EntityUtils;
      """;

  private static final String CAMEL =
      """
      import com.fasterxml.jackson.databind.ObjectMapper;
      import org.apache.camel.Exchange;
      import org.apache.camel.Processor;
      import org.apache.camel.ProducerTemplate;
      import org.apache.camel.builder.RouteBuilder;
      import org.apache.camel.model.dataformat.JsonLibrary;
      """;

  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .type("public record Order(long id, String state) {}")
            .type("public record Problem(String reason) {}")
            .type(
                HC5
                    + """
                    public class OrderReader implements HttpClientResponseHandler<Order> {
                      private final ObjectMapper mapper = new ObjectMapper();
                      public Order handleResponse(ClassicHttpResponse response) throws java.io.IOException {
                        return mapper.readValue(response.getEntity().getContent(), Order.class);
                      }
                    }
                    """)
            .type(
                HC5
                    + """
                    public class Orders {
                      private final CloseableHttpClient client = HttpClients.createDefault();
                      private final ObjectMapper mapper = new ObjectMapper();

                      public Order lambda() throws Exception {
                        return client.execute(new HttpGet("http://orders/lambda"), response ->
                            mapper.readValue(response.getEntity().getContent(), Order.class));
                      }
                      public Order reference() throws Exception {
                        return client.execute(new HttpGet("http://orders/reference"), this::parse);
                      }
                      private Order parse(ClassicHttpResponse response) throws IOException {
                        try (InputStreamReader in = new InputStreamReader(response.getEntity().getContent());
                            BufferedReader lines = new BufferedReader(in)) {
                          return mapper.readValue(lines, Order.class);
                        } catch (Exception e) {
                          throw new IOException(e);
                        }
                      }
                      public Order object() throws Exception {
                        return client.execute(new HttpGet("http://orders/object"), new OrderReader());
                      }
                      public Order text() throws Exception {
                        String body = client.execute(new HttpGet("http://orders/text"),
                            new BasicHttpClientResponseHandler());
                        return mapper.readValue(body, Order.class);
                      }
                      public List<Order> held() throws Exception {
                        try (CloseableHttpResponse response = client.execute(new HttpGet("http://orders/held"))) {
                          String body = EntityUtils.toString(response.getEntity());
                          return mapper.readValue(body, new TypeReference<List<Order>>() {});
                        }
                      }
                      public Order reader() throws Exception {
                        byte[] body = client.execute(new HttpGet("http://orders/reader"),
                            response -> EntityUtils.toByteArray(response.getEntity()));
                        return mapper.readerFor(Order.class).readValue(body);
                      }
                      public Object twoShapes(boolean failed) throws Exception {
                        return client.execute(new HttpGet("http://orders/two"), response -> {
                          String body = EntityUtils.toString(response.getEntity());
                          if (response.getCode() >= 400) {
                            return mapper.readValue(body, Problem.class);
                          }
                          return mapper.readValue(body, Order.class);
                        });
                      }
                      public Object unrelated(String other) throws Exception {
                        client.execute(new HttpGet("http://orders/unrelated"), response -> response.getCode());
                        return mapper.readValue(other, Order.class);
                      }
                    }
                    """)
            .type(
                CAMEL
                    + """
                    public class Routes extends RouteBuilder {
                      private final ObjectMapper mapper = new ObjectMapper();

                      @Override
                      public void configure() {
                        from("direct:a").to("http://orders/unmarshalled").to("log:seen")
                            .unmarshal().json(Order.class);
                        from("direct:b").to("ahc:http://orders/ahc").unmarshal().json(JsonLibrary.Jackson, Order.class);
                        from("direct:c").to("http://orders/processed").process(exchange ->
                            mapper.readValue(exchange.getMessage().getBody(String.class), Order.class));
                        from("direct:d").toD("http://orders/converted").process(exchange ->
                            exchange.getIn().getBody(Order.class));
                        from("direct:e").to("http://orders/replaced").setBody(constant("x"))
                            .unmarshal().json(Order.class);
                        from("direct:f").to("http://orders/forwarded").to("direct:other")
                            .unmarshal().json(Order.class);
                        from("direct:g").to("http://orders/split").split(body()).unmarshal().json(Order.class);
                      }
                    }
                    """)
            .type(
                CAMEL
                    + """
                    public class Templates {
                      private final ProducerTemplate template;
                      private final ObjectMapper mapper = new ObjectMapper();
                      public Templates(ProducerTemplate template) { this.template = template; }

                      public Order parsedText() throws Exception {
                        String body = template.requestBody("http://orders/template", null, String.class);
                        return mapper.readValue(body, Order.class);
                      }
                      public Order parsedAhc() throws Exception {
                        Object body = template.requestBody("ahc:http://orders/ahc-template", (Object) null);
                        return mapper.readValue((String) body, Order.class);
                      }
                      public Order exchange() {
                        Exchange answer = template.request("http://orders/exchange", e -> {});
                        return answer.getMessage().getBody(Order.class);
                      }
                    }
                    """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static Call at(String path) {
    List<Call> found =
        result.clients().calls().stream().filter(c -> c.path().equals(path)).toList();
    assertEquals(1, found.size(), path + ": " + result.clients().calls());
    return found.get(0);
  }

  private static void readsAnOrder(String path) {
    Call call = at(path);
    assertTrue(
        call.response() != null && call.response().path("properties").has("state"),
        path + ": " + call.response());
  }

  // covers: REQ-181
  @Test
  void theResponseHandlersOfHttpClientAreFollowed() {
    for (String path : List.of("/lambda", "/reference", "/object", "/text", "/reader")) {
      readsAnOrder(path);
    }
  }

  // covers: REQ-181
  @Test
  void aResponseHeldByTheCallerIsFollowed() {
    Call held = call(result, "held");
    assertEquals("array", held.response().path("type").asText());
    assertTrue(held.response().path("items").path("properties").has("state"));
  }

  // covers: REQ-181
  @Test
  void whatIsNotTheResponseOrHasTwoShapesIsNotRecorded() {
    assertNull(at("/two").response());
    assertNull(at("/unrelated").response());
  }

  // covers: REQ-181
  @Test
  void camelRoutesRecordWhatTheyUnmarshalOrConvert() {
    for (String path : List.of("/unmarshalled", "/ahc", "/processed", "/converted")) {
      readsAnOrder(path);
    }
    assertEquals("camel", at("/unmarshalled").library());
    assertEquals("camel-ahc", at("/ahc").library());
    for (String path : List.of("/replaced", "/forwarded", "/split")) {
      assertNull(at(path).response(), path);
    }
  }

  // covers: REQ-181
  @Test
  void theRepliesOfProducerTemplatesAreFollowed() {
    for (String path : List.of("/template", "/ahc-template", "/exchange")) {
      readsAnOrder(path);
    }
  }
}
