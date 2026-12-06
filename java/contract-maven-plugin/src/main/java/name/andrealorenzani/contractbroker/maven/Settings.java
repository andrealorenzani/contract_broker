// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.core.check.Check;
import name.andrealorenzani.contractbroker.core.check.CheckMode;
import java.net.URI;
import java.time.Duration;
import java.util.Map;
import java.util.Set;
import javax.net.ssl.SSLContext;

/**
 * The validated configuration of a goal.
 *
 * @param token the team token, or null; it has no place in {@link #toString()}
 * @param trust the TLS trust of the CA certificate file, or null for the JDK's
 * @param externalProviders providers the POM declares external
 * @param externalSwaggers provider name to the file with its API definition
 */
record Settings(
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

  CheckMode mode(Check check) {
    return modes.getOrDefault(check, CheckMode.FAIL);
  }

  /** Whether the POM declares the provider to be outside the organisation. */
  boolean declaresExternal(String provider) {
    return externalProviders.contains(provider) || externalSwaggers.containsKey(provider);
  }

  @Override
  public String toString() {
    return "Settings[service=" + service + ", environment=" + environment + ", broker="
        + brokerUrl + "]";
  }
}
