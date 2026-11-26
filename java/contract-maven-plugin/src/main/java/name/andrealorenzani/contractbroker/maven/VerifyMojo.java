// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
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
  void run(Settings settings, Build build)
      throws MojoExecutionException, MojoFailureException {
    new VerifyRunner(settings, build, getLog()).run();
  }
}
