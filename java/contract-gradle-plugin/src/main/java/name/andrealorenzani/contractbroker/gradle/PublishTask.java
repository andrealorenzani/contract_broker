// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.ContractError;
import name.andrealorenzani.contractbroker.runner.ContractFailure;
import name.andrealorenzani.contractbroker.runner.PublishRunner;
import name.andrealorenzani.contractbroker.runner.Settings;
import org.gradle.work.DisableCachingByDefault;

/** The task {@code contractBrokerPublish}. */
@DisableCachingByDefault(because = "the result depends on the broker")
public abstract class PublishTask extends ContractBrokerTask {
  @Override
  void run(Settings settings, Build build, BuildLog log) throws ContractError, ContractFailure {
    new PublishRunner(settings, build, log).run();
  }
}
