// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle.flutter;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.gradle.testkit.runner.BuildResult;
import org.gradle.testkit.runner.GradleRunner;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.condition.DisabledOnOs;
import org.junit.jupiter.api.condition.OS;
import org.junit.jupiter.api.io.CleanupMode;
import org.junit.jupiter.api.io.TempDir;

/**
 * Real Gradle builds of an app folder laid out as Flutter lays it out, with a script in the place
 * of the Dart program that writes down how it is called.
 */
// The stand-in for Dart is a shell script.
@DisabledOnOs(OS.WINDOWS)
class FlutterPluginTest {
  // Gradle may still hold a file for a moment after a build.
  @TempDir(cleanup = CleanupMode.ON_SUCCESS)
  Path directory;

  private Path app;
  private Path calls;

  private void write(String file, String content) throws IOException {
    Path path = directory.resolve(file);
    Files.createDirectories(path.getParent());
    Files.writeString(path, content);
  }

  /** A script that records the folder and the arguments, then exits with the given code. */
  private void dart(String file, int exit) throws IOException {
    write(file, "#!/bin/sh\necho \"$(pwd -P) $*\" >> '" + calls + "'\nexit " + exit + "\n");
    assertTrue(directory.resolve(file).toFile().setExecutable(true));
  }

  @BeforeEach
  void layOut() throws IOException {
    app = directory.toRealPath().resolve("app");
    calls = directory.toRealPath().resolve("calls.txt");
    write("app/pubspec.yaml", "name: shop_app\n");
    write("app/android/settings.gradle", "include ':app'\n");
    dart("flutter-sdk/bin/dart", 0);
    write(
        "app/android/local.properties",
        "flutter.sdk=" + directory.resolve("flutter-sdk") + "\n");
    script("");
  }

  /** The app module, with the two tasks the Android plugin would add. */
  private void script(String settings) throws IOException {
    write(
        "app/android/app/build.gradle",
        """
        plugins { id 'name.andrealorenzani.contractbroker.flutter' }
        %s
        tasks.register('test') { doLast { println 'tests run' } }
        tasks.register('assembleRelease') {
          doLast { if (project.hasProperty('broken')) throw new GradleException('broken') }
        }
        """
            .formatted(settings));
  }

  /** A build with the plugin switched on, as a build run with the parameter. */
  private GradleRunner runner(String... arguments) {
    String[] all = new String[arguments.length + 1];
    all[0] = "-Pcontractbroker.skip=false";
    System.arraycopy(arguments, 0, all, 1, arguments.length);
    return bare(all);
  }

  /** A build as it is run with no parameter: the plugin is off. */
  private GradleRunner bare(String... arguments) {
    return GradleRunner.create()
        .withProjectDir(app.resolve("android").toFile())
        .withTestKitDir(new File(System.getProperty("testkit.directory")))
        .withGradleVersion(System.getProperty("gradle.version"))
        .withPluginClasspath(List.of(new File(System.getProperty("plugin.classes"))))
        // In this JVM, so that the coverage of the plugin is measured.
        .withDebug(true)
        .withArguments(arguments);
  }

  private List<String> called() throws IOException {
    return Files.exists(calls) ? Files.readAllLines(calls) : List.of();
  }

  // covers: REQ-197
  @Test
  void theTestsVerifyFirstWithTheDartOfTheFlutterSdkAtTheRootOfTheApp() throws Exception {
    BuildResult result = runner(":app:test").build();
    assertEquals(List.of(app + " run contract_broker_flutter verify"), called());
    int verify = result.getOutput().indexOf(":app:contractBrokerVerify");
    assertTrue(
        verify >= 0 && verify < result.getOutput().indexOf("tests run"), result.getOutput());
  }

  // covers: REQ-197, REQ-198
  @Test
  void aReleaseBuildIsPublishedAndAFailedOneIsNot() throws Exception {
    runner(":app:assembleRelease", "-Pbroken").buildAndFail();
    assertEquals(List.of(), called());
    runner(":app:assembleRelease").build();
    assertEquals(List.of(app + " run contract_broker_flutter publish"), called());
  }

  // covers: REQ-197
  @Test
  void theSettingsBecomeOptionsOfTheCommandLine() throws Exception {
    script(
        """
        contractBrokerFlutter {
          broker = 'https://broker.example'
          environment = 'test'
          mode = 'warn'
          currentBranch = 'main'
        }
        """);
    runner(":app:contractBrokerPublish", ":app:contractBrokerVerify").build();
    String options =
        " --broker https://broker.example --environment test --mode warn";
    assertTrue(
        called().contains(
            app + " run contract_broker_flutter publish" + options + " --current-branch main"),
        called().toString());
    assertTrue(
        called().contains(app + " run contract_broker_flutter verify" + options),
        called().toString());
  }

  // covers: REQ-197
  @Test
  void aFailedCheckFailsTheBuild() throws Exception {
    dart("flutter-sdk/bin/dart", 1);
    BuildResult result = runner(":app:test").buildAndFail();
    assertTrue(
        result.getOutput().contains("contract_broker_flutter verify failed (exit code 1)"),
        result.getOutput());
    assertFalse(result.getOutput().contains("tests run"), result.getOutput());
  }

  // covers: REQ-218
  @Test
  void withoutTheSwitchNothingRunsAndTheSwitchTurnsItOn() throws Exception {
    BuildResult off = bare(":app:test", ":app:assembleRelease").build();
    assertEquals(List.of(), called());
    assertFalse(off.getOutput().contains(":app:contractBrokerVerify"), off.getOutput());
    BuildResult byHand = bare(":app:contractBrokerVerify").build();
    assertTrue(byHand.getOutput().contains("SKIPPED"), byHand.getOutput());
    assertEquals(List.of(), called());
    script("contractBrokerFlutter { skip = false }");
    bare(":app:test").build();
    assertEquals(List.of(app + " run contract_broker_flutter verify"), called());
  }

  @Test
  void theTasksCanBeLeftOutOfTheBuild() throws Exception {
    runner(":app:test", ":app:assembleRelease", "-Pcontractbroker.automatic=false").build();
    assertEquals(List.of(), called());
  }

  @Test
  void aWrongOrMissingFlutterSdkIsExplained() throws Exception {
    write("app/android/local.properties", "flutter.sdk=/nowhere\n");
    String wrong = runner(":app:contractBrokerVerify").buildAndFail().getOutput();
    assertTrue(wrong.contains("is not a Flutter SDK"), wrong);
    String missing =
        runner(":app:contractBrokerVerify", "-Pcontractbroker.dart=/nowhere/dart")
            .buildAndFail()
            .getOutput();
    assertTrue(missing.contains("set flutter.sdk in android/local.properties"), missing);
    Files.delete(app.resolve("pubspec.yaml"));
    String none = runner(":app:contractBrokerVerify").buildAndFail().getOutput();
    assertTrue(none.contains("not a Flutter project"), none);
  }

  @Test
  void withoutALocalSettingTheDartOfThePathIsMeant() throws IOException {
    File absent = directory.resolve("none.properties").toFile();
    assertEquals("dart", FlutterApp.dart(absent));
    write("empty.properties", "sdk.dir=/android\n");
    assertEquals("dart", FlutterApp.dart(directory.resolve("empty.properties").toFile()));
  }
}
