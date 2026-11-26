// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static org.junit.jupiter.api.Assertions.assertEquals;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Param;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Collectors;

final class AnalysisSupport {
  private AnalysisSupport() {}

  static ProjectAnalyzer.Result analyse(FixtureProject project, Path directory)
      throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project.compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals(List.of(), result.warnings());
    return result;
  }

  /** One line per call: method, path, query names, provider. */
  static String describe(Call call) {
    String query =
        call.queryParams().stream().map(Param::name).collect(Collectors.joining("&"));
    return call.method() + " " + call.path() + (query.isEmpty() ? "" : "?" + query) + " -> "
        + call.provider();
  }

  static List<String> calls(ProjectAnalyzer.Result result) {
    return result.clients().calls().stream().map(AnalysisSupport::describe).sorted().toList();
  }

  static List<String> unresolved(ProjectAnalyzer.Result result) {
    return result.clients().unresolved().stream()
        .map(u -> u.location().method() + ": " + u.reason())
        .sorted()
        .toList();
  }

  /** The call made by the method. */
  static Call call(ProjectAnalyzer.Result result, String method) {
    List<Call> found =
        result.clients().calls().stream()
            .filter(c -> c.location().method().equals(method))
            .toList();
    assertEquals(
        1,
        found.size(),
        method + ": " + result.clients().calls() + " / " + result.clients().unresolved());
    return found.get(0);
  }

  static Unresolved failure(ProjectAnalyzer.Result result, String method) {
    List<Unresolved> found =
        result.clients().unresolved().stream()
            .filter(c -> c.location().method().equals(method))
            .toList();
    assertEquals(
        1,
        found.size(),
        method + ": " + result.clients().calls() + " / " + result.clients().unresolved());
    return found.get(0);
  }

  static String schema(List<Param> params, String name) {
    return params.stream()
        .filter(p -> p.name().equals(name))
        .map(p -> p.schema().toString())
        .findFirst()
        .orElse("absent");
  }
}
