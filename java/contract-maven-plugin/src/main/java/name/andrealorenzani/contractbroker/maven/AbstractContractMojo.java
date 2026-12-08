// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.ContractError;
import name.andrealorenzani.contractbroker.runner.ContractFailure;
import name.andrealorenzani.contractbroker.runner.Settings;
import name.andrealorenzani.contractbroker.runner.SupportedProject;
import java.io.File;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Properties;
import java.util.function.UnaryOperator;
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
  private static final String TOKEN_PROPERTY = Settings.TOKEN_PROPERTY;
  private static final String TOKEN_VARIABLE = Settings.TOKEN_VARIABLE;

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
  @Deprecated
  @Parameter(property = "contractbroker.undeclaredProvider")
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

  /**
   * A folder inside the project with API files of external providers, each named after its
   * provider (.json, .yaml or .yml). A file of externalSwaggers wins over the folder.
   */
  @Parameter(property = "contractbroker.externalSwaggerDirectory")
  String externalSwaggerDirectory;

  /** Longest wait for the broker, in seconds. */
  @Parameter(property = "contractbroker.timeoutSeconds", defaultValue = "30")
  int timeoutSeconds;

  /**
   * PEM or DER files with certificate authorities of the broker, separated by commas, trusted
   * besides those of the JDK. Default: the environment variable CONTRACTBROKER_CA_CERTIFICATE.
   */
  @Parameter(property = "contractbroker.caCertificate")
  String caCertificate;

  /** Skips the goal. */
  @Parameter(property = "contractbroker.skip", defaultValue = "false")
  boolean skip;

  /** Replaced by tests. */
  UnaryOperator<String> environmentVariables = System::getenv;

  /** The work of the goal. */
  abstract void run(Settings settings, Build build, BuildLog log)
      throws ContractError, ContractFailure;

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
    BuildLog log = new MavenLog(getLog());
    try {
      SupportedProject.require(
          version("org.apache.camel", "camel-api"),
          version("org.springframework.boot", "spring-boot"));
      run(settings(log), build(), log);
    } catch (ContractFailure e) {
      throw new MojoFailureException(e.getMessage());
    } catch (ContractError e) {
      throw new MojoExecutionException(e.getMessage(), e);
    }
  }

  private Optional<String> version(String groupId, String artifactId) {
    return project.getArtifacts().stream()
        .filter(a -> groupId.equals(a.getGroupId()) && artifactId.equals(a.getArtifactId()))
        .map(Artifact::getVersion)
        .findFirst();
  }

  private Settings settings(BuildLog log) throws MojoFailureException, ContractFailure {
    if (allowInsecureHttp != null) {
      log.warn(
          "contractbroker.allowInsecureHttp has no effect and can be removed: plain http://"
              + " is accepted only to 127.0.0.1");
    }
    Settings.Options options = new Settings.Options();
    options.brokerUrl = brokerUrl;
    options.service = serviceName;
    options.environment = environment;
    options.brokenContract = brokenContract;
    options.unannotatedCall = unannotatedCall;
    options.unresolvedCall = unresolvedCall;
    options.undeclaredProvider = undeclaredProvider;
    options.unreachableBroker = unreachableBroker;
    options.publishBranch = publishBranch;
    options.publish = publish;
    options.currentBranch = currentBranch;
    options.token = token();
    options.externalProviders = externalProviders;
    options.externalSwaggers = externalSwaggers;
    options.externalSwaggerDirectory = externalSwaggerDirectory;
    options.timeoutSeconds = timeoutSeconds;
    options.caCertificate = caCertificate;
    options.basedir = project.getBasedir().toPath();
    options.environmentVariables = environmentVariables;
    return Settings.of(options, log, this::firstNoteOfTheBuild);
  }

  /** True once per Maven build: the note about plain HTTP on this machine is not repeated. */
  private boolean firstNoteOfTheBuild() {
    if (session == null) {
      return true;
    }
    return session.getUserProperties().putIfAbsent("contractbroker.plainNoted", "true") == null;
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
    return new Build(
        project.getVersion(), project.getBasedir().toPath(), List.of(output), classpath);
  }
}
