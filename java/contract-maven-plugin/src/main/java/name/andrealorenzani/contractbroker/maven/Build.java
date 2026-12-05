// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.analysis.AnalysisException;
import name.andrealorenzani.contractbroker.analysis.ProjectAnalyzer;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.nio.file.Path;
import java.util.List;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.logging.Log;

/** The built project that a goal works on. */
record Build(String version, Path basedir, Path classes, List<Path> classpath) {

  /** Analyses the build and marks the providers the POM declares external. */
  ProjectAnalyzer.Result analyse(Settings settings, Log log) throws MojoExecutionException {
    ProjectAnalyzer.Result result;
    try {
      result = ProjectAnalyzer.analyse(classes, classpath, settings.service(), version);
    } catch (AnalysisException e) {
      throw new MojoExecutionException(e.getMessage(), e);
    }
    result.warnings().forEach(log::warn);
    ClientDefinition found = result.clients();
    List<Call> calls =
        found.calls().stream()
            .map(
                c ->
                    c.provider() != null
                            && !"external".equals(c.providerSource())
                            && settings.declaresExternal(c.provider())
                        ? c.withProvider(c.provider(), "pom")
                        : c)
            .toList();
    log.info(
        "Analysis: " + result.endpoints().path("paths").size() + " endpoint path(s), "
            + calls.size() + " outgoing call(s), " + found.unresolved().size() + " unresolved");
    return new ProjectAnalyzer.Result(
        result.endpoints(),
        ClientDefinition.of(found.service(), found.version(), calls, found.unresolved()),
        result.warnings(),
        result.alias());
  }
}
