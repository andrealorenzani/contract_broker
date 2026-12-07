// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;
import java.util.Properties;
import java.util.jar.JarFile;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Which projects are analysed: Spring Boot 3.x or later, and Apache Camel 4 or 3. */
public final class SupportedProject {
  private SupportedProject() {}

  /**
   * The project must use Spring Boot 3.x or later, or Apache Camel (the {@code camel-api}
   * artefact decides the version): Camel 4, or Camel 3 without Spring Boot.
   *
   * @param camel the version of {@code org.apache.camel:camel-api}, if the project has it
   * @param springBoot the version of {@code org.springframework.boot:spring-boot}, if it has it
   * @throws ContractFailure when the project is of another kind
   */
  public static void require(Optional<String> camel, Optional<String> springBoot)
      throws ContractFailure {
    if (camel.isPresent()) {
      int major = majorOf(camel.get());
      if (major >= 4 || (major == 3 && springBoot.isEmpty())) {
        return;
      }
      throw new ContractFailure(
          "Apache Camel " + camel.get() + " is not supported"
              + (major == 3
                  ? " with Spring Boot: Camel 3 is analysed in standalone projects only, use"
                      + " Camel 4."
                  : ": only Camel 4 and standalone Camel 3 are."));
    }
    if (springBoot.isEmpty()) {
      throw new ContractFailure(
          "This project uses neither Spring Boot 3.x nor Apache Camel 4: only those, and "
              + "standalone Camel 3, are supported.");
    }
    if (majorOf(springBoot.get()) < 3) {
      throw new ContractFailure(
          "Spring Boot " + springBoot.get()
              + " is not supported: only Spring Boot 3.x or later is.");
    }
  }

  /**
   * The version of an artefact on a classpath, for build tools that give files only: from the
   * Maven description inside the jar, else from the name of the jar.
   */
  public static Optional<String> versionOn(
      List<Path> classpath, String groupId, String artifactId) {
    String description = "META-INF/maven/" + groupId + "/" + artifactId + "/pom.properties";
    Pattern name = Pattern.compile(Pattern.quote(artifactId) + "-(\\d[\\w.\\-]*)\\.jar");
    for (Path entry : classpath) {
      Path file = entry.getFileName();
      if (file == null || !Files.isRegularFile(entry) || !file.toString().endsWith(".jar")) {
        continue;
      }
      try (JarFile jar = new JarFile(entry.toFile())) {
        var found = jar.getEntry(description);
        if (found != null) {
          Properties properties = new Properties();
          try (InputStream in = jar.getInputStream(found)) {
            properties.load(in);
          }
          String version = properties.getProperty("version");
          if (version != null) {
            return Optional.of(version);
          }
        }
      } catch (IOException | IllegalArgumentException e) {
        // A file that is not a readable jar says nothing; its name may still.
      }
      Matcher match = name.matcher(file.toString());
      if (match.matches()) {
        return Optional.of(match.group(1));
      }
    }
    return Optional.empty();
  }

  private static int majorOf(String version) {
    try {
      return Integer.parseInt(version.split("[.-]", 2)[0]);
    } catch (NumberFormatException e) {
      return 0;
    }
  }
}
