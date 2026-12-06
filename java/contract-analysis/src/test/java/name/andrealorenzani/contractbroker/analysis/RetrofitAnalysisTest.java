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

/** Retrofit interfaces. */
class RetrofitAnalysisTest {
  private static final String IMPORTS =
      """
      import retrofit2.Call;
      import retrofit2.Retrofit;
      import retrofit2.http.*;
      """;

  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .resource("application.properties", "orders.url=http://orders:8080/o/\n")
            .type("public record Book(Long id, String title) {}")
            .type(
                IMPORTS
                    + """
                    @ContractProvider("catalog")
                    public interface CatalogApi {
                      @GET("items/{id}")
                      Call<Book> one(@Path("id") long id, @Query("expand") String expand,
                          @Header("X-Tenant") String tenant);

                      @POST("items")
                      Call<Book> create(@Body Book book);

                      @PUT("items/{id}")
                      Call<Void> replace(@Path("id") long id, @Body Book book);

                      @DELETE("items/{id}")
                      Call<Void> remove(@Path("id") long id);

                      @PATCH("items/{id}")
                      Call<Book> patch(@Path("id") long id);

                      @HEAD("items")
                      Call<Void> head();

                      @HTTP(method = "REPORT", path = "items/report", hasBody = true)
                      Call<Book> report(@Body Book book);

                      @Headers("X-Static: 1")
                      @GET("static")
                      Call<Book> staticHeader();

                      @GET
                      Call<Book> byUrl(@Url String url);

                      @GET("m")
                      Call<Book> map(@QueryMap java.util.Map<String, String> query);

                      @GET("all")
                      Call<java.util.List<Book>> all();

                      @ContractProvider("catalog-admin")
                      @GET("admin")
                      Call<Void> admin();
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public interface OrdersApi {
                      @GET("orders")
                      Call<Void> orders();
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public interface LooseApi {
                      @GET("loose")
                      Call<Void> loose();
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    @Configuration
                    public class Clients {
                      @Bean
                      public CatalogApi catalog() {
                        return new Retrofit.Builder().baseUrl("http://catalog/api/").build()
                            .create(CatalogApi.class);
                      }

                      @Bean
                      @ContractProvider("order-service")
                      public OrdersApi orders(@Value("${orders.url}") String url) {
                        Retrofit retrofit = new Retrofit.Builder().baseUrl(url).build();
                        return retrofit.create(OrdersApi.class);
                      }
                    }
                    """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  // covers: REQ-121
  @Test
  void everyVerbIsMapped() {
    assertEquals("GET /api/items/{id}?expand -> catalog", line("one"));
    assertEquals("retrofit", call(result, "one").library());
    assertEquals("POST /api/items -> catalog", line("create"));
    assertEquals("PUT /api/items/{id} -> catalog", line("replace"));
    assertEquals("DELETE /api/items/{id} -> catalog", line("remove"));
    assertEquals("PATCH /api/items/{id} -> catalog", line("patch"));
    assertEquals("HEAD /api/items -> catalog", line("head"));
    assertEquals("REPORT /api/items/report -> catalog", line("report"));
    assertEquals("GET /api/static -> catalog", line("staticHeader"));
  }

  // covers: REQ-121
  @Test
  void parametersAndTheResponseTypeAreRecorded() {
    Call one = call(result, "one");
    assertEquals("integer", one.pathParams().get(0).schema().path("type").asText());
    assertTrue(schema(one.headers(), "X-Tenant").contains("string"));
    assertTrue(one.response().path("properties").has("title"));
    assertTrue(call(result, "create").requestBody().path("properties").has("title"));
    assertNull(call(result, "remove").response());
    assertEquals("array", call(result, "all").response().path("type").asText());
    assertTrue(schema(call(result, "staticHeader").headers(), "X-Static").contains("string"));
  }

  // covers: REQ-121, REQ-028
  @Test
  void aDynamicUrlOrMapIsUnresolved() {
    assertTrue(failure(result, "byUrl").reason().contains("parameter"));
    assertTrue(failure(result, "map").reason().contains("map"));
  }

  // covers: REQ-121
  @Test
  void theProviderComesFromTheInterfaceOrTheBean() {
    assertEquals("GET /api/admin -> catalog-admin", line("admin"));
    assertEquals("GET /o/orders -> order-service", line("orders"));
    assertEquals("GET /loose -> null", line("loose"));
  }
}
