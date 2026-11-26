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

// covers: REQ-012, REQ-013, REQ-014
class FluentClientAnalysisTest {
  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource(
                "application.yml",
                """
                orders:
                  base-url: http://orders/api
                stock:
                  url: http://${stock.host:stock-host}/s
                  nested:
                    path: /deep
                spring:
                  profiles:
                    active: local
                ---
                spring:
                  config:
                    activate:
                      on-profile: local
                profiled: http://local/p
                ---
                spring:
                  config:
                    activate:
                      on-profile: other
                agreed: http://same/g
                disputed: http://one/d
                """)
            .resource(
                "application-prod.properties",
                "agreed=http://same/g\ndisputed=http://two/d\nprofiled=http://prod/p\n")
            .type("public record Item(String sku, int count) {}")
            .type(
                """
                @ConfigurationProperties(prefix = "orders")
                public class OrdersProperties {
                  private String baseUrl;
                  private String version = "/v3";
                  private String other;
                  public String getBaseUrl() { return baseUrl; }
                  public String getVersion() { return version; }
                  public String getOther() { return other; }
                  public void setBaseUrl(String value) { baseUrl = value; }
                }
                """)
            .type(
                """
                @ConfigurationProperties("stock")
                public record StockProperties(String url, Nested nested) {
                  public record Nested(String path) {}
                }
                """)
            .type(
                """
                @Configuration
                public class Clients {
                  @Bean
                  @ContractProvider("orders")
                  public RestClient ordersClient(RestClient.Builder builder, OrdersProperties properties) {
                    return builder.baseUrl(properties.getBaseUrl())
                        .defaultHeader("X-App", "billing").build();
                  }

                  @Bean("stockClient")
                  @ContractProvider("stock")
                  public RestClient stock(StockProperties properties) {
                    return RestClient.create(properties.url() + properties.nested().path());
                  }

                  @Bean
                  @ContractProvider("mail")
                  public WebClient mailClient(@Value("${mail.url:http://mail/m}") String url) {
                    return WebClient.builder().baseUrl(url)
                        .defaultHeaders(headers -> headers.set("X-Mail", "1")).build();
                  }

                  @Bean
                  @ContractProvider(value = "payments", external = true)
                  public WebClient paymentClient() { return WebClient.create("https://pay.example.com/v1"); }
                }
                """)
            .type(
                """
                @Service
                public class OrdersGateway {
                  private final RestClient client;
                  private final OrdersProperties properties;

                  public OrdersGateway(@Qualifier("ordersClient") RestClient client, OrdersProperties properties) {
                    this.client = client;
                    this.properties = properties;
                  }

                  public Item get(String sku) {
                    return client.get().uri("/orders/{sku}", sku)
                        .accept(MediaType.APPLICATION_JSON).retrieve().body(Item.class);
                  }

                  public List<Item> list(int page) {
                    return client.get()
                        .uri(builder -> builder.path("/orders").queryParam("page", page).build())
                        .header("X-Trace", "on").retrieve()
                        .body(new ParameterizedTypeReference<List<Item>>() {});
                  }

                  public void post(Item item) {
                    client.post().uri("/orders").contentType(MediaType.APPLICATION_JSON)
                        .body(item).retrieve().toBodilessEntity();
                  }

                  public void put(Item item) {
                    client.put().uri("/orders/{id}", Map.of("id", item.count()))
                        .headers(h -> h.add("If-Match", "x")).body(item).retrieve().toEntity(Item.class);
                  }

                  public Object exchanged() {
                    return client.method(HttpMethod.DELETE).uri(URI.create("http://orders/api/all"))
                        .exchange((request, response) -> null);
                  }

                  public void defaulted() {
                    client.patch().uri(properties.getVersion() + "/patch").retrieve().toBodilessEntity();
                  }

                  public void templated(long id) {
                    client.head().uri("/h/{id}", builder -> builder.queryParam("a", "b").build(id))
                        .retrieve().toBodilessEntity();
                  }

                  public void unset() {
                    client.options().uri(properties.getOther() + "/o").retrieve().toBodilessEntity();
                  }

                  public Item helper(String id) { return fetch("/helped/" + id); }

                  private Item fetch(String path) {
                    return client.get().uri(path).retrieve().body(Item.class);
                  }
                }
                """)
            .type(
                """
                @Component
                public class StockGateway {
                  @Autowired private RestClient stockClient;
                  public void check() { stockClient.get().uri("/check").retrieve().toBodilessEntity(); }
                  @ContractProvider("stock-reservations")
                  public void reserve() { stockClient.post().uri("reserve").retrieve().toBodilessEntity(); }
                }
                """)
            .type(
                """
                public class MailGateway {
                  private final WebClient mailClient;
                  private final WebClient paymentClient;

                  public MailGateway(WebClient mailClient, WebClient paymentClient) {
                    this.mailClient = mailClient;
                    this.paymentClient = paymentClient;
                  }

                  public Mono<Item> send(Item item) {
                    return mailClient.post().uri("/send").bodyValue(item).retrieve()
                        .bodyToMono(Item.class);
                  }

                  public Flux<Item> inbox() {
                    return mailClient.get().uri("/inbox").retrieve().bodyToFlux(Item.class);
                  }

                  public Object published(Mono<Item> item) {
                    return mailClient.put().uri("/published").body(item, Item.class)
                        .exchangeToMono(response -> Mono.empty());
                  }

                  public Object listed() {
                    return mailClient.get().uri("/listed").retrieve().toEntityList(Item.class);
                  }

                  public Flux<Item> inLambda(Flux<String> ids) {
                    return ids.flatMap(id -> mailClient.get().uri("/lambda/{id}", id)
                        .retrieve().bodyToMono(Item.class));
                  }

                  public Mono<Void> pay() {
                    return paymentClient.mutate().build().post().uri("/charges").retrieve()
                        .bodyToMono(Void.class);
                  }
                }
                """)
            .type(
                """
                public class PlainClients {
                  private static final RestClient SHARED = RestClient.builder().baseUrl("http://s/b").build();
                  @Value("${profiled}") private String profiled;
                  @Value("${agreed}") private String agreed;
                  @Value("${disputed}") private String disputed;
                  @Value("${stock.url}") private String stock;

                  @ContractProvider("shared")
                  public void shared() { SHARED.get().uri("/x").retrieve().toBodilessEntity(); }

                  public void parameter(RestClient given) {
                    given.get().uri("/given").retrieve().toBodilessEntity();
                  }

                  public void profile() { RestClient.create(profiled).get().uri("/1").retrieve().toBodilessEntity(); }
                  public void same() { RestClient.create(agreed).get().uri("/2").retrieve().toBodilessEntity(); }
                  public void differing() { RestClient.create(disputed).get().uri("/3").retrieve().toBodilessEntity(); }
                  public void placeholder() { RestClient.create(stock).get().uri("/4").retrieve().toBodilessEntity(); }
                  public void template() {
                    RestClient.create(new RestTemplate()).get().uri("/5").retrieve().toBodilessEntity();
                  }
                }
                """)
            .type(
                """
                @Configuration
                public class Doubles {
                  @Bean public RestTemplate first() { return new RestTemplate(); }
                  @Bean public RestTemplate second() { return new RestTemplate(); }
                  @Bean public okhttp3.OkHttpClient strange() { return Factory.make(); }
                }
                """)
            .type("public interface Factory { static okhttp3.OkHttpClient make() { return null; } }")
            .type(
                """
                public class Ambiguous {
                  private final RestTemplate chosen;
                  public Ambiguous(RestTemplate some) { this.chosen = some; }
                  public void which() { chosen.delete("/which"); }
                }
                """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  @Test
  void restClientBeansBringBaseUrlHeadersAndProvider() {
    Call get = call(result, "get");
    assertEquals("GET /api/orders/{sku} -> orders", AnalysisSupport.describe(get));
    assertEquals("restclient", get.library());
    assertTrue(schema(get.headers(), "X-App").contains("string"));
    assertTrue(schema(get.headers(), "Accept").contains("string"));
    assertEquals("{\"type\":\"string\"}", schema(get.pathParams(), "sku"));
    assertTrue(get.response().path("properties").has("count"));

    Call list = call(result, "list");
    assertEquals("GET /api/orders?page -> orders", AnalysisSupport.describe(list));
    assertTrue(schema(list.headers(), "X-Trace").contains("string"));
    assertEquals("array", list.response().path("type").asText());

    Call post = call(result, "post");
    assertEquals("POST /api/orders -> orders", AnalysisSupport.describe(post));
    assertTrue(post.requestBody().path("properties").has("sku"));
    assertNull(post.response());
    assertEquals("PUT /api/orders/{id} -> orders", line("put"));
    assertTrue(schema(call(result, "put").headers(), "If-Match").contains("string"));
    assertEquals("DELETE /api/all -> orders", line("exchanged"));
    assertEquals("PATCH /api/v3/patch -> orders", line("defaulted"));
    assertEquals("HEAD /api/h/{id}?a -> orders", line("templated"));
  }

  @Test
  void helperMethodsAreFollowedFromTheirCallers() {
    Call helped = call(result, "fetch");
    assertEquals("GET /api/helped/{id} -> orders", AnalysisSupport.describe(helped));
    assertTrue(helped.response().path("properties").has("sku"));
  }

  @Test
  void recordPropertiesAndQualifiedBeans() {
    assertEquals("GET /s/deep/check -> stock", line("check"));
    // covers: REQ-014
    assertEquals("POST /s/deep/reserve -> stock-reservations", line("reserve"));
  }

  @Test
  void webClientCallsAreRead() {
    Call send = call(result, "send");
    assertEquals("POST /m/send -> mail", AnalysisSupport.describe(send));
    assertEquals("webclient", send.library());
    assertTrue(send.requestBody().path("properties").has("sku"));
    assertTrue(schema(send.headers(), "X-Mail").contains("string"));
    assertEquals("array", call(result, "inbox").response().path("type").asText());
    assertEquals("PUT /m/published -> mail", line("published"));
    assertTrue(call(result, "published").requestBody().path("properties").has("sku"));
    assertEquals("array", call(result, "listed").response().path("type").asText());
    Call lambda =
        result.clients().calls().stream()
            .filter(c -> c.path().startsWith("/m/lambda"))
            .findFirst()
            .orElseThrow();
    assertEquals("GET /m/lambda/{id} -> mail", AnalysisSupport.describe(lambda));
    Call pay = call(result, "pay");
    assertEquals("POST /v1/charges -> payments", AnalysisSupport.describe(pay));
    assertEquals("external", pay.providerSource());
    assertNull(pay.response());
  }

  @Test
  void configurationComesFromProfilesAndPlaceholders() {
    assertEquals("GET /b/x -> shared", line("shared"));
    assertEquals("GET /given -> null", line("parameter"));
    assertEquals("GET /p/1 -> null", line("profile"));
    assertEquals("GET /g/2 -> null", line("same"));
    assertTrue(failure(result, "differing").reason().contains("disputed"));
    assertEquals("GET /s/4 -> null", line("placeholder"));
    assertEquals("GET /5 -> null", line("template"));
  }

  // covers: REQ-028
  @Test
  void unknownValuesAreNotGuessed() {
    assertTrue(failure(result, "unset").reason().contains("orders.other"));
    assertTrue(failure(result, "which").reason().contains("several beans"));
  }
}
