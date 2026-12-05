// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SeverityAnalysisTest {
  // covers: REQ-067, REQ-068
  @Test
  void eachCallHasTheSeverityOfItsNearestProvider(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .type(
                """
                @ContractProvider(value = "orders", severity = ContractProvider.Severity.CRITICAL)
                public class OrderClient {
                  private final RestTemplate template = new RestTemplate();

                  public void inherited() { template.delete("http://orders/a"); }

                  @ContractProvider(value = "mail", severity = ContractProvider.Severity.WARNING)
                  public void nearest() { template.delete("http://mail/b"); }

                  @ContractProvider("pay")
                  public void defaulted() { template.delete("http://pay/c"); }
                }
                """)
            .type(
                """
                public class Unnamed {
                  public void bare() { new RestTemplate().delete("http://x/d"); }
                }
                """);
    ProjectAnalyzer.Result result = AnalysisSupport.analyse(project, directory);
    assertEquals("CRITICAL", call(result, "inherited").severity());
    assertEquals("WARNING", call(result, "nearest").severity());
    assertEquals("HIGH", call(result, "defaulted").severity());
    assertNull(call(result, "bare").severity());
  }
}
