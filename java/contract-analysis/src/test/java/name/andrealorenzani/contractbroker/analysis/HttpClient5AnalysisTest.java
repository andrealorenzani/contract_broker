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

/** Apache HttpClient 5, classic API. */
class HttpClient5AnalysisTest {
  private static final String IMPORTS =
      """
      import org.apache.hc.client5.http.classic.methods.*;
      import org.apache.hc.client5.http.impl.classic.CloseableHttpClient;
      import org.apache.hc.client5.http.impl.classic.HttpClients;
      import org.apache.hc.core5.http.ClassicHttpRequest;
      import org.apache.hc.core5.http.HttpHost;
      import org.apache.hc.core5.http.io.entity.StringEntity;
      import org.apache.hc.core5.http.io.support.ClassicRequestBuilder;
      """;

  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .type(
                IMPORTS
                    + """
                    public class Searches {
                      private final CloseableHttpClient client = HttpClients.createDefault();

                      @ContractProvider("search")
                      public void get(String term) throws Exception {
                        HttpGet request = new HttpGet("http://search/find?term=" + term);
                        request.addHeader("X-Key", "k");
                        client.execute(request, response -> null);
                      }

                      @ContractProvider("search")
                      public void post() throws Exception {
                        ClassicHttpRequest request = ClassicRequestBuilder.post("http://search/api/docs")
                            .addHeader("X-Other", "1").setEntity(new StringEntity("{}")).build();
                        client.execute(request, response -> null);
                      }

                      @ContractProvider("search")
                      public void query() throws Exception {
                        client.execute(ClassicRequestBuilder.get("http://search/q")
                            .addParameter("a", "1").addParameter("b", "2").build(), response -> null);
                      }

                      @ContractProvider("search")
                      public void hosted() throws Exception {
                        client.execute(new HttpHost("https", "search", 8443), new HttpGet("/hosted"),
                            response -> null);
                        client.execute(HttpHost.create("http://other:81"), new HttpGet("/created"),
                            response -> null);
                      }

                      @ContractProvider("search")
                      public void others() throws Exception {
                        client.execute(new HttpPut("http://s/p"), response -> null);
                        client.execute(new HttpDelete("http://s/d"), response -> null);
                        client.execute(new HttpPatch("http://s/q"), response -> null);
                        client.execute(new HttpHead("http://s/h"), response -> null);
                        client.execute(new HttpOptions("http://s/o"), response -> null);
                        client.execute(new HttpTrace("http://s/t"), response -> null);
                        client.execute(ClassicRequestBuilder.create("REPORT").setUri("http://s/e").build(),
                            response -> null);
                      }

                      public void passed(ClassicHttpRequest request) throws Exception {
                        client.execute(request, response -> null);
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    @Configuration
                    public class Beans {
                      @Bean
                      @ContractProvider("bean-level")
                      public CloseableHttpClient http() {
                        return org.apache.hc.client5.http.impl.classic.HttpClientBuilder.create().build();
                      }
                    }
                    """)
            .type(
                IMPORTS
                    + """
                    public class UsesBean {
                      private final CloseableHttpClient client;
                      public UsesBean(CloseableHttpClient client) { this.client = client; }
                      public void viaBean() throws Exception {
                        client.execute(new HttpGet("http://bean/x"), response -> null);
                      }
                    }
                    """);
    result = AnalysisSupport.analyse(project, directory);
  }

  private static String line(String method) {
    return AnalysisSupport.describe(call(result, method));
  }

  // covers: REQ-120
  @Test
  void requestClassesAreCalls() {
    Call get = call(result, "get");
    assertEquals("GET /find?term -> search", AnalysisSupport.describe(get));
    assertEquals("httpclient5", get.library());
    assertTrue(schema(get.headers(), "X-Key").contains("string"));
    assertNull(get.requestBody());
  }

  // covers: REQ-120
  @Test
  void theRequestBuilderIsRead() {
    Call post = call(result, "post");
    assertEquals("POST /api/docs -> search", AnalysisSupport.describe(post));
    assertTrue(post.requestBody().toString().contains("string"));
    assertTrue(schema(post.headers(), "X-Other").contains("string"));
    assertEquals("GET /q?a&b -> search", line("query"));
  }

  // covers: REQ-120
  @Test
  void aHostIsJoinedWithThePathAndEveryRequestClassHasItsMethod() {
    assertEquals(
        java.util.List.of("GET /created", "GET /hosted"),
        result.clients().calls().stream()
            .filter(c -> c.location().method().equals("hosted"))
            .map(c -> c.method() + " " + c.path())
            .sorted()
            .toList());
    assertEquals(
        java.util.List.of("DELETE /d", "HEAD /h", "OPTIONS /o", "PATCH /q", "PUT /p", "REPORT /e", "TRACE /t"),
        result.clients().calls().stream()
            .filter(c -> c.location().method().equals("others"))
            .map(c -> c.method() + " " + c.path())
            .sorted()
            .toList());
  }

  // covers: REQ-120
  @Test
  void anUnreadResponseIsNotRecordedAndAPassedRequestIsUnresolved() {
    assertNull(call(result, "get").response());
    assertTrue(failure(result, "passed").reason().contains("cannot be read"));
  }

  // covers: REQ-120
  @Test
  void aClientBeanNamesTheProvider() {
    assertEquals("GET /x -> bean-level", line("viaBean"));
  }
}
