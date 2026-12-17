// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import name.andrealorenzani.contractbroker.client.BrokerAddress;
import name.andrealorenzani.contractbroker.client.TrustedCertificates;
import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.check.CheckMode;
import java.net.URI;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.BooleanSupplier;
import java.util.function.UnaryOperator;
import javax.net.ssl.SSLContext;

/**
 * The validated configuration of a build, the same for every build tool.
 *
 * @param brokerUrl the address of the broker
 * @param service the name of the service in the broker
 * @param environment the environment the build is checked against, or null
 * @param modes the mode of each check
 * @param publishBranch the only branch whose builds are published
 * @param publish whether publication is on
 * @param currentBranch the current branch when given, or null
 * @param token the team token, or null; it has no place in {@link #toString()}
 * @param externalProviders providers the build declares external
 * @param externalSwaggers provider name to the file with its API definition, those of the folder
 *     included
 * @param timeout longest wait for the broker
 * @param trust the TLS trust of the CA certificate files, or null for the JDK's
 */
public record Settings(
    URI brokerUrl,
    String service,
    String environment,
    Map<Check, CheckMode> modes,
    String publishBranch,
    boolean publish,
    String currentBranch,
    String token,
    Set<String> externalProviders,
    Map<String, String> externalSwaggers,
    Duration timeout,
    SSLContext trust) {

  /** The environment variable of the team token. */
  public static final String TOKEN_VARIABLE = "CONTRACTBROKER_TOKEN";

  /** The property of the team token. */
  public static final String TOKEN_PROPERTY = "contractbroker.token";

  /** The environment variable of the CA certificate files. */
  public static final String CA_VARIABLE = "CONTRACTBROKER_CA_CERTIFICATE";

  /** What a build tool was told, before it is checked. */
  public static final class Options {
    public String brokerUrl;
    public String service;
    public String environment;
    public String brokenContract = "fail";
    public String unannotatedCall = "fail";
    public String unresolvedCall = "fail";

    /** Retired: an undeclared provider is external. A value is ignored with a warning. */
    public String undeclaredProvider;

    public String unreachableBroker = "fail";
    public String publishBranch = "main";
    public boolean publish = true;
    public String currentBranch;
    public String token;
    public List<String> externalProviders;
    public Map<String, String> externalSwaggers;

    /** A folder of API files, each named after its provider. */
    public String externalSwaggerDirectory;

    public int timeoutSeconds = 30;

    /** One or more CA certificate files, separated by commas. */
    public String caCertificate;

    /** The directory relative paths start from. */
    public Path basedir;

    /** The environment variables; replaced by tests. */
    public UnaryOperator<String> environmentVariables = System::getenv;
  }

  /**
   * Checks the options.
   *
   * @param firstNote answers true once per build, for the note about plain HTTP
   * @throws ContractFailure when an option is wrong
   */
  public static Settings of(Options options, BuildLog log, BooleanSupplier firstNote)
      throws ContractFailure {
    Map<Check, CheckMode> modes = new EnumMap<>(Check.class);
    try {
      modes.put(Check.BROKEN_CONTRACT, CheckMode.parse(options.brokenContract));
      modes.put(Check.UNANNOTATED_CALL, CheckMode.parse(options.unannotatedCall));
      modes.put(Check.UNRESOLVED_CALL, CheckMode.parse(options.unresolvedCall));
      if (options.undeclaredProvider != null) {
        log.warn(
            "undeclaredProvider has no effect and can be removed: a provider that nothing "
                + "declares is treated as external.");
      }
      modes.put(Check.UNREACHABLE_BROKER, CheckMode.parse(options.unreachableBroker));
      // Not a setting: a provider that nothing defines is a warning, never a failure.
      modes.put(Check.PROVIDER_NOT_DEFINED, CheckMode.WARN);
      URI broker = BrokerAddress.parse(options.brokerUrl);
      if (BrokerAddress.isPlainLoopback(broker) && firstNote.getAsBoolean()) {
        log.info(
            "The team token travels without encryption on this machine (plain http:// to "
                + BrokerAddress.PLAIN_HOST
                + "). Use https:// with caCertificate when you can.");
      }
      return new Settings(
          broker,
          options.service,
          options.environment,
          modes,
          options.publishBranch,
          options.publish,
          options.currentBranch,
          options.token == null || options.token.isBlank() ? null : options.token,
          options.externalProviders == null
              ? new HashSet<>()
              : new HashSet<>(options.externalProviders),
          ExternalFolder.merge(
              options.basedir, options.externalSwaggerDirectory, options.externalSwaggers, log),
          Duration.ofSeconds(Math.max(1, options.timeoutSeconds)),
          trust(options));
    } catch (IllegalArgumentException e) {
      throw new ContractFailure(e.getMessage());
    }
  }

  /**
   * The trust of the CA certificate files, or null when none is given. The files are separated by
   * commas; a relative one starts from the project directory.
   */
  private static SSLContext trust(Options options) {
    String given =
        options.caCertificate == null || options.caCertificate.isBlank()
            ? options.environmentVariables.apply(CA_VARIABLE)
            : options.caCertificate;
    if (given == null) {
      return null;
    }
    List<Path> files = new ArrayList<>();
    for (String part : given.split(",")) {
      if (!part.isBlank()) {
        files.add(options.basedir.resolve(part.trim()));
      }
    }
    return files.isEmpty() ? null : TrustedCertificates.with(files);
  }

  /** The mode of a check. */
  public CheckMode mode(Check check) {
    return modes.getOrDefault(check, CheckMode.FAIL);
  }

  /** Whether the build declares the provider to be outside the organisation. */
  public boolean declaresExternal(String provider) {
    return externalProviders.contains(provider) || externalSwaggers.containsKey(provider);
  }

  @Override
  public String toString() {
    return "Settings[service=" + service + ", environment=" + environment + ", broker="
        + brokerUrl + "]";
  }
}
