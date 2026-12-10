// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * The fixtures at the root of the repository that the Dart comparison runs too
 * ({@code comparison_test.dart}), so that the two cannot disagree without a failing test.
 */
class SharedMobileFixturesTest {
  private static final Path FIXTURES = Path.of("..", "..", "tests", "fixtures", "mobile");

  // covers: REQ-199
  @Test
  void theRulesGiveTheProblemsTheDartRulesGive() throws Exception {
    List<Path> files;
    try (Stream<Path> found = Files.list(FIXTURES)) {
      files = found.sorted().toList();
    }
    assertTrue(files.size() >= 4, files.toString());
    for (Path file : files) {
      JsonNode fixture = Json.mapper().readTree(file.toFile());
      ClientDefinition definition =
          Json.mapper().treeToValue(fixture.get("clients"), ClientDefinition.class);
      assertEquals(fixture.get("problems").size(), definition.calls().size(), file.toString());
      for (Call call : definition.calls()) {
        List<String> expected = new ArrayList<>();
        fixture.get("problems").get(call.id()).forEach(p -> expected.add(p.asText()));
        List<String> found =
            new ArrayList<>(ContractValidator.validate(call, fixture.get("endpoints")));
        expected.sort(null);
        found.sort(null);
        assertEquals(expected, found, file.getFileName() + " " + call.id());
      }
    }
  }
}
