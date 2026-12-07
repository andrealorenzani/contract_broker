// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import name.andrealorenzani.contractbroker.analysis.AnalysisException;
import name.andrealorenzani.contractbroker.analysis.ProjectAnalyzer;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.nio.file.Path;
import java.util.List;

/**
 * The built project that is published or verified.
 *
 * @param version the version the build tool gives the project
 * @param basedir the project directory
 * @param classes the compiled classes and resources of the project
 * @param classpath what the project was compiled against
 */
public record Build(String version, Path basedir, List<Path> classes, List<Path> classpath) {

  /** Analyses the build and marks the providers the build tool declares external. */
  ProjectAnalyzer.Result analyse(Settings settings, BuildLog log) throws ContractError {
    ProjectAnalyzer.Result result;
    try {
      result = ProjectAnalyzer.analyse(classes, classpath, settings.service(), version);
    } catch (AnalysisException e) {
      throw new ContractError(e.getMessage(), e);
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
