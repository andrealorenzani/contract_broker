// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import org.gradle.api.provider.ListProperty;
import org.gradle.api.provider.MapProperty;
import org.gradle.api.provider.Property;

/**
 * The block {@code contractBroker} of a build script, with the settings of the Maven plugin. The
 * team token has no place here: it comes from the environment or a property of the user.
 */
public abstract class ContractBrokerExtension {
  /** The URL of the broker. */
  public abstract Property<String> getBrokerUrl();

  /** The name of this service in the broker; the project name by default. */
  public abstract Property<String> getServiceName();

  /** The environment the build is checked against. */
  public abstract Property<String> getEnvironment();

  /** Mode of a broken contract: fail, warn or ignore. */
  public abstract Property<String> getBrokenContract();

  /** Mode of a call without provider name. */
  public abstract Property<String> getUnannotatedCall();

  /** Mode of a call that cannot be read. */
  public abstract Property<String> getUnresolvedCall();

  /** Retired and without effect: an undeclared provider is external. */
  public abstract Property<String> getUndeclaredProvider();

  /** Mode of a broker that cannot be reached. */
  public abstract Property<String> getUnreachableBroker();

  /** The only branch whose builds are published. */
  public abstract Property<String> getPublishBranch();

  /** Switches publication off when false. */
  public abstract Property<Boolean> getPublish();

  /** The current branch, when it cannot be read from .git/HEAD. */
  public abstract Property<String> getBranch();

  /** Providers outside the organisation. */
  public abstract ListProperty<String> getExternalProviders();

  /** API files of external providers: provider name to file path. */
  public abstract MapProperty<String, String> getExternalSwaggers();

  /**
   * A folder inside the project with API files of external providers, each named after its
   * provider.
   */
  public abstract Property<String> getExternalSwaggerDirectory();

  /** Longest wait for the broker, in seconds. */
  public abstract Property<Integer> getTimeoutSeconds();

  /** CA certificate files, separated by commas, trusted besides those of the JDK. */
  public abstract Property<String> getCaCertificate();

  /**
   * Switches both tasks off when true, which is the default; the build sets it to false (property
   * {@code contractbroker.skip}) to publish and verify.
   */
  public abstract Property<Boolean> getSkip();
}
