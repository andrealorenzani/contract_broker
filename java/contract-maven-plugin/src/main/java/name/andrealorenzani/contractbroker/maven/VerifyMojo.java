// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.runner.Build;
import name.andrealorenzani.contractbroker.runner.BuildLog;
import name.andrealorenzani.contractbroker.runner.ContractError;
import name.andrealorenzani.contractbroker.runner.ContractFailure;
import name.andrealorenzani.contractbroker.runner.VerifyRunner;
import name.andrealorenzani.contractbroker.runner.Settings;
import org.apache.maven.plugins.annotations.LifecyclePhase;
import org.apache.maven.plugins.annotations.Mojo;
import org.apache.maven.plugins.annotations.ResolutionScope;

/** Checks the contracts of the project against the broker, without starting any application. */
@Mojo(
    name = "verify",
    defaultPhase = LifecyclePhase.TEST,
    requiresDependencyResolution = ResolutionScope.COMPILE_PLUS_RUNTIME,
    threadSafe = true)
public class VerifyMojo extends AbstractContractMojo {
  @Override
  void run(Settings settings, Build build, BuildLog log) throws ContractError, ContractFailure {
    new VerifyRunner(settings, build, log).run();
  }
}
