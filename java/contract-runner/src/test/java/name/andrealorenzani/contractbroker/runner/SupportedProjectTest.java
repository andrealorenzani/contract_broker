// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SupportedProjectTest {
  @TempDir Path directory;

  private Path jar(String name, String properties) throws Exception {
    Path file = directory.resolve(name);
    try (OutputStream out = Files.newOutputStream(file);
        JarOutputStream jar = new JarOutputStream(out)) {
      if (properties != null) {
        jar.putNextEntry(
            new JarEntry("META-INF/maven/org.apache.camel/camel-api/pom.properties"));
        jar.write(properties.getBytes(StandardCharsets.UTF_8));
      }
    }
    return file;
  }

  // covers: REQ-162, REQ-164
  @Test
  void theVersionOfAnArtefactComesFromItsDescriptionOrItsName() throws Exception {
    Optional<String> described =
        SupportedProject.versionOn(
            List.of(directory, jar("renamed.jar", "version=3.22.4\n")),
            "org.apache.camel",
            "camel-api");
    assertEquals(Optional.of("3.22.4"), described);
    Path broken = Files.writeString(directory.resolve("spring-boot-3.5.16.jar"), "not a zip");
    List<Path> classpath = List.of(jar("spring-boot-starter-3.1.0.jar", null), broken);
    assertEquals(
        Optional.of("3.5.16"),
        SupportedProject.versionOn(classpath, "org.springframework.boot", "spring-boot"));
    assertEquals(
        Optional.empty(),
        SupportedProject.versionOn(classpath, "org.apache.camel", "camel-api"));
  }
}
