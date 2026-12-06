// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.analysis.ProjectAnalyzer;
import name.andrealorenzani.contractbroker.client.BrokerClient;
import name.andrealorenzani.contractbroker.client.BrokerException;
import name.andrealorenzani.contractbroker.client.UnreachableBrokerException;
import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.openapi.OpenApiReader;
import java.util.Optional;
import java.util.TreeMap;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
import org.apache.maven.plugin.logging.Log;

/** Publishes the definitions of a build and its external API files. */
final class PublishRunner {
  private final Settings settings;
  private final Build build;
  private final Log log;

  PublishRunner(Settings settings, Build build, Log log) {
    this.settings = settings;
    this.build = build;
    this.log = log;
  }

  void run() throws MojoExecutionException, MojoFailureException {
    if (!settings.publish()) {
      log.info("Publication is switched off.");
      return;
    }
    Optional<String> branch = BranchDetector.detect(settings.currentBranch(), build.basedir());
    if (branch.isEmpty()) {
      log.warn(
          "Nothing is published: the branch cannot be told. Set -Dcontractbroker.branch.");
      return;
    }
    if (!branch.get().equals(settings.publishBranch())) {
      log.info(
          "Nothing is published from branch " + branch.get() + " (publication branch: "
              + settings.publishBranch() + ").");
      return;
    }
    if (settings.token() == null) {
      throw new MojoFailureException(
          "No team token: set the environment variable CONTRACTBROKER_TOKEN or the property "
              + "contractbroker.token.");
    }
    ProjectAnalyzer.Result analysis = build.analyse(settings, log);
    try (BrokerClient broker =
        new BrokerClient(
            settings.brokerUrl(), settings.token(), settings.timeout(), settings.trust())) {
      // First: only a registration creates a service, and it refuses another team's one.
      broker.register(settings.service(), analysis.alias());
      broker.publishEndpoints(settings.service(), build.version(), analysis.endpoints());
      // Always sent, so that an alias removed from the code is removed from the broker, and
      // before the calls, so that a refused alias publishes no calls.
      broker.publishAlias(settings.service(), analysis.alias());
      broker.publishClients(analysis.clients());
      log.info("Published " + settings.service() + " " + build.version() + ".");
      // A stable order makes the log and a failure the same on every build.
      for (var file : new TreeMap<>(settings.externalSwaggers()).entrySet()) {
        external(broker, file.getKey(), file.getValue());
      }
    } catch (UnreachableBrokerException e) {
      unreachable(e);
    } catch (BrokerException e) {
      throw new MojoFailureException(e.getMessage());
    }
  }

  private void external(BrokerClient broker, String provider, String file)
      throws MojoFailureException, BrokerException, UnreachableBrokerException {
    OpenApiReader.Result read;
    try {
      read = ExternalFile.read(build.basedir(), file, log);
    } catch (ExternalFile.Unusable e) {
      throw new MojoFailureException(
          "The API file of " + provider + " is not uploaded: " + e.getMessage());
    }
    broker.publishExternal(settings.service(), build.version(), provider, read.document());
    log.info("Attached the API file of " + provider + ".");
  }

  private void unreachable(UnreachableBrokerException e) throws MojoFailureException {
    switch (settings.mode(Check.UNREACHABLE_BROKER)) {
      case FAIL -> throw new MojoFailureException(e.getMessage());
      case WARN -> log.warn(e.getMessage() + " The publication is not complete.");
      case IGNORE -> log.debug(e.getMessage());
    }
  }
}
