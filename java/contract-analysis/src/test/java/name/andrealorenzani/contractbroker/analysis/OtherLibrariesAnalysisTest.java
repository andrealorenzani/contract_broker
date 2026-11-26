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

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

// covers: REQ-012, REQ-013
class OtherLibrariesAnalysisTest {
  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource(
                "application.properties",
                "users.url=users:9000/u\nledger.url=http://ledger/l\n")
            .type("public record User(String name) {}")
            .type(
                """
                public class OkClient {
                  private final OkHttpClient client = new OkHttpClient();
                  private final OkHttpClient built = new OkHttpClient.Builder().build();

                  @ContractProvider("search")
                  public void get(String term) throws Exception {
                    Request request = new Request.Builder()
                        .url("http://search/find?term=" + term).header("X-Key", "k").build();
                    client.newCall(request).execute();
                  }

                  @ContractProvider("search")
                  public void post(String id) throws Exception {
                    HttpUrl url = HttpUrl.parse("http://search/api").newBuilder()
                        .addPathSegment("docs").addPathSegment(id).addQueryParameter("v", "1").build();
                    client.newCall(new Request.Builder().url(url)
                        .post(okhttp3.RequestBody.create(new byte[0])).addHeader("X-Other", "1")
                        .build()).execute();
                  }

                  @ContractProvider("search")
                  public void built() throws Exception {
                    HttpUrl url = new HttpUrl.Builder().scheme("https").host("search")
                        .addPathSegments("a/b").build();
                    built.newCall(new Request.Builder().url(url)
                        .method("REPORT", null).build()).execute();
                  }

                  public void others() throws Exception {
                    var body = okhttp3.RequestBody.create(new byte[0]);
                    client.newCall(new Request.Builder().url("http://s/p").put(body).build()).execute();
                    client.newCall(new Request.Builder().url("http://s/d").delete().build()).execute();
                    client.newCall(new Request.Builder().url("http://s/q").patch(body).build()).execute();
                    client.newCall(new Request.Builder().url("http://s/h").head().build()).execute();
                    client.newBuilder().build()
                        .newCall(new Request.Builder().url("http://s/e").delete(body).get().build()).execute();
                  }

                  public void passed(Request request) throws Exception {
                    client.newCall(request).execute();
                  }
                }
                """)
            .type(
                """
                @FeignClient(name = "users", url = "${users.url}", path = "/api")
                @ContractProvider("user-service")
                public interface UserClient {
                  @GetMapping(value = "/users/{id}", headers = "X-Static=1", params = "full=true")
                  ResponseEntity<User> one(@PathVariable("id") Long id,
                      @RequestHeader("X-Tenant") String tenant);

                  @GetMapping("/users")
                  List<User> search(@RequestParam("q") Optional<String> q);

                  @PostMapping("/users")
                  @ContractProvider("user-admin")
                  void create(User user);

                  @RequestMapping("/ping")
                  void ping();

                  @GetMapping("/map")
                  void map(@RequestParam Map<String, String> all);

                  @GetMapping("/object")
                  void object(@SpringQueryMap User user);

                  @GetMapping("/headers")
                  void headers(@RequestHeader HttpHeaders headers);

                  @GetMapping("/url")
                  void url(URI base);
                }
                """)
            .type(
                """
                @FeignClient(name = "lost", url = "${lost.url}")
                public interface LostClient {
                  @DeleteMapping("/lost")
                  void drop(@RequestBody User user);
                }
                """)
            .type(
                """
                @HttpExchange("/accounts")
                public interface Accounts {
                  @GetExchange("/{id}")
                  User account(@PathVariable String id, @RequestParam("detail") boolean detail,
                      @RequestHeader("X-A") String a);

                  @PostExchange
                  Flux<User> add(@RequestBody User user);

                  @HttpExchange(url = "/{id}", method = "PUT")
                  @ContractProvider("account-writer")
                  Mono<Void> replace(@PathVariable String id, @RequestBody User user);

                  @DeleteExchange("/dyn")
                  void dynamic(HttpMethod method);
                }
                """)
            .type(
                """
                public interface Reports {
                  @GetExchange("/reports")
                  String all();
                }
                """)
            .type(
                """
                @Configuration
                public class Proxies {
                  @Bean
                  @ContractProvider("ledger")
                  public Accounts accounts(@Value("${ledger.url}") String url) {
                    RestClient client = RestClient.builder().baseUrl(url).defaultHeader("X-P", "1").build();
                    return HttpServiceProxyFactory
                        .builderFor(RestClientAdapter.create(client)).build()
                        .createClient(Accounts.class);
                  }

                  @Bean
                  public Reports reports() {
                    WebClient client = WebClient.create("http://reports/r");
                    return HttpServiceProxyFactory.builder()
                        .exchangeAdapter(WebClientAdapter.create(client)).build()
                        .createClient(Reports.class);
                  }
                }
                """)
            .type(
                """
                @HttpExchange("/served")
                public interface Served {
                  @GetExchange String served();
                }
                """)
            .type(
                """
                @RestController
                public class ServedController implements Served {
                  public String served() { return ""; }
                }
                """)
            .type(
                """
                @ContractProvider("class-level")
                public class Nearest {
                  private final RestTemplate template;
                  public Nearest(@Qualifier("named") RestTemplate template) { this.template = template; }

                  @ContractProvider("method-level")
                  public void onMethod() { template.delete("/m"); }
                  public void onClass() { template.delete("/c"); }
                }
                """)
            .type(
                """
                public class OnBean {
                  private final RestTemplate template;
                  public OnBean(@Qualifier("named") RestTemplate template) { this.template = template; }
                  public void onBean() { template.delete("/b"); }
                }
                """)
            .type(
                """
                @Configuration
                public class Templates {
                  @Bean
                  @ContractProvider("bean-level")
                  public RestTemplate named(org.springframework.boot.web.client.RestTemplateBuilder builder) {
                    return builder.rootUri("http://bean/root").defaultHeader("X-B", "b")
                        .connectTimeout(Duration.ofSeconds(1)).build();
                  }

                  @Bean
                  @Primary
                  public RestTemplate main() {
                    RestTemplate template = new RestTemplate();
                    template.setUriTemplateHandler(new DefaultUriBuilderFactory("http://main/base"));
                    return template;
                  }
                }
                """)
            .type(
                """
                public class UsesPrimary {
                  private final RestTemplate anything;
                  public UsesPrimary(RestTemplate anything) { this.anything = anything; }
                  public void primary() { anything.delete("/p"); }
                }
                """)
            .type(
                """
                public class Static {
                  static {
                    try {
                      java.nio.file.Files.writeString(
                          java.nio.file.Path.of("MARKER"), "executed");
                    } catch (Exception e) {
                      throw new IllegalStateException(e);
                    }
                    new RestTemplate().delete("http://static/init");
                  }
                }
                """.replace("MARKER", directory.resolve("marker").toString()));
    result = AnalysisSupport.analyse(project, directory);
    // covers: REQ-027
    assertFalse(
        Files.exists(directory.resolve("marker")),
        "a static initialiser of the analysed project was run");
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  @Test
  void okHttpRequestsAreRead() {
    Call get = call(result, "get");
    assertEquals("GET /find?term -> search", AnalysisSupport.describe(get));
    assertEquals("okhttp", get.library());
    assertTrue(schema(get.headers(), "X-Key").contains("string"));
    assertNull(get.response());
    assertNull(get.requestBody());
    Call post = call(result, "post");
    assertEquals("POST /api/docs/{id}?v -> search", AnalysisSupport.describe(post));
    assertEquals("{}", post.requestBody().toString());
    assertEquals("REPORT /a/b -> search", line("built"));
    assertEquals(
        java.util.List.of("DELETE /d", "GET /e", "HEAD /h", "PATCH /q", "PUT /p"),
        result.clients().calls().stream()
            .filter(c -> c.location().method().equals("others"))
            .map(c -> c.method() + " " + c.path())
            .sorted()
            .toList());
    assertTrue(failure(result, "passed").reason().contains("cannot be read"));
  }

  @Test
  void feignClientsDeclareTheirCalls() {
    Call one = call(result, "one");
    assertEquals("GET /u/api/users/{id}?full -> user-service", AnalysisSupport.describe(one));
    assertEquals("feign", one.library());
    assertEquals("integer", one.pathParams().get(0).schema().path("type").asText());
    assertTrue(schema(one.headers(), "X-Tenant").contains("string"));
    assertTrue(schema(one.headers(), "X-Static").contains("string"));
    assertTrue(one.response().path("properties").has("name"));
    assertEquals("GET /u/api/users?q -> user-service", line("search"));
    assertEquals("array", call(result, "search").response().path("type").asText());
    Call create = call(result, "create");
    assertEquals("POST /u/api/users -> user-admin", AnalysisSupport.describe(create));
    assertTrue(create.requestBody().path("properties").has("name"));
    assertNull(create.response());
    assertEquals("GET /u/api/ping -> user-service", line("ping"));
  }

  // covers: REQ-028
  @Test
  void dynamicInterfaceMethodsAreUnresolved() {
    assertTrue(failure(result, "map").reason().contains("map"));
    assertTrue(failure(result, "object").reason().contains("map or object"));
    assertTrue(failure(result, "headers").reason().contains("headers"));
    assertTrue(failure(result, "url").reason().contains("parameter"));
    assertTrue(failure(result, "drop").reason().contains("lost.url"));
    assertTrue(failure(result, "dynamic").reason().contains("method is a parameter"));
  }

  @Test
  void exchangeInterfacesTakeTheClientOfTheirProxy() {
    Call account = call(result, "account");
    assertEquals(
        "GET /l/accounts/{id}?detail -> ledger", AnalysisSupport.describe(account));
    assertEquals("httpexchange", account.library());
    assertTrue(schema(account.headers(), "X-P").contains("string"));
    assertTrue(schema(account.headers(), "X-A").contains("string"));
    assertEquals("POST /l/accounts -> ledger", line("add"));
    assertEquals("array", call(result, "add").response().path("type").asText());
    assertEquals("PUT /l/accounts/{id} -> account-writer", line("replace"));
    assertEquals("GET /r/reports -> null", line("all"));
    assertTrue(
        result.clients().calls().stream()
            .noneMatch(c -> c.location().method().equals("served")));
  }

  // covers: REQ-014
  @Test
  void theNearestProviderNameWins() {
    assertEquals("DELETE /root/m -> method-level", line("onMethod"));
    assertEquals("DELETE /root/c -> class-level", line("onClass"));
    assertEquals("DELETE /root/b -> bean-level", line("onBean"));
    assertTrue(schema(call(result, "onBean").headers(), "X-B").contains("string"));
    assertEquals("DELETE /base/p -> null", line("primary"));
  }

  @Test
  void callsOfStaticInitialisersAreReadWithoutRunningThem() {
    assertEquals("DELETE /init -> null", line("<clinit>"));
  }
}
