// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.openapi.OpenApiReader;
import java.nio.file.Path;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

// covers: REQ-011
class EndpointExtractorTest {
  private static JsonNode document;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource("application.properties", "server.servlet.context-path=/billing\nbase=v1\n")
            .type(
                """
                public enum State { OPEN, @JsonProperty("done") CLOSED }
                """)
            .type(
                """
                public enum Code {
                  A;
                  @JsonValue public int number() { return 1; }
                }
                """)
            .type(
                """
                public class Base {
                  private Long id;
                  public Long getId() { return id; }
                }
                """)
            .type(
                """
                @JsonIgnoreProperties("hidden")
                public class Invoice extends Base {
                  @JsonProperty("total_amount") private BigDecimal total;
                  @NotNull private String customer;
                  private transient String cache;
                  private static String constant;
                  @JsonIgnore private String secret;
                  private String hidden;
                  private String internal;
                  private boolean isPaid;
                  public Map<String, Integer> labels;
                  public BigDecimal getTotal() { return total; }
                  public String getCustomer() { return customer; }
                  public String getSecret() { return secret; }
                  public String getHidden() { return hidden; }
                  public boolean isPaid() { return isPaid; }
                  public String getURL() { return null; }
                }
                """)
            .type(
                """
                public record Line(
                    @JsonProperty(required = true) String sku, int quantity,
                    @JsonProperty(access = JsonProperty.Access.READ_ONLY) UUID key,
                    LocalDate day, Instant at, byte[] data, String[] tags, State state, Code code,
                    Optional<Double> discount, Object anything, Line next,
                    com.fasterxml.jackson.databind.JsonNode raw, char letter, List<?> others) {}
                """)
            .type(
                """
                public record Page<T>(List<T> items, long total) {}
                """)
            .type(
                """
                public class Plain { private String name; private int size; }
                """)
            .type(
                """
                public record Filter(String name, Integer limit, Line line) {}
                """)
            .type(
                """
                public interface InvoiceApi {
                  @GetMapping("/{id}")
                  Invoice get(@PathVariable("id") long id,
                      @RequestParam(value = "expand", required = false) String expand,
                      @RequestHeader("X-Tenant") String tenant);
                }
                """)
            .type(
                """
                @RestController
                @RequestMapping("/${base}/invoices")
                public class InvoiceController implements InvoiceApi {
                  public Invoice get(long id, String expand, String tenant) { return null; }

                  @PostMapping
                  @ResponseStatus(HttpStatus.CREATED)
                  public ResponseEntity<Invoice> create(@RequestBody @NotNull Invoice invoice) {
                    return null;
                  }

                  @PutMapping({"/{id:[0-9]+}/lines", "/{id}/rows"})
                  public void lines(@PathVariable Long id, @RequestBody(required = false) List<Line> lines) {}

                  @GetMapping
                  public Page<Line> search(@RequestParam int page,
                      @RequestParam(defaultValue = "10") int size,
                      @RequestParam Optional<String> q, @RequestParam Map<String, String> others,
                      @RequestHeader Map<String, String> headers, boolean flag, Filter filter,
                      @CookieValue("c") String cookie, Locale locale) { return null; }

                  @DeleteMapping("/{id}")
                  @ResponseStatus(code = HttpStatus.NO_CONTENT)
                  public Mono<Void> delete(@PathVariable("id") UUID key, @ModelAttribute Filter filter) {
                    return null;
                  }

                  @RequestMapping("/any")
                  public Flux<Plain> any() { return null; }

                  @PatchMapping("/upload")
                  public String upload(@RequestParam("file") org.springframework.web.multipart.MultipartFile file,
                      @RequestPart(value = "note", required = false) String note) { return null; }

                  public void notMapped() {}
                }
                """)
            .type(
                """
                @Controller
                public class ViewController {
                  @GetMapping("/view") public String view() { return "view"; }
                  @GetMapping("/data") @ResponseBody public String data() { return ""; }
                  @GetMapping("/entity") public ResponseEntity<String> entity() { return null; }
                }
                """);
    ProjectAnalyzer.Result result = AnalysisSupport.analyse(project, directory);
    document = result.endpoints();
  }

  private static JsonNode operation(String path, String method) {
    JsonNode found = document.path("paths").path(path).path(method);
    assertTrue(found.isObject(), method + " " + path + " in " + document.path("paths"));
    return found;
  }

  private static JsonNode parameter(JsonNode operation, String name) {
    for (JsonNode parameter : operation.path("parameters")) {
      if (parameter.path("name").asText().equals(name)) {
        return parameter;
      }
    }
    throw new AssertionError("no parameter " + name + " in " + operation);
  }

  private static JsonNode json(String text) {
    try {
      return Json.mapper().readTree(text.replace('\'', '"'));
    } catch (Exception e) {
      throw new AssertionError(e);
    }
  }

  @Test
  void theDocumentIsAValidOpenApi() throws Exception {
    assertEquals("3.0.3", document.path("openapi").asText());
    assertEquals("billing", document.path("info").path("title").asText());
    assertEquals(
        java.util.List.of(),
        OpenApiReader.read(Json.mapper().writeValueAsBytes(document)).warnings().stream()
            .filter(w -> w.contains("operationId"))
            .toList());
  }

  @Test
  void inheritedMappingsAndParametersAreRead() {
    JsonNode get = operation("/billing/v1/invoices/{id}", "get");
    assertEquals(
        json("{'type':'integer','format':'int64'}"), parameter(get, "id").path("schema"));
    assertEquals(false, parameter(get, "expand").path("required").asBoolean());
    assertEquals("header", parameter(get, "X-Tenant").path("in").asText());
    assertTrue(parameter(get, "X-Tenant").path("required").asBoolean());
    assertEquals(
        "#/components/schemas/Invoice",
        get.at("/responses/200/content/application~1json/schema/$ref").asText());
  }

  @Test
  void jacksonNamesAndTypesDescribeTheBodies() {
    JsonNode invoice = document.at("/components/schemas/Invoice");
    JsonNode properties = invoice.path("properties");
    assertEquals(
        java.util.Set.of("id", "total_amount", "customer", "paid", "labels", "url"),
        properties.properties().stream()
            .map(java.util.Map.Entry::getKey)
            .collect(java.util.stream.Collectors.toSet()));
    assertEquals(json("['customer']"), invoice.path("required"));
    assertEquals(
        json("{'type':'object','additionalProperties':{'type':'integer','format':'int32'}}"),
        properties.path("labels"));
    JsonNode line = document.at("/components/schemas/Line");
    assertEquals(json("['sku']"), line.path("required"));
    JsonNode fields = line.path("properties");
    assertEquals(json("{'type':'integer','format':'int32'}"), fields.path("quantity"));
    assertTrue(fields.path("key").path("readOnly").asBoolean());
    assertEquals("date", fields.path("day").path("format").asText());
    assertEquals("date-time", fields.path("at").path("format").asText());
    assertEquals("binary", fields.path("data").path("format").asText());
    assertEquals("string", fields.path("tags").path("items").path("type").asText());
    assertEquals(json("['OPEN','done']"), fields.path("state").path("enum"));
    assertEquals("integer", fields.path("code").path("type").asText());
    assertEquals("number", fields.path("discount").path("type").asText());
    assertEquals(json("{}"), fields.path("anything"));
    assertEquals("#/components/schemas/Line", fields.path("next").path("$ref").asText());
    assertEquals(json("{}"), fields.path("raw"));
    assertEquals("string", fields.path("letter").path("type").asText());
    assertEquals("array", fields.path("others").path("type").asText());
    assertTrue(document.at("/components/schemas/Plain/properties/size").isObject());
  }

  @Test
  void requestBodiesStatusAndWrappersAreRead() {
    JsonNode create = operation("/billing/v1/invoices", "post");
    assertTrue(create.path("requestBody").path("required").asBoolean());
    assertTrue(create.path("responses").has("201"));
    for (String path : new String[] {"/{id}/lines", "/{id}/rows"}) {
      JsonNode lines = operation("/billing/v1/invoices" + path, "put");
      assertEquals(false, lines.path("requestBody").path("required").asBoolean());
      assertEquals(
          "array",
          lines.at("/requestBody/content/application~1json/schema/type").asText());
      assertTrue(lines.at("/responses/200/content").isMissingNode());
    }
    JsonNode delete = operation("/billing/v1/invoices/{id}", "delete");
    assertTrue(delete.path("responses").has("204"));
    assertEquals("uuid", parameter(delete, "id").at("/schema/format").asText());
    assertEquals("query", parameter(delete, "limit").path("in").asText());
    for (String method : new String[] {"get", "post", "put", "patch", "delete"}) {
      assertEquals(
          "array",
          operation("/billing/v1/invoices/any", method)
              .at("/responses/200/content/application~1json/schema/type")
              .asText());
    }
    JsonNode upload = operation("/billing/v1/invoices/upload", "patch");
    assertTrue(
        upload.at("/requestBody/content/multipart~1form-data/schema/properties/note").isObject());
    assertTrue(upload.at("/requestBody/required").asBoolean());
  }

  @Test
  void queryParametersFollowSpringRules() {
    JsonNode search = operation("/billing/v1/invoices", "get");
    assertTrue(parameter(search, "page").path("required").asBoolean());
    assertEquals(false, parameter(search, "size").path("required").asBoolean());
    assertEquals(false, parameter(search, "q").path("required").asBoolean());
    assertEquals(false, parameter(search, "flag").path("required").asBoolean());
    assertEquals("query", parameter(search, "name").path("in").asText());
    assertTrue(search.path("x-open-query").asBoolean());
    assertTrue(search.path("x-open-headers").asBoolean());
    assertTrue(!search.toString().contains("\"cookie\""), search.toString());
    assertEquals(
        "#/components/schemas/PageLine",
        search.at("/responses/200/content/application~1json/schema/$ref").asText());
  }

  @Test
  void viewsHaveNoBodyAndDataHasOne() {
    assertTrue(operation("/billing/view", "get").at("/responses/200/content").isMissingNode());
    assertTrue(operation("/billing/data", "get").at("/responses/200/content").isObject());
    assertTrue(operation("/billing/entity", "get").at("/responses/200/content").isObject());
  }
}
