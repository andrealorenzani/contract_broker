// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.failure;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.schema;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.nio.file.Path;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

// covers: REQ-012, REQ-013
class RestTemplateAnalysisTest {
  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource(
                "application.properties",
                "orders.url=http://orders:8080/api\nshop.host=shop\n")
            .type("public record Order(long id, BigDecimal total) {}")
            .type("public record NewOrder(String customer) {}")
            .type(
                """
                @ContractProvider("orders")
                public class OrderClient {
                  private final RestTemplate template = new RestTemplate();
                  @Value("${orders.url}") private String url;
                  private static final String ITEMS = "/items";

                  public Order get(Long id) {
                    return template.getForObject(url + "/orders/{orderId}?full=true", Order.class, id);
                  }

                  public ResponseEntity<Order> concatenated(long orderId, String filter) {
                    return template.getForEntity(
                        url + "/orders/" + orderId + "?q=" + filter, Order.class);
                  }

                  public Order create(NewOrder order) {
                    return template.postForObject(url + "/orders", order, Order.class);
                  }

                  public void others(Order order) {
                    template.put(url + "/orders/{id}", order, Map.of("id", 7));
                  }

                  public void remove(UUID key) { template.delete(url + ITEMS + "/{key}", key); }

                  public void head() { template.headForHeaders("http://orders/health"); }

                  public void options() { template.optionsForAllow(URI.create("http://orders/o")); }

                  public void location(NewOrder order) {
                    template.postForLocation(url + "/located", order);
                  }

                  public void entity(NewOrder order) {
                    template.postForEntity(url + "/entity", order, Void.class);
                  }

                  public void patch(NewOrder order) {
                    template.patchForObject(url + "/patched", order, String.class);
                  }

                  public List<Order> exchange(String tenant) {
                    HttpHeaders headers = new HttpHeaders();
                    headers.set("X-Tenant", tenant);
                    headers.setBearerAuth("t");
                    headers.add("X-Constant", "yes");
                    headers.setContentType(MediaType.APPLICATION_JSON);
                    HttpEntity<NewOrder> request = new HttpEntity<>(new NewOrder("a"), headers);
                    return template.exchange(url + "/search", HttpMethod.POST, request,
                        new ParameterizedTypeReference<List<Order>>() {}).getBody();
                  }

                  public Order[] array() {
                    return template.exchange(
                        url + "/all", HttpMethod.GET, HttpEntity.EMPTY, Order[].class).getBody();
                  }

                  public void execute() {
                    template.execute(url + "/raw", HttpMethod.valueOf("PUT"), null, null);
                  }
                }
                """)
            .type(
                """
                public class Urls {
                  private final RestTemplate template;
                  private final String base;

                  public Urls(Environment environment) {
                    this.template = new RestTemplate();
                    this.base = "http://" + environment.getProperty("shop.host") + ":8080";
                  }

                  @ContractProvider("shop")
                  public void formatted(int page) {
                    template.getForObject(
                        String.format("%s/p/%d/%%", base, page), String.class);
                  }

                  @ContractProvider("shop")
                  public void builder(String name, Long id) {
                    StringBuilder url = new StringBuilder(base);
                    url.append("/users/").append(id).append('/').append("files");
                    url.append("?name=").append(name).append("&fixed=1&flag");
                    template.getForObject(url.toString(), String.class);
                  }

                  @ContractProvider("shop")
                  public void components(Long id, String tag) {
                    String url = UriComponentsBuilder.fromUriString(base)
                        .path("/c").pathSegment("d", String.valueOf(id)).queryParam("tag", tag)
                        .queryParam("limit", 5).build().toUriString();
                    template.getForObject(url, String.class);
                  }

                  @ContractProvider("shop")
                  public void expanded(Long id) {
                    URI uri = UriComponentsBuilder.fromPath("/e/{id}").scheme("http").host("shop")
                        .buildAndExpand(id).toUri();
                    template.getForObject(uri, String.class);
                  }

                  @ContractProvider("shop")
                  public void replaced(String code) {
                    template.getForObject(
                        (base + "/r/CODE").replace("CODE", code.trim()).concat("/end"),
                        String.class);
                  }

                  @ContractProvider("shop")
                  public void loop(List<String> names) {
                    String path = "/start";
                    for (String name : names) {
                      path = path + "/" + name;
                    }
                    template.getForObject(base + path, String.class);
                  }

                  @ContractProvider("shop")
                  public void branches(boolean flag) {
                    String path = flag ? "/a" : "/b";
                    template.getForObject(base + path, String.class);
                  }

                  @ContractProvider("shop")
                  public void sameInBothBranches(boolean flag) {
                    String path;
                    try {
                      path = "/same";
                      if (flag) { path = "/same"; }
                    } catch (RuntimeException e) {
                      path = "/same";
                    }
                    switch (path.length()) {
                      case 1 -> System.out.println();
                      case 100 -> System.gc();
                      default -> {}
                    }
                    template.getForObject(base + path, String.class);
                  }
                }
                """)
            .type(
                """
                public class Unreadable {
                  private final RestTemplate template = new RestTemplate();
                  @Value("${nowhere.url}") private String missing;
                  private String assigned;

                  public void setAssigned(String assigned) { this.assigned = assigned; }

                  public void computed(String url) { template.getForObject(url, String.class); }
                  public void missingKey() { template.getForObject(missing + "/x", String.class); }
                  public void glued(String suffix) {
                    template.getForObject("http://a/orders" + suffix, String.class);
                  }
                  public void wholePath(String path) {
                    template.getForObject("http://a" + path, String.class);
                  }
                  public void fromField() { template.getForObject(assigned, String.class); }
                  public void method(HttpMethod method) {
                    template.exchange("http://a/m", method, null, String.class);
                  }
                  public void request(RequestEntity<String> entity) {
                    template.exchange(entity, String.class);
                  }
                  public void queryName(String key) {
                    template.getForObject("http://a/q?" + key + "=1", String.class);
                  }
                  public void builderName(String key) {
                    template.getForObject(
                        UriComponentsBuilder.fromUriString("http://a/q").queryParam(key, 1)
                            .toUriString(), String.class);
                  }
                  public void reflective() throws Exception {
                    RestTemplate.class.getMethod("delete", String.class, Object[].class)
                        .invoke(template, "http://a/r", new Object[0]);
                  }
                  public BiConsumer<String, Object[]> reference() { return template::delete; }
                }
                """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  @Test
  void templatesVariablesAndConfigurationGiveThePath() {
    Call get = call(result, "get");
    assertEquals("GET /api/orders/{orderId}?full -> orders", AnalysisSupport.describe(get));
    assertEquals("resttemplate", get.library());
    assertEquals("annotation", get.providerSource());
    assertEquals(
        "{\"type\":\"integer\",\"format\":\"int64\"}",
        schema(get.pathParams(), "orderId"));
    assertEquals("{}", schema(get.queryParams(), "full"));
    assertTrue(get.response().path("properties").has("total"), get.response().toString());
    assertNull(get.requestBody());
    assertEquals("fixture.OrderClient", get.location().className());
    assertTrue(get.location().line() > 0);

    Call concatenated = call(result, "concatenated");
    assertEquals(
        "GET /api/orders/{orderId}?q -> orders", AnalysisSupport.describe(concatenated));
    assertEquals(
        "{\"type\":\"string\"}", schema(concatenated.queryParams(), "q"));
  }

  @Test
  void everyMethodOfTheTemplateIsRead() {
    Call create = call(result, "create");
    assertEquals("POST /api/orders -> orders", AnalysisSupport.describe(create));
    assertTrue(create.requestBody().path("properties").has("customer"));
    assertTrue(create.response().path("properties").has("id"));
    assertEquals("PUT /api/orders/{id} -> orders", line("others"));
    assertEquals("DELETE /api/items/{key} -> orders", line("remove"));
    assertEquals("uuid", call(result, "remove").pathParams().get(0).schema().path("format").asText());
    assertEquals("HEAD /health -> orders", line("head"));
    assertEquals("OPTIONS /o -> orders", line("options"));
    assertEquals("POST /api/located -> orders", line("location"));
    assertNull(call(result, "entity").response());
    assertEquals("PATCH /api/patched -> orders", line("patch"));
    assertEquals("string", call(result, "patch").response().path("type").asText());
    assertEquals("PUT /api/raw -> orders", line("execute"));
    assertEquals("array", call(result, "array").response().path("type").asText());
  }

  @Test
  void headersAndBodiesOfEntitiesAreRead() {
    Call exchange = call(result, "exchange");
    assertEquals("POST /api/search -> orders", AnalysisSupport.describe(exchange));
    assertEquals("{\"type\":\"string\"}", schema(exchange.headers(), "X-Tenant"));
    assertTrue(schema(exchange.headers(), "Authorization").contains("string"));
    assertTrue(schema(exchange.headers(), "X-Constant").contains("string"));
    assertTrue(schema(exchange.headers(), "Content-Type").length() > 1);
    assertTrue(exchange.requestBody().path("properties").has("customer"));
    assertEquals("array", exchange.response().path("type").asText());
    assertTrue(exchange.response().path("items").path("properties").has("total"));
  }

  @Test
  void urlsBuiltStepByStepAreRead() {
    assertEquals("GET /p/{page}/% -> shop", line("formatted"));
    assertEquals("GET /users/{id}/files?name&fixed&flag -> shop", line("builder"));
    assertEquals("GET /c/d/{id}?tag&limit -> shop", line("components"));
    assertEquals("GET /e/{id} -> shop", line("expanded"));
    assertEquals("GET /r/{code}/end -> shop", line("replaced"));
    assertEquals("GET /same -> shop", line("sameInBothBranches"));
  }

  // covers: REQ-028
  @Test
  void whatCannotBeReadIsReportedWithItsPlace() {
    assertTrue(failure(result, "computed").reason().contains("beginning of the URL"));
    assertTrue(failure(result, "missingKey").reason().contains("nowhere.url"));
    assertTrue(failure(result, "glued").reason().contains("computed"));
    assertTrue(failure(result, "wholePath").reason().contains("computed"));
    assertTrue(failure(result, "fromField").reason().contains("beginning of the URL"));
    assertTrue(failure(result, "method").reason().contains("method is computed"));
    assertTrue(failure(result, "request").reason().contains("RequestEntity"));
    assertTrue(failure(result, "queryName").reason().contains("query parameter"));
    assertTrue(failure(result, "builderName").reason().contains("query parameter"));
    assertTrue(failure(result, "reflective").reason().contains("reflection"));
    assertTrue(failure(result, "reference").reason().contains("method reference"));
    assertTrue(failure(result, "loop").reason().length() > 0);
    assertTrue(failure(result, "branches").reason().contains("path taken"));
    assertEquals("fixture.Unreadable", failure(result, "computed").location().className());
    assertTrue(failure(result, "computed").location().line() > 0);
  }
}
