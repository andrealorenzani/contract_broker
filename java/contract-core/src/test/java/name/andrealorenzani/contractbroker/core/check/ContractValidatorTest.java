// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import com.fasterxml.jackson.dataformat.yaml.YAMLMapper;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Location;
import name.andrealorenzani.contractbroker.core.model.Param;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The breaking-change rules, one by one. */
// covers: REQ-025, REQ-020, REQ-021
class ContractValidatorTest {
  private static final String PROVIDER =
      """
      openapi: 3.0.3
      servers:
        - url: https://orders.example.com/api/
        - url: "{scheme}://bad url"
      paths:
        /orders/{orderId}:
          parameters:
            - {name: orderId, in: path, required: true, schema: {type: integer, format: int64}}
          get:
            parameters:
              - {name: expand, in: query, schema: {type: string}}
              - {name: X-Tenant, in: header, schema: {type: string}}
              - {$ref: '#/components/parameters/Limit'}
            responses:
              '404': {description: none}
              '200':
                content:
                  application/xml: {schema: {type: string}}
                  application/json: {schema: {$ref: '#/components/schemas/Order'}}
          put:
            requestBody: {$ref: '#/components/requestBodies/Order'}
            responses:
              '204': {description: done}
        /orders/active:
          get:
            responses:
              default:
                content:
                  '*/*': {schema: {type: array, items: {$ref: '#/components/schemas/Order'}}}
        /files/{name}.json:
          get:
            x-open-query: true
            x-open-headers: true
            responses: {'200': {description: ok}}
        /strict:
          get:
            parameters:
              - {name: page, in: query, required: true, schema: {type: integer, format: int32}}
              - {name: X-Request, in: header, required: true, schema: {type: string}}
              - {name: Accept, in: header, required: true, schema: {type: string}}
              - name: filter
                in: query
                content: {application/json: {schema: {type: object}}}
            responses: {'200': {description: ok}}
      components:
        securitySchemes:
          key: {type: apiKey, in: header, name: X-Api-Key}
        parameters:
          Limit: {name: limit, in: query, schema: {type: integer, format: int32}}
        requestBodies:
          Order:
            required: true
            content:
              application/json: {schema: {$ref: '#/components/schemas/NewOrder'}}
        schemas:
          Base:
            type: object
            required: [id]
            properties:
              id: {type: integer, format: int64, readOnly: true}
          NewOrder:
            allOf:
              - $ref: '#/components/schemas/Base'
              - type: object
                required: [customer]
                properties:
                  customer: {type: string}
                  quantity: {type: integer, format: int32}
                  price: {type: number}
                  tags: {type: array, items: {type: string}}
          Order:
            type: object
            properties:
              id: {type: integer, format: int64}
              total: {type: [number, 'null']}
              count: {type: integer}
              lines: {type: array, items: {$ref: '#/components/schemas/Line'}}
              parent: {$ref: '#/components/schemas/Order'}
              extra: {type: object, additionalProperties: true}
              anything: {}
              payment:
                oneOf:
                  - {type: object, properties: {card: {type: string}}}
                  - {type: object, properties: {iban: {type: string}}}
              nullable:
                anyOf:
                  - {type: string}
                  - {type: 'null'}
              elsewhere: {$ref: 'other.yaml#/X'}
              broken: {$ref: '#/components/schemas/Missing'}
          Line:
            type: object
            properties:
              sku: {type: string}
      """;

  private static JsonNode yaml(String text) {
    try {
      return new YAMLMapper().readTree(text);
    } catch (Exception e) {
      throw new AssertionError(e);
    }
  }

  private static final JsonNode DOCUMENT = yaml(PROVIDER);

  private static final class Sent {
    String method = "GET";
    String path = "/orders/{id}";
    final List<Param> pathParams = new ArrayList<>();
    final List<Param> query = new ArrayList<>();
    final List<Param> headers = new ArrayList<>();
    JsonNode body;
    JsonNode response;

    static Sent to(String method, String path) {
      Sent sent = new Sent();
      sent.method = method;
      sent.path = path;
      return sent;
    }

    Sent path(String name, String schema) {
      pathParams.add(new Param(name, yaml(schema)));
      return this;
    }

    Sent query(String name, String schema) {
      query.add(new Param(name, yaml(schema)));
      return this;
    }

    Sent header(String name, String schema) {
      headers.add(new Param(name, yaml(schema)));
      return this;
    }

    Sent body(String schema) {
      body = yaml(schema);
      return this;
    }

    Sent reads(String schema) {
      response = yaml(schema);
      return this;
    }

    List<String> check() {
      Call call =
          new Call(
              "id", "restclient", "orders", "annotation", method, path, pathParams, query,
              headers, body, response, new Location("A", "b", 1));
      return ContractValidator.validate(call, DOCUMENT);
    }
  }

  private static void ok(Sent sent) {
    assertEquals(List.of(), sent.check());
  }

  private static void broken(Sent sent, String expected) {
    List<String> problems = sent.check();
    assertEquals(1, problems.size(), problems.toString());
    assertTrue(problems.get(0).contains(expected), problems.get(0));
  }

  @Test
  void pathsMatchByPositionAndRemovedOnesBreak() {
    // A renamed template variable at the same place is not a change of the URL.
    ok(Sent.to("GET", "/orders/{anotherName}").path("anotherName", "{type: integer}"));
    ok(Sent.to("GET", "/orders/42"));
    ok(Sent.to("GET", "/orders/active/"));
    // The base path of a server may or may not be part of the called path.
    ok(Sent.to("GET", "/api/orders/{id}"));
    ok(Sent.to("GET", "/files/{file}.json"));
    ok(Sent.to("GET", "/files/report.json"));
    // Nothing says that the value of a variable ends with the suffix the provider now needs.
    broken(Sent.to("GET", "/files/{file}"), "no path");
    broken(Sent.to("GET", "/invoices/{id}"), "no path /invoices/{id}");
    broken(Sent.to("GET", "/orders/{id}/lines"), "no path");
    broken(Sent.to("GET", "/files/report.xml"), "no path");
    broken(Sent.to("DELETE", "/orders/{id}"), "no method DELETE");
    // A literal path wins over a template.
    broken(Sent.to("PUT", "/orders/active"), "no method PUT");
  }

  @Test
  void parametersAndHeadersThatAreUsedMustStay() {
    ok(
        Sent.to("GET", "/orders/{id}")
            .path("id", "{type: integer, format: int32}")
            .query("expand", "{type: string}")
            .query("limit", "{}")
            .header("x-tenant", "{type: string}")
            .header("Authorization", "{type: string}")
            .header("X-Api-Key", "{type: string}"));
    broken(Sent.to("GET", "/orders/{id}").query("sort", "{}"), "no query parameter sort");
    broken(Sent.to("GET", "/orders/{id}").header("X-Other", "{}"), "no header X-Other");
    ok(Sent.to("GET", "/files/{f}.json").query("any", "{}").header("X-Any", "{}"));
  }

  @Test
  void changedParameterTypesBreak() {
    broken(
        Sent.to("GET", "/orders/{id}").path("id", "{type: string}"),
        "path parameter orderId has type string");
    broken(
        Sent.to("GET", "/orders/{id}").query("expand", "{type: integer}"),
        "query parameter expand");
    broken(
        Sent.to("GET", "/orders/{id}").query("limit", "{type: integer, format: int64}"),
        "expects integer (int32)");
    broken(Sent.to("GET", "/orders/{id}").header("X-Tenant", "{type: boolean}"), "header");
    broken(
        Sent.to("GET", "/strict")
            .query("page", "{type: integer}")
            .query("filter", "{type: string}")
            .header("X-Request", "{}"),
        "query parameter filter");
  }

  @Test
  void newRequiredParametersAndHeadersBreak() {
    List<String> problems = Sent.to("GET", "/strict").check();
    assertEquals(2, problems.size(), problems.toString());
    assertTrue(problems.get(0).contains("requires the query parameter page"));
    assertTrue(problems.get(1).contains("requires the header X-Request"));
    ok(Sent.to("GET", "/strict").query("page", "{}").header("x-request", "{}"));
  }

  @Test
  void requestBodiesAreCompared() {
    ok(
        Sent.to("PUT", "/orders/{id}")
            .body(
                "{type: object, properties: {customer: {type: string}, price: {type: integer},"
                    + " ignored: {type: string}, tags: {type: array, items: {type: string}}}}"));
    ok(Sent.to("PUT", "/orders/{id}").body("{}"));
    broken(Sent.to("PUT", "/orders/{id}"), "requires a request body");
    broken(
        Sent.to("PUT", "/orders/{id}").body("{type: object, properties: {price: {type: number}}}"),
        "request body.customer is required");
    broken(
        Sent.to("PUT", "/orders/{id}")
            .body("{type: object, properties: {customer: {type: integer}}}"),
        "request body.customer has type integer");
    broken(
        Sent.to("PUT", "/orders/{id}")
            .body(
                "{type: object, properties: {customer: {type: string},"
                    + " tags: {type: array, items: {type: integer}}}}"),
        "request body.tags[]");
    // A body the provider does not declare is ignored by it.
    ok(Sent.to("GET", "/orders/{id}").body("{type: string}"));
  }

  @Test
  void readResponseFieldsMustStayWithTheirType() {
    ok(
        Sent.to("GET", "/orders/{id}")
            .reads(
                "{type: object, properties: {id: {type: integer, format: int64},"
                    + " total: {type: number}, count: {type: number},"
                    + " lines: {type: array, items: {type: object, properties:"
                    + " {sku: {type: string}}}}, parent: {type: object, properties:"
                    + " {parent: {type: object, properties: {id: {type: integer}}}}},"
                    + " extra: {type: object, properties: {x: {type: string}}},"
                    + " anything: {type: object, properties: {x: {type: string}}},"
                    + " payment: {type: object, properties: {iban: {type: string}}},"
                    + " nullable: {type: string},"
                    + " elsewhere: {type: string}, broken: {type: string}}}"));
    ok(Sent.to("GET", "/orders/{id}").reads("{}"));
    ok(Sent.to("GET", "/orders/active").reads("{type: array, items: {type: object}}"));
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads("{type: object, properties: {removed: {type: string}}}"),
        "response.removed is read but the provider no longer has it");
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads("{type: object, properties: {total: {type: integer}}}"),
        "response.total is read as integer");
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads("{type: object, properties: {id: {type: integer, format: int32}}}"),
        "response.id");
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads(
                "{type: object, properties: {lines: {type: array, items: {type: object,"
                    + " properties: {price: {type: number}}}}}}"),
        "response.lines[].price");
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads("{type: object, properties: {payment: {type: string}}}"),
        "response.payment");
    broken(Sent.to("GET", "/orders/active").reads("{type: string}"), "response is read as");
    broken(
        Sent.to("PUT", "/orders/{id}")
            .body("{}")
            .reads("{type: object}"),
        "declares none");
  }

  // covers: REQ-208
  @Test
  void aConsumerMayOmitOptionalInputButMustSendTheMandatoryOne() {
    // The optional header and query parameter, and the optional body fields, are left out.
    ok(Sent.to("GET", "/orders/{id}"));
    ok(Sent.to("PUT", "/orders/{id}").body("{type: object, properties: {customer: {type: string}}}"));
    // The mandatory parameter and the mandatory body field are named when they are missing.
    broken(Sent.to("GET", "/strict").header("X-Request", "{}"), "requires the query parameter page");
    broken(
        Sent.to("PUT", "/orders/{id}").body("{type: object, properties: {quantity: {type: integer}}}"),
        "request body.customer is required by the provider and is not sent");
  }

  // covers: REQ-209
  @Test
  void aProviderMayDeliverMoreThanTheConsumerReadsButNotLess() {
    // The provider has id, total, count, lines, parent and more: the consumer reads one of them.
    ok(Sent.to("GET", "/orders/{id}").reads("{type: object, properties: {count: {type: integer}}}"));
    broken(
        Sent.to("GET", "/orders/{id}")
            .reads("{type: object, properties: {count: {type: integer}, gone: {type: string}}}"),
        "response.gone is read but the provider no longer has it");
  }

  @Test
  void additionsDoNotBreak() {
    ObjectNode grown = DOCUMENT.deepCopy();
    ((ObjectNode) grown.at("/paths/~1orders~1{orderId}/get/parameters").get(0))
        .put("required", false);
    ((com.fasterxml.jackson.databind.node.ArrayNode)
            grown.at("/paths/~1orders~1{orderId}/get/parameters"))
        .add(yaml("{name: fresh, in: query, schema: {type: string}}"));
    ((ObjectNode) grown.at("/components/schemas/Order/properties"))
        .set("fresh", yaml("{type: string}"));
    ((ObjectNode) grown.at("/paths")).set("/new", yaml("{get: {responses: {}}}"));
    Call call =
        new Call(
            "id", "restclient", "orders", "annotation", "GET", "/orders/{id}", null, null, null,
            null, yaml("{type: object, properties: {total: {type: number}}}"), null);
    assertEquals(List.of(), ContractValidator.validate(call, grown));
  }

  @Test
  void aSelfReferringSchemaEnds() {
    JsonNode loop =
        yaml(
            """
            openapi: 3.0.3
            paths:
              /a:
                get:
                  responses:
                    '2XX':
                      content: {application/json: {schema: {$ref: '#/components/schemas/A'}}}
            components:
              schemas:
                A: {allOf: [{$ref: '#/components/schemas/A'}], properties: {b: {type: string}}}
                B: {$ref: '#/components/schemas/B'}
                C: {oneOf: [{$ref: '#/components/schemas/C'}, {$ref: '#/components/schemas/C'}]}
            """);
    Call call =
        new Call(
            "id", "restclient", "a", "annotation", "GET", "/a", null, null, null, null,
            yaml("{type: object, properties: {b: {type: string}}}"), null);
    assertEquals(List.of(), ContractValidator.validate(call, loop));
    // A choice between itself ends too.
    ((ObjectNode) loop.at("/paths/~1a/get/responses/2XX/content/application~1json/schema"))
        .put("$ref", "#/components/schemas/C");
    assertTimeoutPreemptively(
        Duration.ofSeconds(10), () -> ContractValidator.validate(call, loop));
  }
}
