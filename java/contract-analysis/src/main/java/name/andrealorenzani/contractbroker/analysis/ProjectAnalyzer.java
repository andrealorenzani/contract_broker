// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import com.fasterxml.jackson.databind.node.ObjectNode;
import name.andrealorenzani.contractbroker.analysis.clients.ClientAnalyzer;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** The static analysis of a built project: what it exposes and what it calls. */
public final class ProjectAnalyzer {
  private ProjectAnalyzer() {}

  /** The endpoint definition, the client definition and the problems met. */
  public record Result(ObjectNode endpoints, ClientDefinition clients, List<String> warnings) {}

  /**
   * Analyses a project without running any of its code.
   *
   * @param classesDirectory compiled classes and configuration files
   * @param classpath the compile classpath
   */
  public static Result analyse(
      Path classesDirectory, List<Path> classpath, String service, String version)
      throws AnalysisException {
    try (ProjectClasses classes = ProjectClasses.open(classesDirectory, classpath)) {
      ApplicationConfig config = ApplicationConfig.load(classesDirectory);
      ObjectNode endpoints = new EndpointExtractor(classes, config).extract(service, version);
      ClientAnalyzer.Result calls = ClientAnalyzer.analyse(classes, config);
      List<String> warnings = new ArrayList<>(config.warnings());
      warnings.addAll(classes.warnings());
      warnings.addAll(calls.warnings());
      return new Result(
          endpoints,
          ClientDefinition.of(service, version, calls.calls(), calls.unresolved()),
          warnings);
    } catch (RuntimeException e) {
      // Damaged signatures and the like surface as unchecked exceptions of the parsers.
      throw new AnalysisException("the analysis failed: " + e, e);
    }
  }
}
