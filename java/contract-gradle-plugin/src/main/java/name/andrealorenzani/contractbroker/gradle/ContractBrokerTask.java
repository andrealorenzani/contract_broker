// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.ContractError;
import name.andrealorenzani.contractbroker.runner.ContractFailure;
import name.andrealorenzani.contractbroker.runner.Settings;
import name.andrealorenzani.contractbroker.runner.SupportedProject;
import java.io.File;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import javax.inject.Inject;
import org.gradle.api.DefaultTask;
import org.gradle.api.GradleException;
import org.gradle.api.file.ConfigurableFileCollection;
import org.gradle.api.logging.Logger;
import org.gradle.api.provider.ListProperty;
import org.gradle.api.provider.MapProperty;
import org.gradle.api.provider.Property;
import org.gradle.api.provider.ProviderFactory;
import org.gradle.api.tasks.Input;
import org.gradle.api.tasks.InputFiles;
import org.gradle.api.tasks.Internal;
import org.gradle.api.tasks.Optional;
import org.gradle.api.tasks.PathSensitive;
import org.gradle.api.tasks.PathSensitivity;
import org.gradle.api.tasks.TaskAction;

/**
 * What the two tasks share. They have no output, because their result depends on the broker, so
 * they run every time. The team token is read when the task runs and is never an input, so that
 * neither the build cache nor the configuration cache holds it.
 */
public abstract class ContractBrokerTask extends DefaultTask {
  @InputFiles
  @PathSensitive(PathSensitivity.RELATIVE)
  public abstract ConfigurableFileCollection getClasses();

  @InputFiles
  @PathSensitive(PathSensitivity.RELATIVE)
  public abstract ConfigurableFileCollection getCompileClasspath();

  @Input
  public abstract Property<String> getProjectVersion();

  @Internal
  public abstract Property<String> getProjectDirectory();

  @Internal
  public abstract Property<String> getRootDirectory();

  @Input
  @Optional
  public abstract Property<String> getBrokerUrl();

  @Input
  public abstract Property<String> getServiceName();

  @Input
  @Optional
  public abstract Property<String> getEnvironment();

  @Input
  public abstract Property<String> getBrokenContract();

  @Input
  public abstract Property<String> getUnannotatedCall();

  @Input
  public abstract Property<String> getUnresolvedCall();

  @Input
  @Optional
  public abstract Property<String> getUndeclaredProvider();

  @Input
  public abstract Property<String> getUnreachableBroker();

  @Input
  public abstract Property<String> getPublishBranch();

  @Input
  public abstract Property<Boolean> getPublish();

  @Input
  @Optional
  public abstract Property<String> getBranch();

  @Input
  public abstract ListProperty<String> getExternalProviders();

  @Input
  public abstract MapProperty<String, String> getExternalSwaggers();

  @Input
  @Optional
  public abstract Property<String> getExternalSwaggerDirectory();

  @Input
  public abstract Property<Integer> getTimeoutSeconds();

  @Input
  @Optional
  public abstract Property<String> getCaCertificate();

  @Inject
  protected abstract ProviderFactory getProviders();

  void settingsOf(ContractBrokerExtension extension) {
    getBrokerUrl().set(extension.getBrokerUrl());
    getServiceName().set(extension.getServiceName());
    getEnvironment().set(extension.getEnvironment());
    getBrokenContract().set(extension.getBrokenContract());
    getUnannotatedCall().set(extension.getUnannotatedCall());
    getUnresolvedCall().set(extension.getUnresolvedCall());
    getUndeclaredProvider().set(extension.getUndeclaredProvider());
    getUnreachableBroker().set(extension.getUnreachableBroker());
    getPublishBranch().set(extension.getPublishBranch());
    getPublish().set(extension.getPublish());
    getBranch().set(extension.getBranch());
    getExternalProviders().set(extension.getExternalProviders());
    getExternalSwaggers().set(extension.getExternalSwaggers());
    getExternalSwaggerDirectory().set(extension.getExternalSwaggerDirectory());
    getTimeoutSeconds().set(extension.getTimeoutSeconds());
    getCaCertificate().set(extension.getCaCertificate());
  }

  /** The work of the task. */
  abstract void run(Settings settings, Build build, BuildLog log)
      throws ContractError, ContractFailure;

  @TaskAction
  public void contract() {
    BuildLog log = log(getLogger());
    Path basedir = Path.of(getProjectDirectory().get());
    List<Path> classpath = paths(getCompileClasspath());
    try {
      SupportedProject.require(
          SupportedProject.versionOn(classpath, "org.apache.camel", "camel-api"),
          SupportedProject.versionOn(classpath, "org.springframework.boot", "spring-boot"));
      Settings.Options options = new Settings.Options();
      options.brokerUrl = getBrokerUrl().getOrNull();
      options.service = getServiceName().get();
      options.environment = getEnvironment().getOrNull();
      options.brokenContract = getBrokenContract().get();
      options.unannotatedCall = getUnannotatedCall().get();
      options.unresolvedCall = getUnresolvedCall().get();
      options.undeclaredProvider = getUndeclaredProvider().getOrNull();
      options.unreachableBroker = getUnreachableBroker().get();
      options.publishBranch = getPublishBranch().get();
      options.publish = getPublish().get();
      options.currentBranch = getBranch().getOrNull();
      options.token = token(basedir);
      options.externalProviders = getExternalProviders().get();
      options.externalSwaggers = getExternalSwaggers().get();
      options.externalSwaggerDirectory = getExternalSwaggerDirectory().getOrNull();
      options.timeoutSeconds = getTimeoutSeconds().get();
      options.caCertificate = getCaCertificate().getOrNull();
      options.basedir = basedir;
      Settings settings = Settings.of(options, log, () -> true);
      Build build =
          new Build(getProjectVersion().get(), basedir, paths(getClasses()), classpath);
      run(settings, build, log);
    } catch (ContractFailure e) {
      throw new GradleException(e.getMessage());
    } catch (ContractError e) {
      throw new GradleException(e.getMessage(), e);
    }
  }

  private static List<Path> paths(ConfigurableFileCollection files) {
    return files.getFiles().stream().map(File::toPath).toList();
  }

  /**
   * The team token, from the property (command line or the user's gradle.properties) or the
   * environment variable. A token written in a file of the project is refused.
   */
  private String token(Path basedir) throws ContractFailure {
    for (Path directory : List.of(basedir, Path.of(getRootDirectory().get()))) {
      if (writtenIn(directory.resolve("gradle.properties"))) {
        throw new ContractFailure(
            "The team token must not be written in a file of the project: use the environment "
                + "variable " + Settings.TOKEN_VARIABLE + " or the property "
                + Settings.TOKEN_PROPERTY + " of your own gradle.properties.");
      }
    }
    String value = getProviders().gradleProperty(Settings.TOKEN_PROPERTY).getOrNull();
    if (value == null || value.isBlank()) {
      value = System.getenv(Settings.TOKEN_VARIABLE);
    }
    return value == null || value.isBlank() ? null : value;
  }

  private static boolean writtenIn(Path file) throws ContractFailure {
    if (!Files.isRegularFile(file)) {
      return false;
    }
    Properties properties = new Properties();
    try (Reader reader = Files.newBufferedReader(file, StandardCharsets.ISO_8859_1)) {
      properties.load(reader);
    } catch (IOException | IllegalArgumentException e) {
      throw new ContractFailure("cannot read gradle.properties of the project");
    }
    return properties.containsKey(Settings.TOKEN_PROPERTY)
        || properties.containsKey("systemProp." + Settings.TOKEN_PROPERTY);
  }

  private static BuildLog log(Logger logger) {
    return new BuildLog() {
      @Override
      public void debug(String message) {
        logger.info(message);
      }

      @Override
      public void info(String message) {
        logger.lifecycle(message);
      }

      @Override
      public void warn(String message) {
        logger.warn(message);
      }

      @Override
      public void error(String message) {
        logger.error(message);
      }
    };
  }
}
