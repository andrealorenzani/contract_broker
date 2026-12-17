// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.JsonNode;
import name.andrealorenzani.contractbroker.analysis.ProjectAnalyzer;
import name.andrealorenzani.contractbroker.client.BrokerClient;
import name.andrealorenzani.contractbroker.client.BrokerException;
import name.andrealorenzani.contractbroker.client.Resolved;
import name.andrealorenzani.contractbroker.client.UnreachableBrokerException;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.check.ContractValidator;
import name.andrealorenzani.contractbroker.core.check.ExpectedFields;
import name.andrealorenzani.contractbroker.core.check.Finding;
import name.andrealorenzani.contractbroker.core.check.Report;
import name.andrealorenzani.contractbroker.core.check.Status;
import name.andrealorenzani.contractbroker.core.check.VerificationRun;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * Checks a build in both directions, against the definitions of the broker: its calls against the
 * providers, and the calls of its consumers against the endpoints of this build.
 */
public final class VerifyRunner {
  private final Settings settings;
  private final Build build;
  private final BuildLog log;
  private final Report report;

  public VerifyRunner(Settings settings, Build build, BuildLog log) {
    this.settings = settings;
    this.build = build;
    this.log = log;
    this.report = new Report(settings.modes());
  }

  /**
   * Verifies the build and sends the results.
   *
   * @throws ContractFailure when a check in the failing mode found a problem
   * @throws ContractError when the build cannot be analysed or the broker refuses
   */
  public void run() throws ContractError, ContractFailure {
    if (settings.environment() == null || settings.environment().isBlank()) {
      throw new ContractFailure(
          "No environment: set the environment option or the property contractbroker.environment.");
    }
    ProjectAnalyzer.Result analysis = build.analyse(settings, log);
    checkReadable(analysis.clients());
    // The files of the POM need no broker, so they are checked even when it cannot be reached.
    checkDeclaredFiles(analysis.clients().calls());
    try (BrokerClient broker =
        new BrokerClient(
            settings.brokerUrl(), settings.token(), settings.timeout(), settings.trust())) {
      boolean reached = true;
      try {
        // First, so that a new service exists before anything is written about it.
        if (settings.token() != null) {
          broker.register(settings.service(), analysis.alias());
        }
        checkConsumers(broker, analysis.endpoints(), analysis.alias());
        checkPromises(broker, analysis.endpoints());
        checkProviders(broker, analysis.clients().calls());
      } catch (UnreachableBrokerException e) {
        reached = false;
        unreachable(e);
      }
      if (reached) {
        send(broker);
      }
    } catch (BrokerException e) {
      throw new ContractError(e.getMessage(), e);
    }
    conclude();
  }

  /** The checks that need no broker: calls that cannot be read or have no provider name. */
  private void checkReadable(ClientDefinition clients) {
    for (Unresolved unresolved : clients.unresolved()) {
      report.problem(
          Check.UNRESOLVED_CALL, settings.service(), unresolved.provider(),
          unresolved.location().toString(), null,
          unresolved.reason() + " at " + unresolved.location());
    }
    for (Call call : clients.calls()) {
      if (call.provider() == null) {
        report.problem(
            Check.UNANNOTATED_CALL, settings.service(), null, call.signature(), null,
            "no @ContractProvider names the target of the call at " + call.location());
      }
    }
  }

  /**
   * The calls to the providers whose API file the POM declares. That file is the one of this build,
   * so it wins over a file stored in the broker, and a file that cannot be used is a problem of the
   * contract: the stored one is not used instead.
   */
  private void checkDeclaredFiles(List<Call> calls) {
    Map<String, Optional<JsonNode>> files = new HashMap<>();
    Map<String, String> failures = new HashMap<>();
    for (Call call : calls) {
      String provider = call.provider();
      if (provider == null || !settings.externalSwaggers().containsKey(provider)) {
        continue;
      }
      Optional<JsonNode> file =
          files.computeIfAbsent(provider, name -> declaredFile(name, failures));
      if (file.isPresent()) {
        compare(call, file.get(), settings.service(), provider, "POM file");
      } else {
        report.problem(
            Check.BROKEN_CONTRACT, settings.service(), provider, call.signature(), "POM file",
            "the call cannot be validated: " + failures.get(provider)
                + " (call at " + call.location() + ")");
      }
    }
  }

  private Optional<JsonNode> declaredFile(String provider, Map<String, String> failures) {
    try {
      return Optional.of(
          ExternalFile.read(build.basedir(), settings.externalSwaggers().get(provider), log)
              .document());
    } catch (ExternalFile.Unusable e) {
      failures.put(provider, "the API file of " + provider + ": " + e.getMessage());
      return Optional.empty();
    }
  }

  /**
   * The calls to the other providers. One that the broker has no definition of is external, whether
   * the build declares it or not: it is validated against a stored file, or listed as not validated.
   */
  private void checkProviders(BrokerClient broker, List<Call> calls)
      throws BrokerException, UnreachableBrokerException {
    Map<String, Optional<Resolved>> providers = new HashMap<>();
    Map<String, Optional<JsonNode>> files = new HashMap<>();
    Set<String> undefined = new HashSet<>();
    for (Call call : calls) {
      String provider = call.provider();
      // Providers with a file of the build are already checked.
      if (provider == null || settings.externalSwaggers().containsKey(provider)) {
        continue;
      }
      boolean external =
          "external".equals(call.providerSource()) || settings.declaresExternal(provider);
      if (!external) {
        Optional<Resolved> definition = providers.get(provider);
        if (definition == null) {
          definition = broker.resolveEndpoints(provider, settings.environment());
          providers.put(provider, definition);
        }
        if (definition.isPresent()) {
          compare(
              call, definition.get().definition(), settings.service(), provider,
              definition.get().describeVersion());
          continue;
        }
      }
      Optional<JsonNode> file = files.get(provider);
      if (file == null) {
        file = broker.external(settings.service(), build.version(), provider);
        files.put(provider, file);
      }
      if (file.isPresent()) {
        compare(call, file.get(), settings.service(), provider, "external file");
      } else if (undefined.add(provider)) {
        // One warning per provider: the build does not fail for a provider nobody has defined.
        report.problem(
            Check.PROVIDER_NOT_DEFINED, settings.service(), provider, null, null,
            "the provider " + provider + " is not defined: the broker has no definition of it and "
                + "the build gives no API file, so its calls are not validated.");
      }
    }
  }

  /**
   * The data this service flagged EXPECTED in the version of the environment (or the latest) must
   * still be in this build.
   */
  private void checkPromises(BrokerClient broker, JsonNode endpoints)
      throws BrokerException, UnreachableBrokerException {
    Optional<Resolved> previous =
        broker.resolveEndpoints(settings.service(), settings.environment());
    if (previous.isEmpty()) {
      return;
    }
    for (String problem : ExpectedFields.removed(previous.get().definition(), endpoints)) {
      report.problem(
          Check.BROKEN_CONTRACT, settings.service(), settings.service(), null,
          previous.get().describeVersion(), problem);
    }
  }

  /** The calls of the consumers to this service, written with its name or with its alias. */
  private void checkConsumers(BrokerClient broker, JsonNode endpoints, String alias)
      throws BrokerException, UnreachableBrokerException {
    for (Resolved consumer : broker.consumers(settings.service(), settings.environment())) {
      ClientDefinition definition;
      try {
        definition = Json.mapper().treeToValue(consumer.definition(), ClientDefinition.class);
      } catch (JsonProcessingException | IllegalArgumentException e) {
        report.problem(
            Check.BROKEN_CONTRACT, consumer.service(), settings.service(), null,
            consumer.describeVersion(), "the client definition of the consumer cannot be read");
        continue;
      }
      for (Call call : definition.calls()) {
        if (settings.service().equals(call.provider())
            || (alias != null && alias.equals(call.provider()))) {
          compare(
              call, endpoints, consumer.service(), settings.service(),
              consumer.describeVersion());
        }
      }
    }
  }

  private void compare(
      Call call, JsonNode document, String consumer, String provider, String version) {
    List<String> problems = ContractValidator.validate(call, document);
    if (problems.isEmpty()) {
      report.pass(
          Check.BROKEN_CONTRACT, consumer, provider, call.signature(), version,
          "the call matches");
    }
    for (String problem : problems) {
      report.problem(
          Check.BROKEN_CONTRACT, consumer, provider, call.signature(), version,
          problem + (call.location() == null ? "" : " (call at " + call.location() + ")"));
    }
  }

  private void unreachable(UnreachableBrokerException e) {
    report.problem(
        Check.UNREACHABLE_BROKER, settings.service(), null, null, null, e.getMessage());
    log.debug(e.getMessage());
  }

  private void send(BrokerClient broker) throws BrokerException {
    if (settings.token() == null) {
      log.warn(
          "The results are not sent to the broker: no team token (CONTRACTBROKER_TOKEN or "
              + "contractbroker.token).");
      return;
    }
    try {
      broker.postVerification(
          settings.service(),
          build.version(),
          new VerificationRun(settings.environment(), report.outcome(), report.findings()));
    } catch (UnreachableBrokerException e) {
      unreachable(e);
    }
  }

  private void conclude() throws ContractFailure {
    for (Finding finding : report.findings()) {
      switch (finding.status()) {
        case FAIL -> log.error(finding.toString());
        case WARN -> log.warn(finding.toString());
        case PASS -> log.debug(finding.toString());
      }
    }
    long failed = report.findings().stream().filter(f -> f.status() == Status.FAIL).count();
    long warned = report.findings().stream().filter(f -> f.status() == Status.WARN).count();
    long passed = report.findings().size() - failed - warned;
    log.info(
        "Contract verification: " + passed + " passed, " + warned + " warning(s), " + failed
            + " failure(s).");
    if (failed > 0) {
      throw new ContractFailure(
          "Contract verification failed with " + failed + " problem(s), listed above.");
    }
  }
}
