// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.model;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.NullNode;
import name.andrealorenzani.contractbroker.core.Json;
import java.io.InputStream;
import java.util.List;
import org.junit.jupiter.api.Test;

class ClientDefinitionJsonTest {
  private static JsonNode json(String text) throws Exception {
    return Json.mapper().readTree(text);
  }

  // covers: REQ-002, REQ-013
  @Test
  void theWireFormatHoldsEveryDetailOfACall() throws Exception {
    Call call =
        new Call(
            "com.example.OrderClient#get:12", "restclient", "orders", "annotation", "GET",
            "/orders/{id}",
            List.of(new Param("id", json("{\"type\":\"integer\",\"format\":\"int64\"}"))),
            List.of(new Param("expand", json("{\"type\":\"string\"}"))),
            null, NullNode.getInstance(),
            json("{\"type\":\"object\",\"properties\":{\"total\":{\"type\":\"number\"}}}"),
            new Location("com.example.OrderClient", "get", 12));
    Unresolved unresolved =
        new Unresolved(
            "resttemplate", null, "the URL is computed at run time",
            new Location("com.example.OrderClient", "any", 20));
    ClientDefinition definition =
        ClientDefinition.of("billing", "1.0.0-SNAPSHOT", List.of(call), List.of(unresolved));
    JsonNode expected;
    // The broker's tests accept this same file.
    try (InputStream file = getClass().getResourceAsStream("/client-definition.json")) {
      expected = Json.mapper().readTree(file);
    }
    JsonNode written = Json.mapper().readTree(Json.mapper().writeValueAsBytes(definition));
    assertEquals(expected, written);
    ClientDefinition read = Json.mapper().treeToValue(written, ClientDefinition.class);
    assertEquals(definition, read);
    assertNull(read.calls().get(0).requestBody());
    assertEquals("GET /orders/{id}", read.calls().get(0).signature());
    assertEquals("com.example.OrderClient.get:12", read.calls().get(0).location().toString());
    assertEquals("a.b", new Location("a", "b", 0).toString());
    assertEquals("other", call.withProvider("other", "pom").provider());
  }

  // covers: REQ-068
  @Test
  void theSeverityIsWrittenOnlyWhenSaid() throws Exception {
    Call silent =
        new Call(
            "c", "restclient", null, null, "GET", "/x", null, null, null, null, null,
            new Location("a", "b", 1));
    assertEquals(false, Json.mapper().writeValueAsString(silent).contains("severity"));
    Call severe = silent.withProvider("orders", "annotation", "CRITICAL");
    JsonNode written = Json.mapper().readTree(Json.mapper().writeValueAsBytes(severe));
    assertEquals("CRITICAL", written.get("severity").asText());
    assertEquals(severe, Json.mapper().treeToValue(written, Call.class));
    assertEquals("CRITICAL", severe.withProvider("orders", "pom").severity());
  }

  @Test
  void unknownFieldsAndMissingListsAreAccepted() throws Exception {
    ClientDefinition read =
        Json.mapper()
            .readValue(
                "{\"schemaVersion\":1,\"service\":\"a\",\"version\":\"1\",\"new\":true}",
                ClientDefinition.class);
    assertEquals(List.of(), read.calls());
    assertEquals(List.of(), read.unresolved());
  }
}
