// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.client.BrokerAddress;
import name.andrealorenzani.contractbroker.client.TrustedCertificates;
import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.check.CheckMode;
import java.io.File;
import java.net.URI;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Properties;
import java.util.function.UnaryOperator;
import javax.net.ssl.SSLContext;
import org.apache.maven.artifact.Artifact;
import org.apache.maven.artifact.DependencyResolutionRequiredException;
import org.apache.maven.execution.MavenSession;
import org.apache.maven.model.Model;
import org.apache.maven.plugin.AbstractMojo;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
import org.apache.maven.plugins.annotations.Parameter;
import org.apache.maven.project.MavenProject;
import org.codehaus.plexus.util.xml.Xpp3Dom;

/** The configuration shared by the goals, and the checks made before any work. */
abstract class AbstractContractMojo extends AbstractMojo {
  static final String TOKEN_PROPERTY = "contractbroker.token";
  static final String TOKEN_VARIABLE = "CONTRACTBROKER_TOKEN";
  static final String CA_VARIABLE = "CONTRACTBROKER_CA_CERTIFICATE";

  @Parameter(defaultValue = "${project}", readonly = true, required = true)
  MavenProject project;

  @Parameter(defaultValue = "${session}", readonly = true, required = true)
  MavenSession session;

  /** The URL of the broker. */
  @Parameter(property = "contractbroker.url")
  String brokerUrl;

  /** The name of this service in the broker. */
  @Parameter(property = "contractbroker.serviceName", defaultValue = "${project.artifactId}")
  String serviceName;

  /** The environment the build is checked against. */
  @Parameter(property = "contractbroker.environment")
  String environment;

  /** Mode of a broken contract: fail, warn or ignore. */
  @Parameter(property = "contractbroker.brokenContract", defaultValue = "fail")
  String brokenContract;

  /** Mode of a call without provider name: fail, warn or ignore. */
  @Parameter(property = "contractbroker.unannotatedCall", defaultValue = "fail")
  String unannotatedCall;

  /** Mode of a call that cannot be read: fail, warn or ignore. */
  @Parameter(property = "contractbroker.unresolvedCall", defaultValue = "fail")
  String unresolvedCall;

  /** Mode of a provider unknown to the broker: fail, warn or ignore. */
  @Parameter(property = "contractbroker.undeclaredProvider", defaultValue = "fail")
  String undeclaredProvider;

  /** Mode of a broker that cannot be reached: fail, warn or ignore. */
  @Parameter(property = "contractbroker.unreachableBroker", defaultValue = "fail")
  String unreachableBroker;

  /** The only branch whose builds are published. */
  @Parameter(property = "contractbroker.publishBranch", defaultValue = "main")
  String publishBranch;

  /** Switches publication off. */
  @Parameter(property = "contractbroker.publish", defaultValue = "true")
  boolean publish;

  /** The current branch, when it cannot be read from .git/HEAD. */
  @Parameter(property = "contractbroker.branch")
  String currentBranch;

  /**
   * Ignored, and kept so that earlier configurations still load: the build warns when it is set.
   * Plain HTTP is accepted only to 127.0.0.1.
   *
   * @deprecated has no effect
   */
  @Deprecated
  @Parameter(property = "contractbroker.allowInsecureHttp")
  Boolean allowInsecureHttp;

  /** Providers outside the organisation. */
  @Parameter List<String> externalProviders;

  /** API files of external providers: provider name to file path. */
  @Parameter Map<String, String> externalSwaggers;

  /** Longest wait for the broker, in seconds. */
  @Parameter(property = "contractbroker.timeoutSeconds", defaultValue = "30")
  int timeoutSeconds;

  /**
   * A PEM or DER file with the certificate authority of the broker, trusted besides those of the
   * JDK. Default: the environment variable CONTRACTBROKER_CA_CERTIFICATE.
   */
  @Parameter(property = "contractbroker.caCertificate")
  String caCertificate;

  /** Skips the goal. */
  @Parameter(property = "contractbroker.skip", defaultValue = "false")
  boolean skip;

  /** Replaced by tests. */
  UnaryOperator<String> environmentVariables = System::getenv;

  /** The work of the goal. */
  abstract void run(Settings settings, Build build)
      throws MojoExecutionException, MojoFailureException;

  @Override
  public void execute() throws MojoExecutionException, MojoFailureException {
    if (skip) {
      getLog().info("Skipped.");
      return;
    }
    if ("pom".equals(project.getPackaging())) {
      getLog().info("Skipped: a project of packaging pom has no code.");
      return;
    }
    requireSupportedProject();
    run(settings(), build());
  }

  /**
   * The project must use Spring Boot 3.x or later, or Apache Camel 4 (the {@code camel-api}
   * artefact decides). Camel 3 is refused even beside Spring Boot 3, because its routes would be
   * read as nothing.
   */
  private void requireSupportedProject() throws MojoFailureException {
    Optional<String> camel = version("org.apache.camel", "camel-api");
    if (camel.isPresent()) {
      if (majorOf(camel.get()) >= 4) {
        return;
      }
      throw new MojoFailureException(
          "Apache Camel " + camel.get() + " is not supported: only Camel 4 is.");
    }
    Optional<String> spring = version("org.springframework.boot", "spring-boot");
    if (spring.isEmpty()) {
      throw new MojoFailureException(
          "This project uses neither Spring Boot 3.x nor Apache Camel 4: only those are "
              + "supported.");
    }
    if (majorOf(spring.get()) < 3) {
      throw new MojoFailureException(
          "Spring Boot " + spring.get() + " is not supported: only Spring Boot 3.x or later is.");
    }
  }

  private Optional<String> version(String groupId, String artifactId) {
    return project.getArtifacts().stream()
        .filter(a -> groupId.equals(a.getGroupId()) && artifactId.equals(a.getArtifactId()))
        .map(Artifact::getVersion)
        .findFirst();
  }

  private static int majorOf(String version) {
    try {
      return Integer.parseInt(version.split("[.-]", 2)[0]);
    } catch (NumberFormatException e) {
      return 0;
    }
  }

  private Settings settings() throws MojoFailureException {
    Map<Check, CheckMode> modes = new EnumMap<>(Check.class);
    try {
      modes.put(Check.BROKEN_CONTRACT, CheckMode.parse(brokenContract));
      modes.put(Check.UNANNOTATED_CALL, CheckMode.parse(unannotatedCall));
      modes.put(Check.UNRESOLVED_CALL, CheckMode.parse(unresolvedCall));
      modes.put(Check.UNDECLARED_PROVIDER, CheckMode.parse(undeclaredProvider));
      modes.put(Check.UNREACHABLE_BROKER, CheckMode.parse(unreachableBroker));
      URI broker = BrokerAddress.parse(brokerUrl);
      if (allowInsecureHttp != null) {
        getLog()
            .warn(
                "contractbroker.allowInsecureHttp has no effect and can be removed: plain http://"
                    + " is accepted only to "
                    + BrokerAddress.PLAIN_HOST);
      }
      if (BrokerAddress.isPlainLoopback(broker) && firstNoteOfTheBuild()) {
        getLog()
            .info(
                "The team token travels without encryption on this machine (plain http:// to "
                    + BrokerAddress.PLAIN_HOST
                    + "). Use https:// with caCertificate when you can.");
      }
      return new Settings(
          broker,
          serviceName,
          environment,
          modes,
          publishBranch,
          publish,
          currentBranch,
          token(),
          externalProviders == null ? new HashSet<>() : new HashSet<>(externalProviders),
          externalSwaggers == null ? Map.of() : externalSwaggers,
          Duration.ofSeconds(Math.max(1, timeoutSeconds)),
          trust());
    } catch (IllegalArgumentException e) {
      throw new MojoFailureException(e.getMessage());
    }
  }

  /** True once per Maven build: the note about plain HTTP on this machine is not repeated. */
  private boolean firstNoteOfTheBuild() {
    if (session == null) {
      return true;
    }
    return session.getUserProperties().putIfAbsent("contractbroker.plainNoted", "true") == null;
  }

  /** The trust of the CA certificate file, or null when none is given. */
  private SSLContext trust() {
    String file =
        caCertificate == null || caCertificate.isBlank()
            ? environmentVariables.apply(CA_VARIABLE)
            : caCertificate;
    if (file == null || file.isBlank()) {
      return null;
    }
    // A relative path is one of the project.
    return TrustedCertificates.with(project.getBasedir().toPath().resolve(file.trim()));
  }

  /**
   * The team token, from the property (command line or settings) or the environment variable. A
   * token written in a POM is refused.
   */
  private String token() throws MojoFailureException {
    for (MavenProject current = project; current != null; current = current.getParent()) {
      if (writtenIn(current.getOriginalModel())) {
        throw tokenInPom();
      }
    }
    Xpp3Dom configuration =
        (Xpp3Dom)
            java.util.Optional.ofNullable(
                    project.getPlugin(
                        "name.andrealorenzani.contractbroker:contract-maven-plugin"))
                .map(org.apache.maven.model.Plugin::getConfiguration)
                .orElse(null);
    if (configuration != null && configuration.getChild("token") != null) {
      throw tokenInPom();
    }
    for (Properties properties :
        new Properties[] {
          session.getUserProperties(), session.getSystemProperties(), project.getProperties()
        }) {
      String value = properties.getProperty(TOKEN_PROPERTY);
      if (value != null && !value.isBlank()) {
        return value;
      }
    }
    String value = environmentVariables.apply(TOKEN_VARIABLE);
    return value == null || value.isBlank() ? null : value;
  }

  private static boolean writtenIn(Model model) {
    return model != null
        && (model.getProperties().containsKey(TOKEN_PROPERTY)
            || model.getProfiles().stream()
                .anyMatch(p -> p.getProperties().containsKey(TOKEN_PROPERTY)));
  }

  private static MojoFailureException tokenInPom() {
    return new MojoFailureException(
        "The team token must not be written in a POM: use the environment variable "
            + TOKEN_VARIABLE + " or -D" + TOKEN_PROPERTY + ".");
  }

  private Build build() throws MojoExecutionException {
    Path output = Path.of(project.getBuild().getOutputDirectory());
    List<Path> classpath = new ArrayList<>();
    try {
      for (String element : project.getCompileClasspathElements()) {
        Path path = new File(element).toPath();
        if (!path.equals(output)) {
          classpath.add(path);
        }
      }
    } catch (DependencyResolutionRequiredException e) {
      throw new MojoExecutionException("the compile classpath is not resolved", e);
    }
    return new Build(project.getVersion(), project.getBasedir().toPath(), output, classpath);
  }
}
