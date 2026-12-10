// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/** The settings of the Java quality gates; coverage itself is measured by the build scripts. */
class QualityGateTest {
  private static final Path JAVA = Path.of("..");
  private static final String REPORT = "contract-coverage";

  private static String first(Path file, String pattern) throws Exception {
    Matcher matcher = Pattern.compile(pattern).matcher(Files.readString(file));
    assertTrue(matcher.find(), pattern + " in " + file);
    return matcher.group(1);
  }

  // covers: REQ-029
  @Test
  void everyModuleIsMeasuredAndCarriesTheVersionOfTheBroker() throws Exception {
    String version =
        first(JAVA.resolve("../Cargo.toml"), "(?m)^version = \"([^\"]+)\"");
    String parent = Files.readString(JAVA.resolve("pom.xml"));
    assertTrue(parent.contains("<artifactId>jacoco-maven-plugin</artifactId>"));
    assertTrue(parent.contains("<goal>report</goal>"));
    assertEquals(
        version,
        first(JAVA.resolve("pom.xml"), "contract-broker-parent</artifactId>\\s*<version>([^<]+)<"));
    Matcher modules = Pattern.compile("<module>([^<]+)</module>").matcher(parent);
    List<String> names = modules.results().map(r -> r.group(1)).toList();
    assertEquals(11, names.size(), names.toString());
    assertTrue(names.contains(REPORT), names.toString());
    String report = Files.readString(JAVA.resolve(REPORT).resolve("pom.xml"));
    for (String module : names) {
      Path pom = JAVA.resolve(module).resolve("pom.xml");
      assertEquals(
          version,
          first(pom, "contract-broker-parent</artifactId>\\s*<version>([^<]+)<"),
          module);
      if (module.equals(REPORT)) {
        continue;
      }
      assertTrue(!Files.readString(pom).contains("jacoco"), module + " changes the gate");
      // A module with classes that the report does not depend on would not be counted.
      if (Files.isDirectory(JAVA.resolve(module).resolve("src/main"))) {
        assertTrue(
            report.contains("<artifactId>" + module + "</artifactId>"),
            module + " is missing from the report");
      }
    }
    // The report module only joins the results: it excludes nothing and skips nothing.
    assertTrue(report.contains("<goal>report-aggregate</goal>"), report);
    assertTrue(!report.contains("<exclude") && !report.contains("<include"), report);
    assertTrue(!report.contains("<configuration>") && !report.contains("jacoco.skip"), report);
  }
}
