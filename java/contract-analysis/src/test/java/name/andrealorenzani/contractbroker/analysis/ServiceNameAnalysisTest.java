// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ServiceNameAnalysisTest {
  // covers: REQ-053
  @Test
  void theAliasComesFromTheOneAnnotatedClass(@TempDir Path none, @TempDir Path one)
      throws Exception {
    FixtureProject plain = new FixtureProject().type("public class Application {}");
    assertNull(AnalysisSupport.analyse(plain, none).alias());
    FixtureProject named =
        new FixtureProject()
            .type("@ContractServiceName(\"BookingEngine\")\npublic class Application {}")
            .type("public class Other {}");
    assertEquals("BookingEngine", AnalysisSupport.analyse(named, one).alias());
  }

  // covers: REQ-053
  @Test
  void twoNamesOrAnEmptyOneStopTheAnalysis(@TempDir Path two, @TempDir Path empty) {
    FixtureProject twice =
        new FixtureProject()
            .type("@ContractServiceName(\"a\")\npublic class First {}")
            .type("@ContractServiceName(\"b\")\npublic class Second {}");
    AnalysisException failure =
        assertThrows(AnalysisException.class, () -> AnalysisSupport.analyse(twice, two));
    assertTrue(failure.getMessage().contains("fixture.First"), failure.getMessage());
    assertTrue(failure.getMessage().contains("fixture.Second"), failure.getMessage());
    FixtureProject blank =
        new FixtureProject().type("@ContractServiceName(\"\")\npublic class Application {}");
    assertThrows(AnalysisException.class, () -> AnalysisSupport.analyse(blank, empty));
  }
}
