// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.EnabledIfSystemProperty;
import org.junit.jupiter.api.io.TempDir;

/** A measurement, run by {@code scripts/measure.sh} only. */
class AnalysisTimeTest {
  private static final int PAIRS = 250;

  // covers: REQ-114
  @Test
  @EnabledIfSystemProperty(named = "measure", matches = "true")
  void aProjectOf500ClassesIsTimed(@TempDir Path directory) throws Exception {
    FixtureProject project = new FixtureProject();
    for (int n = 0; n < PAIRS; n++) {
      project.type(
          """
          @RestController
          @RequestMapping("/orders%1$d")
          public class Controller%1$d {
            @GetMapping("/{id}")
            public String one(@PathVariable long id) { return null; }
          }
          """
              .formatted(n));
      project.type(
          """
          @ContractProvider("stock")
          public class Client%1$d {
            private final RestClient client = RestClient.create("http://stock");
            public String read(long id) {
              return client.get().uri("/items%1$d/{id}", id).retrieve().body(String.class);
            }
          }
          """
              .formatted(n));
    }
    Path classes = project.compile(directory);
    long start = System.nanoTime();
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(classes, FixtureProject.classpath(), "billing", "1.0.0");
    double seconds = (System.nanoTime() - start) / 1e9;
    assertEquals(PAIRS, result.clients().calls().size());
    System.out.println("MEASURE analysis_500_classes_s " + Math.round(seconds * 10) / 10.0);
  }
}
