// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import name.andrealorenzani.contractbroker.core.Json;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ReportTest {
  // covers: REQ-024
  @Test
  void everyCheckFailsByDefaultAndCanWarnOrBeIgnored() {
    for (Check check : Check.values()) {
      Report strict = new Report(Map.of());
      strict.problem(check, "a", "b", "GET /", "1", "broken");
      assertEquals(Status.FAIL, strict.outcome(), check.name());

      Report warning = new Report(Map.of(check, CheckMode.WARN));
      warning.problem(check, "a", "b", "GET /", "1", "broken");
      warning.pass(check, "a", "b", "GET /", "1", "fine");
      assertEquals(Status.WARN, warning.outcome());
      assertEquals(2, warning.findings().size());

      Report silent = new Report(Map.of(check, CheckMode.IGNORE));
      silent.problem(check, "a", "b", "GET /", "1", "broken");
      silent.pass(check, "a", "b", "GET /", "1", "fine");
      assertEquals(List.of(), silent.findings());
      assertEquals(Status.PASS, silent.outcome());
    }
  }

  @Test
  void modesAreReadFromText() {
    assertEquals(CheckMode.FAIL, CheckMode.parse(null));
    assertEquals(CheckMode.FAIL, CheckMode.parse(" "));
    assertEquals(CheckMode.WARN, CheckMode.parse(" Warn "));
    assertEquals(CheckMode.IGNORE, CheckMode.parse("ignore"));
    assertThrows(IllegalArgumentException.class, () -> CheckMode.parse("off"));
  }

  // covers: REQ-026
  @Test
  void theRunIsWrittenAsTheBrokerExpectsIt() throws Exception {
    Report report = new Report(Map.of());
    report.pass(Check.BROKEN_CONTRACT, "a", "b", "GET /x", "2 (latest)", "matches");
    report.problem(Check.UNRESOLVED_CALL, "a", null, null, null, "computed");
    VerificationRun run = new VerificationRun("test", report.outcome(), report.findings());
    assertEquals(
        Json.mapper()
            .readTree(
                """
                {"environment":"test","outcome":"fail","findings":[
                 {"check":"broken_contract","status":"pass","consumer":"a","provider":"b",
                  "call":"GET /x","counterpartVersion":"2 (latest)","message":"matches"},
                 {"check":"unresolved_call","status":"fail","consumer":"a","provider":null,
                  "call":null,"counterpartVersion":null,"message":"computed"}]}
                """),
        Json.mapper().valueToTree(run));
    assertEquals(
        "broken_contract consumer=a provider=b call=GET /x version=2 (latest): matches",
        report.findings().get(0).toString());
    assertEquals(
        "unresolved_call consumer=a: computed", report.findings().get(1).toString());
  }
}
