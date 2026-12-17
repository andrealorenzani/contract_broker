// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.jar.JarFile;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.gradle.testkit.runner.GradleRunner;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.CleanupMode;
import org.junit.jupiter.api.io.TempDir;

/**
 * Real Gradle builds that apply the plugin, against a stub of the broker.
 *
 * <p>The tests run on the JDK of the build. The oldest supported Gradle does not start on JDK 24 or
 * later: there the POM runs its tests on the JDK 21 named by {@code
 * CONTRACTBROKER_TEST_JDK21_HOME}; those tagged {@code gradle-next} stay on the JDK of the build.
 */
class GradleBuildIT {
  private static final String TOKEN = "cbt_kept_out_of_every_file";
  private static final String PLUGIN = "name.andrealorenzani.contractbroker";

  // Gradle may still hold a file for a moment after a build.
  @TempDir(cleanup = CleanupMode.ON_SUCCESS)
  Path directory;

  /** The jars the fixture compiles against, as a project of Spring Boot 3 has them. */
  private static String libraries() {
    return Arrays.stream(System.getProperty("java.class.path").split(File.pathSeparator))
        .filter(
            p -> {
              String name = Path.of(p).getFileName().toString();
              return name.startsWith("spring-") || name.startsWith("contract-annotations")
                  || p.contains("contract-annotations") || name.startsWith("micrometer-");
            })
        .map(p -> "'" + p.replace("\\", "/") + "'")
        .collect(Collectors.joining(", "));
  }

  private void write(String file, String content) throws IOException {
    Path path = directory.resolve(file);
    Files.createDirectories(path.getParent());
    Files.writeString(path, content);
  }

  private void sources() throws IOException {
    write("settings.gradle", "rootProject.name = 'billing'\n");
    write("src/main/resources/application.properties", "orders.url=http://orders:8080\n");
    write(
        "src/main/java/app/InvoiceController.java",
        """
        package app;

        import org.springframework.web.bind.annotation.*;

        @RestController
        public class InvoiceController {
          public record Invoice(long id) {}

          @GetMapping("/invoices/{id}")
          public Invoice invoice(@PathVariable("id") long id) { return null; }
        }
        """);
    write(
        "src/main/java/app/Orders.java",
        """
        package app;

        import name.andrealorenzani.contractbroker.ContractProvider;
        import org.springframework.web.client.RestClient;

        @ContractProvider("orders")
        public class Orders {
          private final RestClient client = RestClient.create("http://orders");

          public String order(long id) {
            return client.get().uri("/orders/{id}", id).retrieve().body(String.class);
          }
        }
        """);
  }

  private void groovy(String url) throws IOException {
    sources();
    write(
        "build.gradle",
        """
        plugins {
          id 'java'
          id '%s'
        }
        version = '2.3.4'
        dependencies { implementation files(%s) }
        contractBroker {
          brokerUrl = '%s'
          environment = 'test'
          branch = 'main'
          skip = false
        }
        """
            .formatted(PLUGIN, libraries(), url));
  }

  private static List<File> unshaded() throws IOException {
    List<File> classpath = new ArrayList<>();
    classpath.add(new File(System.getProperty("plugin.classes")));
    String others = Files.readString(Path.of(System.getProperty("plugin.classpath"))).trim();
    for (String entry : others.split(File.pathSeparator)) {
      classpath.add(new File(entry));
    }
    return classpath;
  }

  /** A build of the oldest Gradle, in this JVM or in a daemon started from it. */
  private GradleRunner oldest(List<File> plugin, String... arguments) {
    // A failure and not an assumption: a missing JDK must never pass as a skipped test.
    assertTrue(
        Runtime.version().feature() < 24,
        "These builds do not run on JDK "
            + Runtime.version().feature()
            + ": set CONTRACTBROKER_TEST_JDK21_HOME to the home of a JDK 21"
            + " (scripts/java-coverage.sh finds an installed one by itself).");
    return runner(plugin, System.getProperty("gradle.version"), arguments);
  }

  private GradleRunner runner(List<File> plugin, String version, String... arguments) {
    List<String> all = new ArrayList<>(List.of(arguments));
    all.add("--stacktrace");
    return GradleRunner.create()
        .withProjectDir(directory.toFile())
        .withTestKitDir(new File(System.getProperty("testkit.directory")))
        .withGradleVersion(version)
        .withPluginClasspath(plugin)
        .withArguments(all);
  }

  /** A build in this JVM, so that the coverage of the plugin is measured. */
  private GradleRunner here(String... arguments) throws IOException {
    return oldest(unshaded(), arguments).withDebug(true);
  }

  // covers: REQ-164, REQ-014, REQ-188, REQ-194
  @Test
  void aGroovyBuildPublishesAndVerifiesWithTheRulesOfTheMavenPlugin() throws Exception {
    try (StubBroker broker = new StubBroker()) {
      groovy(broker.url());
      String token = "-Pcontractbroker.token=" + TOKEN;
      String published = here("contractBrokerPublish", token).build().getOutput();
      assertTrue(published.contains("Published billing 2.3.4."), published);
      assertFalse(published.contains(TOKEN), published);
      assertEquals(
          List.of(
              "PUT /services/billing/registration",
              "PUT /services/billing/versions/2.3.4/endpoints",
              "PUT /services/billing/alias",
              "PUT /services/billing/versions/2.3.4/clients"),
          broker.lines());
      String sent = String.join("\n", broker.requests);
      assertTrue(sent.contains("/invoices/{id}") && sent.contains("/orders/{id}"), sent);

      // The provider nobody defines is a warning, and the build passes.
      String passed = here("contractBrokerVerify", token).build().getOutput();
      assertTrue(passed.contains("provider orders is not defined"), passed);
      // A folder gives the file of each provider, and the calls are checked against it.
      write("apis/orders.json", "{\"openapi\":\"3.0.3\",\"paths\":{}}");
      String failed =
          here("contractBrokerVerify", token, "-Pcontractbroker.externalSwaggerDirectory=apis")
              .buildAndFail()
              .getOutput();
      assertTrue(failed.contains("no path /orders/{id}"), failed);
      assertTrue(failed.contains("Contract verification failed with 1 problem(s)"), failed);
      // On the command line, as with Maven, a setting of the build script wins over nothing.
      String off =
          here("contractBrokerPublish", token, "-Pcontractbroker.publish=false")
              .build()
              .getOutput();
      assertTrue(off.contains("Publication is switched off."), off);
    }
  }

  // covers: REQ-218
  @Test
  void withoutTheSwitchBothTasksAreSkippedAndTheParameterTurnsThemOn() throws Exception {
    try (StubBroker broker = new StubBroker()) {
      groovy(broker.url());
      Path script = directory.resolve("build.gradle");
      Files.writeString(script, Files.readString(script).replace("skip = false", ""));
      String off = here("contractBrokerPublish", "contractBrokerVerify").build().getOutput();
      assertTrue(off.contains(":contractBrokerPublish SKIPPED"), off);
      assertTrue(off.contains(":contractBrokerVerify SKIPPED"), off);
      assertEquals(List.of(), broker.lines());
      String on =
          here("contractBrokerVerify", "-Pcontractbroker.skip=false").build().getOutput();
      assertFalse(on.contains("SKIPPED"), on);
      assertFalse(broker.lines().isEmpty());
    }
  }

  // covers: REQ-164
  @Test
  void aKotlinBuildScriptConfiguresTheSameSettings() throws Exception {
    try (StubBroker broker = new StubBroker()) {
      sources();
      Files.delete(directory.resolve("settings.gradle"));
      write("settings.gradle.kts", "rootProject.name = \"billing\"\n");
      write(
          "build.gradle.kts",
          """
          plugins {
            java
            id("%s")
          }
          version = "1.0.0"
          dependencies { implementation(files(%s)) }
          contractBroker {
            brokerUrl.set("%s")
            serviceName.set("invoicing")
            environment.set("test")
            skip.set(false)
            undeclaredProvider.set("warn")
          }
          """
              .formatted(PLUGIN, libraries().replace('\'', '"'), broker.url()));
      String verified =
          oldest(List.of(new File(System.getProperty("shaded.jar"))), "contractBrokerVerify")
              .build()
              .getOutput();
      assertTrue(verified.contains("undeclaredProvider has no effect"), verified);
      assertTrue(verified.contains("1 warning(s), 0 failure(s)"), verified);
      assertTrue(
          broker.lines().contains("GET /services/invoicing/consumers"), "" + broker.lines());
      // Without a token nothing is written.
      assertTrue(broker.lines().stream().allMatch(l -> l.startsWith("GET ")), "" + broker.lines());
    }
  }

  // covers: REQ-164, REQ-154
  @Test
  void theSettingsAndTheTokenAreChecked() throws Exception {
    try (StubBroker broker = new StubBroker()) {
      groovy(broker.url());
      write("build.gradle", Files.readString(directory.resolve("build.gradle"))
          .replace("branch = 'main'", "undeclaredProvider = 'warn'"));
      String verified = here("contractBrokerVerify").build().getOutput();
      assertTrue(verified.contains("1 warning(s), 0 failure(s)"), verified);
      String branch = here("contractBrokerPublish").build().getOutput();
      assertTrue(branch.contains("the branch cannot be told"), branch);
      String token =
          here("contractBrokerPublish", "-Pcontractbroker.branch=main")
              .buildAndFail()
              .getOutput();
      assertTrue(token.contains("No team token"), token);
      String certificate =
          here("contractBrokerVerify", "-Pcontractbroker.caCertificate=a.pem,b.pem")
              .buildAndFail()
              .getOutput();
      assertTrue(certificate.contains("cannot read the CA certificate file"), certificate);

      write("gradle.properties", "contractbroker.token=" + TOKEN + "\n");
      String refused = here("contractBrokerVerify").buildAndFail().getOutput();
      assertTrue(refused.contains("must not be written in a file of the project"), refused);
      assertFalse(refused.contains(TOKEN), refused);
    }
  }

  // covers: REQ-164
  @Test
  void thePackagedPluginRunsWithTheConfigurationCacheAndKeepsTheTokenOutOfIt() throws Exception {
    File shaded = new File(System.getProperty("shaded.jar"));
    try (JarFile jar = new JarFile(shaded)) {
      assertTrue(
          jar.stream()
              .noneMatch(
                  e -> e.getName().startsWith("org/objectweb/") && e.getName().endsWith(".class")));
      assertTrue(jar.getEntry("META-INF/gradle-plugins/" + PLUGIN + ".properties") != null);
    }
    try (StubBroker broker = new StubBroker()) {
      groovy(broker.url());
      String[] arguments = {
        "contractBrokerPublish", "--configuration-cache", "-Pcontractbroker.token=" + TOKEN
      };
      oldest(List.of(shaded), arguments).build();
      String again = oldest(List.of(shaded), arguments).build().getOutput();
      assertTrue(again.contains("Reusing configuration cache"), again);
      assertTrue(again.contains("Published billing 2.3.4."), again);
      try (Stream<Path> files = Files.walk(directory)) {
        for (Path file : files.filter(Files::isRegularFile).toList()) {
          String content =
              new String(Files.readAllBytes(file), StandardCharsets.ISO_8859_1);
          assertFalse(content.contains(TOKEN), file.toString());
        }
      }
    }
  }

  // covers: REQ-164, REQ-194
  @Test
  @Tag("gradle-next")
  void theNextMajorVersionOfGradleRunsThePluginToo() throws Exception {
    try (StubBroker broker = new StubBroker()) {
      groovy(broker.url());
      String output =
          runner(
                  List.of(new File(System.getProperty("shaded.jar"))),
                  System.getProperty("gradle.next.version"),
                  "contractBrokerPublish",
                  "-Pcontractbroker.token=" + TOKEN)
              .build()
              .getOutput();
      assertTrue(output.contains("Published billing 2.3.4."), output);
    }
  }
}
