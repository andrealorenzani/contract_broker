// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.ContractError;
import name.andrealorenzani.contractbroker.runner.ContractFailure;
import name.andrealorenzani.contractbroker.runner.PublishRunner;
import name.andrealorenzani.contractbroker.runner.Settings;
import org.apache.maven.plugins.annotations.LifecyclePhase;
import org.apache.maven.plugins.annotations.Mojo;
import org.apache.maven.plugins.annotations.ResolutionScope;

/**
 * Publishes the endpoint definition and the client definition of the built project, and the API
 * files of its external providers.
 */
@Mojo(
    name = "publish",
    defaultPhase = LifecyclePhase.PACKAGE,
    requiresDependencyResolution = ResolutionScope.COMPILE_PLUS_RUNTIME,
    threadSafe = true)
public class PublishMojo extends AbstractContractMojo {
  @Override
  void run(Settings settings, Build build, BuildLog log) throws ContractError, ContractFailure {
    new PublishRunner(settings, build, log).run();
  }
}
