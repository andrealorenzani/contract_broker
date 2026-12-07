// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import name.andrealorenzani.contractbroker.analysis.ProjectAnalyzer;
import name.andrealorenzani.contractbroker.client.BrokerClient;
import name.andrealorenzani.contractbroker.client.BrokerException;
import name.andrealorenzani.contractbroker.client.UnreachableBrokerException;
import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.openapi.OpenApiReader;
import java.util.Optional;
import java.util.TreeMap;

/** Publishes the definitions of a build and its external API files. */
public final class PublishRunner {
  private final Settings settings;
  private final Build build;
  private final BuildLog log;

  public PublishRunner(Settings settings, Build build, BuildLog log) {
    this.settings = settings;
    this.build = build;
    this.log = log;
  }

  /**
   * Publishes when publication is on and the build is on the publication branch.
   *
   * @throws ContractFailure when the broker refuses or cannot be reached in the failing mode
   * @throws ContractError when the build cannot be analysed
   */
  public void run() throws ContractError, ContractFailure {
    if (!settings.publish()) {
      log.info("Publication is switched off.");
      return;
    }
    Optional<String> branch = BranchDetector.detect(settings.currentBranch(), build.basedir());
    if (branch.isEmpty()) {
      log.warn(
          "Nothing is published: the branch cannot be told. Set the property contractbroker.branch.");
      return;
    }
    if (!branch.get().equals(settings.publishBranch())) {
      log.info(
          "Nothing is published from branch " + branch.get() + " (publication branch: "
              + settings.publishBranch() + ").");
      return;
    }
    if (settings.token() == null) {
      throw new ContractFailure(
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
      throw new ContractFailure(e.getMessage());
    }
  }

  private void external(BrokerClient broker, String provider, String file)
      throws ContractFailure, BrokerException, UnreachableBrokerException {
    OpenApiReader.Result read;
    try {
      read = ExternalFile.read(build.basedir(), file, log);
    } catch (ExternalFile.Unusable e) {
      throw new ContractFailure(
          "The API file of " + provider + " is not uploaded: " + e.getMessage());
    }
    broker.publishExternal(settings.service(), build.version(), provider, read.document());
    log.info("Attached the API file of " + provider + ".");
  }

  private void unreachable(UnreachableBrokerException e) throws ContractFailure {
    switch (settings.mode(Check.UNREACHABLE_BROKER)) {
      case FAIL -> throw new ContractFailure(e.getMessage());
      case WARN -> log.warn(e.getMessage() + " The publication is not complete.");
      case IGNORE -> log.debug(e.getMessage());
    }
  }
}
