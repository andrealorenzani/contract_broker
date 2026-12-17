// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.check.CheckMode;
import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.Settings;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.apache.maven.model.Model;
import org.apache.maven.model.Plugin;
import org.apache.maven.model.Profile;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
import org.codehaus.plexus.util.xml.Xpp3Dom;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ConfigurationTest {
  @TempDir Path directory;

  /** A goal that only keeps what it was configured with. */
  private static final class Probe extends AbstractContractMojo {
    final List<Settings> settings = new ArrayList<>();
    Build build;

    @Override
    void run(Settings configured, Build built, BuildLog log) {
      settings.add(configured);
      build = built;
    }
  }

  private MavenFixture maven() {
    return new MavenFixture(directory, directory.resolve("classes"));
  }

  private static Settings run(Probe probe) throws MojoExecutionException, MojoFailureException {
    probe.execute();
    return probe.settings.get(probe.settings.size() - 1);
  }

  private static String refusal(Probe probe) {
    return assertThrows(MojoFailureException.class, probe::execute).getMessage();
  }

  // covers: REQ-015, REQ-024
  @Test
  void theDefaultsAreStrictAndTheBuildIsDescribed() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), "http://127.0.0.1:8080/");
    Settings settings = run(probe);
    for (Check check : Check.values()) {
      // A provider that nobody defines is only a warning.
      assertEquals(
          check == Check.PROVIDER_NOT_DEFINED ? CheckMode.WARN : CheckMode.FAIL,
          settings.mode(check));
    }
    assertEquals("http://127.0.0.1:8080", settings.brokerUrl().toString());
    assertEquals("cbt_env", settings.token());
    assertFalse(settings.toString().contains("cbt_env"), settings.toString());
    assertEquals("1.0.0-SNAPSHOT", probe.build.version());
    assertTrue(probe.build.classpath().stream().noneMatch(probe.build.classes()::contains));
    assertFalse(probe.build.classpath().isEmpty());
    probe.unreachableBroker = "warn";
    probe.externalProviders = List.of("x");
    Settings changed = run(probe);
    assertEquals(CheckMode.WARN, changed.mode(Check.UNREACHABLE_BROKER));
    assertTrue(changed.declaresExternal("x"));
    assertFalse(changed.declaresExternal("y"));
  }

  // covers: REQ-105
  @Test
  void aCaCertificateFileComesFromTheOptionOrTheEnvironmentAndMustHoldOne() throws Exception {
    MavenFixture maven = maven();
    assertEquals(null, run(maven.goal(new Probe(), "https://broker")).trust());
    Files.writeString(directory.resolve("ca.pem"), "nothing");
    Probe option = maven.goal(new Probe(), "https://broker");
    option.caCertificate = "ca.pem";
    assertTrue(refusal(option).contains("holds no certificate"));
    Probe variable = maven.goal(new Probe(), "https://broker");
    variable.environmentVariables =
        name -> name.equals("CONTRACTBROKER_CA_CERTIFICATE") ? "absent.pem" : null;
    assertTrue(refusal(variable).contains("cannot read"));
  }

  // covers: REQ-154
  @Test
  void theCaCertificateSettingTakesAListOfFiles() throws Exception {
    MavenFixture maven = maven();
    Probe blanks = maven.goal(new Probe(), "https://broker");
    blanks.caCertificate = " , ,";
    assertEquals(null, run(blanks).trust());
    Files.writeString(directory.resolve("ca.pem"), "nothing");
    // Each file is read, in order, and the first that is missing is named.
    Probe list = maven.goal(new Probe(), "https://broker");
    list.caCertificate = " first-absent.pem , ca.pem";
    String message = refusal(list);
    assertTrue(message.contains("cannot read") && message.contains("first-absent.pem"), message);
    Probe variable = maven.goal(new Probe(), "https://broker");
    variable.environmentVariables =
        name -> name.equals("CONTRACTBROKER_CA_CERTIFICATE") ? ",ca.pem" : null;
    assertTrue(refusal(variable).contains("holds no certificate"));
  }

  // covers: REQ-015, REQ-030
  @Test
  void theTokenComesFromThePropertyOrTheEnvironment() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), "https://broker");
    maven.project.getModel().addProperty("contractbroker.token", "cbt_settings");
    assertEquals("cbt_settings", run(probe).token());
    maven.userProperties.setProperty("contractbroker.token", "cbt_command_line");
    assertEquals(
        "cbt_command_line", run(maven.goal(new Probe(), "https://broker")).token());
    maven.userProperties.clear();
    maven.project.getModel().getProperties().clear();
    probe.environmentVariables = name -> null;
    assertEquals(null, run(probe).token());
  }

  // covers: REQ-015
  @Test
  void aTokenWrittenInAPomIsRefused() {
    MavenFixture property = maven();
    property.project.getOriginalModel().addProperty("contractbroker.token", "cbt_pom");
    assertTrue(refusal(property.goal(new Probe(), "https://b")).contains("must not be written"));

    MavenFixture profile = maven();
    Profile inProfile = new Profile();
    inProfile.addProperty("contractbroker.token", "cbt_pom");
    profile.project.getOriginalModel().addProfile(inProfile);
    assertTrue(refusal(profile.goal(new Probe(), "https://b")).contains("POM"));

    MavenFixture parent = maven();
    Model model = new Model();
    model.addProperty("contractbroker.token", "cbt_pom");
    MavenFixture.Project above = new MavenFixture.Project(model);
    above.setOriginalModel(model);
    parent.project.setParent(above);
    assertTrue(refusal(parent.goal(new Probe(), "https://b")).contains("POM"));

    MavenFixture configured = maven();
    Plugin plugin = new Plugin();
    plugin.setGroupId("name.andrealorenzani.contractbroker");
    plugin.setArtifactId("contract-maven-plugin");
    Xpp3Dom configuration = new Xpp3Dom("configuration");
    configuration.addChild(new Xpp3Dom("token"));
    plugin.setConfiguration(configuration);
    configured.project.getBuild().addPlugin(plugin);
    assertTrue(refusal(configured.goal(new Probe(), "https://b")).contains("POM"));
  }

  // covers: REQ-015
  @Test
  void wrongSettingsAreExplained() {
    MavenFixture maven = maven();
    assertTrue(refusal(maven.goal(new Probe(), null)).contains("no broker URL"));
    assertTrue(refusal(maven.goal(new Probe(), "ftp://broker")).contains("http or https"));
    Probe mode = maven.goal(new Probe(), "https://b");
    mode.brokenContract = "off";
    assertTrue(refusal(mode).contains("fail, warn or ignore"));
  }

  // covers: REQ-015, REQ-045, REQ-145
  @Test
  void plainHttpRunsOnlyToThisMachineAndSaysOncePerBuildThatTheTokenIsInClear() {
    for (String url : List.of("https://broker", "https://localhost:8443")) {
      MavenFixture secure = maven();
      assertTrue(assertDoesRun(secure.goal(new Probe(), url)));
      assertFalse(secure.log.text().contains("without encryption"), secure.log.text());
    }
    MavenFixture local = maven();
    Probe first = local.goal(new Probe(), "http://127.0.0.1:8080");
    assertTrue(assertDoesRun(first));
    assertTrue(local.log.text().contains("without encryption"), local.log.text());
    assertFalse(local.log.text().contains("cbt_env"), local.log.text());
    // A second goal of the same build does not repeat the note.
    int notes = local.log.lines.size();
    first.settings.clear();
    assertTrue(assertDoesRun(first));
    assertEquals(notes, local.log.lines.size(), local.log.text());
    // Every other plain URL stops the build with the rule.
    for (String url :
        List.of("http://localhost:8080", "http://[::1]:8080", "http://10.0.0.5", "http://broker")) {
      String message = refusal(maven().goal(new Probe(), url));
      assertTrue(message.contains("https://") && message.contains("127.0.0.1"), message);
    }
  }

  // covers: REQ-015
  @Test
  void theRemovedPropertyAllowInsecureHttpOnlyWarnsAndOpensNothing() {
    for (boolean allowed : new boolean[] {false, true}) {
      MavenFixture maven = maven();
      Probe probe = maven.goal(new Probe(), "http://broker");
      probe.allowInsecureHttp = allowed;
      assertTrue(refusal(probe).contains("https://"));
      MavenFixture ok = maven();
      Probe secure = ok.goal(new Probe(), "https://broker");
      secure.allowInsecureHttp = allowed;
      assertTrue(assertDoesRun(secure));
      assertTrue(ok.log.text().contains("allowInsecureHttp has no effect"), ok.log.text());
    }
    MavenFixture unset = maven();
    assertTrue(assertDoesRun(unset.goal(new Probe(), "https://broker")));
    assertFalse(unset.log.text().contains("allowInsecureHttp"), unset.log.text());
  }

  private static boolean assertDoesRun(Probe probe) {
    try {
      probe.execute();
    } catch (Exception e) {
      throw new AssertionError(e);
    }
    return probe.settings.size() == 1;
  }

  // covers: REQ-017
  @Test
  void onlySpringBoot3OrLaterIsAccepted() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), "https://b");
    for (String version : List.of("2.7.18", "weird")) {
      maven.springBoot(version);
      assertTrue(refusal(probe).contains("only Spring Boot 3.x"), version);
    }
    maven.project.setArtifacts(Set.of());
    assertTrue(refusal(probe).contains("neither Spring Boot 3.x nor Apache Camel 4"));
    for (String version : List.of("3.0.0", "4.1.0-SNAPSHOT")) {
      maven.springBoot(version);
      run(probe);
    }
    assertEquals(2, probe.settings.size());
  }

  // covers: REQ-116, REQ-017, REQ-130
  @Test
  void aCamelProjectNeedsCamel4OrSpringBoot3() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), "https://b");
    maven.artifacts("org.apache.camel:camel-core-model:4.18.6", "org.apache.camel:camel-http:4.18.6");
    assertTrue(refusal(probe).contains("neither Spring Boot 3.x nor Apache Camel 4"));
    maven.artifacts(
        "org.apache.camel.springboot:camel-spring-boot-starter:4.18.6",
        "org.apache.camel:camel-api:4.18.6",
        "org.springframework.boot:spring-boot:3.5.16");
    run(probe);
    assertEquals(1, probe.settings.size());
  }

  // covers: REQ-127, REQ-130, REQ-162
  @Test
  void standaloneCamel4And3AreAcceptedAndCamel3WithSpringBootIsRefused() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), "https://b");
    maven.artifacts("org.apache.camel:camel-api:4.18.6");
    run(probe);
    maven.artifacts("org.apache.camel:camel-api:4.0.0", "org.springframework.boot:spring-boot:2.7.18");
    run(probe);
    assertEquals(2, probe.settings.size());
    maven.artifacts("org.apache.camel:camel-api:3.22.4");
    run(probe);
    assertEquals(3, probe.settings.size());
    maven.artifacts("org.apache.camel:camel-api:2.25.4");
    assertTrue(refusal(probe).contains("only Camel 4 and standalone Camel 3"));
    for (String spring : List.of("2.7.18", "3.5.0")) {
      maven.artifacts(
          "org.apache.camel:camel-api:3.22.4", "org.springframework.boot:spring-boot:" + spring);
      assertTrue(
          refusal(probe).contains("Apache Camel 3.22.4 is not supported with Spring Boot"),
          spring);
    }
  }

  @Test
  void skippedAndPomProjectsDoNothing() throws Exception {
    MavenFixture maven = maven();
    Probe probe = maven.goal(new Probe(), null);
    probe.skip = true;
    probe.execute();
    probe.skip = false;
    maven.project.setPackaging("pom");
    probe.execute();
    assertEquals(0, probe.settings.size());
  }

  // covers: REQ-218
  @Test
  void theGoalsAreOffByDefaultAndTheExamplesSwitchThemOn() throws Exception {
    // The annotation is not kept at run time: the source is read.
    String source =
        java.nio.file.Files.readString(
            java.nio.file.Path.of(
                "src/main/java/name/andrealorenzani/contractbroker/maven/AbstractContractMojo.java"));
    assertTrue(
        source.contains(
            "@Parameter(property = \"contractbroker.skip\", defaultValue = \"true\")"));
    for (String example : List.of("consumer", "producer", "camel-consumer", "camel-producer")) {
      java.nio.file.Path pom = java.nio.file.Path.of("..", "..", "example", example, "pom.xml");
      assertTrue(
          java.nio.file.Files.readString(pom)
              .contains("<contractbroker.skip>false</contractbroker.skip>"),
          example);
    }
  }
}
