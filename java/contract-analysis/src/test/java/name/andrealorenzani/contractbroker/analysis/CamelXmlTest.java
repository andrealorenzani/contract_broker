// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.failure;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Apache Camel routes written in XML. */
class CamelXmlTest {
  private static final String SPRING_ROUTES =
      """
      <?xml version="1.0" encoding="UTF-8"?>
      <beans xmlns="http://www.springframework.org/schema/beans"
             xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
        <camelContext xmlns="http://camel.apache.org/schema/spring">
          <route id="stock">
            <from uri="timer:t"/>
            <to uri="http://inventory/stock/items?sku=1&amp;bridgeEndpoint=true"/>
          </route>
          <route id="post">
            <from uri="direct:p"/>
            <setHeader name="CamelHttpMethod"><constant>post</constant></setHeader>
            <setHeader name="X-Trace"><simple>t</simple></setHeader>
            <setHeader name="Authorization"><constant>Bearer abc</constant></setHeader>
            <toD uri="https://inventory:8443/stock"/>
          </route>
          <route id="body">
            <from uri="direct:b"/>
            <setBody><constant>x</constant></setBody>
            <to uri="http://inventory/body"/>
          </route>
          <route id="placeholder">
            <from uri="direct:h"/>
            <toD uri="{{ledger.url}}/entries/${header.entry}"/>
          </route>
          <route id="missing"><to uri="{{absent.url}}/x"/></route>
          <route id="runtime"><toD uri="http://svc/${body}"/></route>
          <route id="unknownMethod">
            <setHeader name="CamelHttpMethod"><simple>${header.m}</simple></setHeader>
            <to uri="http://svc/m"/>
          </route>
          <route id="dynamic">
            <setHeader name="CamelHttpPath"><simple>${header.p}</simple></setHeader>
            <to uri="http://paths/base"/>
          </route>
          <route id="internal"><to uri="direct:y"/><to uri="seda:z"/><to uri="${header.x}"/></route>
          <route id="noUri"><to/></route>
          <route id="viaOption"><to uri="http://svc/v?httpMethod=PUT"/></route>
          <rest path="/books" consumes="application/json" produces="application/json">
            <get path="/{id}" outType="fixture.Book">
              <param name="id" type="path" dataType="integer"/>
              <param name="verbose" type="query" dataType="boolean"/>
              <to uri="direct:get"/>
            </get>
            <post type="fixture.Book[]" consumes="text/plain, application/json">
              <param name="X-Tenant" type="header" required="true"/>
              <to uri="direct:create"/>
            </post>
            <delete path="/{id}" produces="text/plain"><to uri="direct:delete"/></delete>
            <get path="/ping"><to uri="http://backend/ping"/></get>
          </rest>
        </camelContext>
      </beans>
      """;

  private static final String STANDALONE =
      """
      <routes xmlns="http://camel.apache.org/schema/spring">
        <route id="alone"><from uri="timer:t"/><to uri="http://alone/x"/></route>
        <rests>
          <rest path="/orders"><put path="/{id}"><to uri="direct:put"/></put></rest>
        </rests>
      </routes>
      """;

  private static ProjectAnalyzer.Result analyse(FixtureProject project, Path directory)
      throws Exception {
    return ProjectAnalyzer.analyse(
        project.compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
  }

  private static FixtureProject project() {
    return new FixtureProject()
        .resource("application.properties", "ledger.url=http://ledger:9000/api\n")
        .resource("camel/routes.xml", SPRING_ROUTES)
        .resource("standalone.xml", STANDALONE)
        .resource("other.xml", "<config><to uri=\"http://not-camel/x\"/></config>")
        .resource(
            "withDoctype.xml",
            "<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]>\n"
                + "<routes xmlns=\"http://camel.apache.org/schema/spring\">"
                + "<route id=\"evil\"><to uri=\"http://evil/&e;\"/></route></routes>")
        .resource("broken.xml", "<routes xmlns=\"http://camel.apache.org/schema/spring\"><route>")
        .resource(
            "noRoute.xml",
            "<beans xmlns=\"http://camel.apache.org/schema/spring\"><bean id=\"b\"/></beans>")
        .type("public record Book(Long id, String title) {}");
  }

  // covers: REQ-128
  @Test
  void toAndToDOfXmlRoutesAreCalls(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result = analyse(project(), directory);
    assertEquals("GET /stock/items?sku -> null", AnalysisSupport.describe(call(result, "stock")));
    assertEquals("camel", call(result, "stock").library());
    assertTrue(call(result, "stock").location().line() > 0);
    assertEquals("camel/routes.xml", call(result, "stock").location().className());
    assertEquals("POST /stock -> null", AnalysisSupport.describe(call(result, "post")));
    assertEquals(List.of("X-Trace", "Authorization"), call(result, "post").headers().stream().map(p -> p.name()).toList());
    assertFalse(call(result, "post").headers().toString().contains("Bearer"));
    assertEquals("POST /body -> null", AnalysisSupport.describe(call(result, "body")));
    assertEquals("{}", call(result, "body").requestBody().toString());
    assertEquals(
        "GET /api/entries/{entry} -> null", AnalysisSupport.describe(call(result, "placeholder")));
    assertEquals("PUT /v -> null", AnalysisSupport.describe(call(result, "viaOption")));
    assertEquals("GET /x -> null", AnalysisSupport.describe(call(result, "alone")));
    assertEquals("standalone.xml", call(result, "alone").location().className());
    assertEquals("GET /ping -> null", AnalysisSupport.describe(call(result, "to")));
    assertTrue(result.clients().calls().stream().noneMatch(c -> c.path().contains("not-camel")));
    assertTrue(result.clients().calls().stream().noneMatch(c -> c.path().contains("evil")));
  }

  // covers: REQ-128, REQ-028
  @Test
  void unreadableUrisOfXmlRoutesAreUnresolved(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result = analyse(project(), directory);
    assertTrue(failure(result, "missing").reason().contains("configuration key"));
    assertTrue(failure(result, "runtime").reason().contains("simple language"));
    assertTrue(failure(result, "unknownMethod").reason().contains("HTTP method"));
    assertTrue(failure(result, "dynamic").reason().contains("header"));
    assertEquals("camel", failure(result, "dynamic").library());
    assertTrue(failure(result, "internal").reason().contains("simple language"));
  }

  // covers: REQ-128
  @Test
  void restVerbsOfXmlAreTheEndpointDefinition(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result = analyse(project(), directory);
    JsonNode paths = result.endpoints().path("paths");
    JsonNode get = paths.path("/books/{id}").path("get");
    assertEquals("integer", parameter(get, "id", "path").path("schema").path("type").asText());
    assertEquals("boolean", parameter(get, "verbose", "query").path("schema").path("type").asText());
    assertEquals(
        "#/components/schemas/Book",
        get.path("responses").path("200").path("content").path("application/json")
            .path("schema").path("$ref").asText());
    JsonNode post = paths.path("/books").path("post");
    assertTrue(parameter(post, "X-Tenant", "header").path("required").asBoolean());
    assertEquals("array", post.path("requestBody").path("content").path("text/plain").path("schema").path("type").asText());
    assertFalse(paths.path("/books/{id}").path("delete").path("responses").path("200").has("content"));
    assertTrue(paths.path("/books/ping").has("get"));
    assertTrue(paths.path("/orders/{id}").has("put"));
  }

  private static JsonNode parameter(JsonNode operation, String name, String in) {
    for (JsonNode parameter : operation.path("parameters")) {
      if (parameter.path("name").asText().equals(name) && parameter.path("in").asText().equals(in)) {
        return parameter;
      }
    }
    return com.fasterxml.jackson.databind.node.MissingNode.getInstance();
  }

  // covers: REQ-128
  @Test
  void aDoctypeAndABrokenFileAreRefusedWithAWarning(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result = analyse(project(), directory);
    String warnings = String.join("\n", result.warnings());
    assertTrue(warnings.contains("withDoctype.xml"), warnings);
    assertTrue(warnings.contains("broken.xml"), warnings);
    assertFalse(warnings.contains("other.xml"), warnings);
    assertFalse(warnings.contains("noRoute.xml"), warnings);
  }

  // covers: REQ-128
  @Test
  void anOversizeRouteFileIsSkippedWithAWarningAndOtherLargeFilesAreIgnored(@TempDir Path directory)
      throws Exception {
    String padding = " ".repeat(XmlRoutesLimit.MAX + 10);
    FixtureProject project =
        new FixtureProject()
            .resource(
                "big.xml",
                "<routes xmlns=\"http://camel.apache.org/schema/spring\"><route id=\"big\">"
                    + "<to uri=\"http://big/x\"/></route>" + padding + "</routes>")
            .resource("bigOther.xml", "<data>" + padding + "</data>");
    ProjectAnalyzer.Result result = analyse(project, directory);
    assertTrue(result.warnings().stream().anyMatch(w -> w.contains("skipped, too large: big.xml")));
    assertTrue(result.warnings().stream().noneMatch(w -> w.contains("bigOther.xml")));
    assertEquals(0, result.clients().calls().size());
    assertTrue(Files.size(directory.resolve("classes/big.xml")) > XmlRoutesLimit.MAX);
  }

  /** The size limit of the XML reader, 1 MiB. */
  private static final class XmlRoutesLimit {
    static final int MAX = 1024 * 1024;
  }
}
