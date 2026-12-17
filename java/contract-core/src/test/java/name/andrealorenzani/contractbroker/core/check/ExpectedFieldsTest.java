// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.dataformat.yaml.YAMLMapper;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The data a provider promised with the EXPECTED flag or with a standard not-null annotation. */
class ExpectedFieldsTest {
  private static final String PREVIOUS =
      """
      paths:
        /orders/{id}:
          get:
            responses:
              '200':
                content:
                  application/json: {schema: {$ref: '#/components/schemas/Order'}}
      components:
        schemas:
          Order:
            type: object
            required: [id]
            properties:
              id: {type: integer}
              total: {type: number, x-contract-expected: true}
              note: {type: string}
              lines: {type: array, items: {type: object, properties: {sku: {type: string, x-contract-expected: true}}}}
      """;

  private static JsonNode yaml(String text) {
    try {
      return new YAMLMapper().readTree(text);
    } catch (Exception e) {
      throw new AssertionError(e);
    }
  }

  private static List<String> removed(String current) {
    return ExpectedFields.removed(yaml(PREVIOUS), yaml(current));
  }

  private static String order(String properties) {
    return """
        paths:
          /orders/{id}:
            get:
              responses:
                '200':
                  content:
                    application/json: {schema: {type: object, properties: {%s}}}
        """
        .formatted(properties);
  }

  // covers: REQ-209, REQ-210
  @Test
  void removingAFlaggedOrRequiredFieldBreaksButAFreeOneDoesNot() {
    // note is not flagged: removing it is fine.
    assertEquals(
        List.of(),
        removed(
            order(
                "id: {type: integer}, total: {type: number}, lines: {type: array, items:"
                    + " {type: object, properties: {sku: {type: string}}}}")));
    List<String> problems = removed(order("note: {type: string}"));
    assertEquals(2, problems.size(), problems.toString());
    assertTrue(problems.stream().anyMatch(p -> p.contains("GET /orders/{id} response.total")));
    assertTrue(problems.stream().anyMatch(p -> p.contains("response.id")), problems.toString());
  }

  // covers: REQ-210
  @Test
  void aFlagInsideAnItemOfAListIsKept() {
    List<String> problems =
        removed(
            order(
                "id: {type: integer}, total: {type: number}, lines: {type: array, items:"
                    + " {type: object, properties: {name: {type: string}}}}"));
    assertEquals(1, problems.size(), problems.toString());
    assertTrue(problems.get(0).contains("response.lines[].sku"), problems.get(0));
  }

  @Test
  void aRemovedOperationIsNotThisRuleAndComposedSchemasAreSearched() {
    assertEquals(List.of(), removed("paths: {}"));
    assertEquals(
        List.of(),
        removed(
            """
            paths:
              /orders/{id}:
                get:
                  responses:
                    '200':
                      content:
                        application/json:
                          schema:
                            allOf:
                              - {properties: {id: {type: integer}}}
                              - {properties: {total: {type: number}, lines: {type: array}}}
            """));
  }
}
