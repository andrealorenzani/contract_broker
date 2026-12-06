// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.lang.reflect.Field;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.List;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import org.junit.jupiter.api.Test;

/** The packaged plugin jar. */
class ShadedJarIT {
  private static final Path JAR = Path.of(System.getProperty("shaded.jar"));
  private static final String PREFIX = "name/andrealorenzani/contractbroker/shaded/";

  // covers: REQ-104
  @Test
  void theLibrariesAreInThePluginJarUnderItsOwnNames() throws IOException {
    try (JarFile jar = new JarFile(JAR.toFile())) {
      List<String> classes =
          jar.stream().map(JarEntry::getName).filter(n -> n.endsWith(".class")).toList();
      for (String library : List.of("org/objectweb/asm/", "com/fasterxml/", "io/swagger/",
          "org/yaml/", "com/google/", "org/apache/commons/")) {
        assertTrue(classes.stream().noneMatch(n -> n.startsWith(library)), library);
        assertTrue(classes.stream().anyMatch(n -> n.startsWith(PREFIX + library)), library);
      }
      assertTrue(jar.getEntry("META-INF/maven/plugin.xml") != null);
    }
  }

  // covers: REQ-104
  @Test
  void theAnnotationsOfTheAnalysedProjectKeepTheirName() throws Exception {
    try (URLClassLoader alone =
        new URLClassLoader(new URL[] {JAR.toUri().toURL()}, ClassLoader.getPlatformClassLoader())) {
      Field annotations =
          alone
              .loadClass("name.andrealorenzani.contractbroker.analysis.SchemaBuilder")
              .getDeclaredField("JACKSON");
      annotations.setAccessible(true);
      // Written in two halves here too, so that no build step can rewrite the expectation.
      assertEquals("com/" + "fasterxml/jackson/annotation/", annotations.get(null));
    }
  }
}
