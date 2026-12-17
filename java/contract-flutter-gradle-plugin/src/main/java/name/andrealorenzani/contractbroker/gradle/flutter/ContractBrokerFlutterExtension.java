// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle.flutter;

import org.gradle.api.provider.Property;

/**
 * The block {@code contractBrokerFlutter}. Every setting is optional: what is not set here is read
 * by the command line from {@code contract_broker.yaml} at the root of the app. There is no setting
 * for the team token: the command line reads it from the environment variable {@code
 * CONTRACT_BROKER_TOKEN} only.
 */
public abstract class ContractBrokerFlutterExtension {
  /** The broker URL. */
  public abstract Property<String> getBroker();

  /** The environment the app is checked against. */
  public abstract Property<String> getEnvironment();

  /** {@code fail}, {@code warn} or {@code ignore}. */
  public abstract Property<String> getMode();

  /** The branch of this build, when the checkout cannot tell it. */
  public abstract Property<String> getCurrentBranch();

  /** The {@code dart} program; by default the one of the Flutter SDK of {@code local.properties}. */
  public abstract Property<String> getDartExecutable();

  /** Whether {@code test} verifies and {@code assembleRelease} publishes; true by default. */
  public abstract Property<Boolean> getAutomatic();

  /**
   * Switches every task and hook of the plugin off when true, which is the default; the build sets
   * it to false (property {@code contractbroker.skip}) to verify and publish.
   */
  public abstract Property<Boolean> getSkip();
}
