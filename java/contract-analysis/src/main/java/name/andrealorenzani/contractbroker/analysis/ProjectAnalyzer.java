// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import com.fasterxml.jackson.databind.node.ObjectNode;
import name.andrealorenzani.contractbroker.analysis.clients.ClientAnalyzer;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;

/** The static analysis of a built project: what it exposes and what it calls. */
public final class ProjectAnalyzer {
  private ProjectAnalyzer() {}

  private static final String SERVICE_NAME =
      "name/andrealorenzani/contractbroker/ContractServiceName";

  /**
   * The endpoint definition, the client definition, the problems met and the alias declared with
   * {@code @ContractServiceName}, or null.
   */
  public record Result(
      ObjectNode endpoints, ClientDefinition clients, List<String> warnings, String alias) {}

  /**
   * Analyses a project without running any of its code.
   *
   * @param classesDirectory compiled classes and configuration files
   * @param classpath the compile classpath
   */
  public static Result analyse(
      Path classesDirectory, List<Path> classpath, String service, String version)
      throws AnalysisException {
    return analyse(List.of(classesDirectory), classpath, service, version);
  }

  /**
   * As {@link #analyse(Path, List, String, String)}, for builds with several output directories,
   * such as one per language and one for the resources.
   */
  public static Result analyse(
      List<Path> classesDirectories, List<Path> classpath, String service, String version)
      throws AnalysisException {
    try (ProjectClasses classes = ProjectClasses.open(classesDirectories, classpath)) {
      ApplicationConfig config = ApplicationConfig.load(classesDirectories);
      ClientAnalyzer.Result calls = ClientAnalyzer.analyse(classes, config);
      ObjectNode endpoints =
          new EndpointExtractor(classes, config).extract(service, version, calls.rest());
      List<String> warnings = new ArrayList<>(config.warnings());
      warnings.addAll(classes.warnings());
      warnings.addAll(calls.warnings());
      return new Result(
          endpoints,
          ClientDefinition.of(service, version, calls.calls(), calls.unresolved()),
          warnings,
          alias(classes));
    } catch (RuntimeException e) {
      // Damaged signatures and the like surface as unchecked exceptions of the parsers.
      throw new AnalysisException("the analysis failed: " + e, e);
    }
  }

  /** The alias of the one annotated class of the project; a build has at most one. */
  private static String alias(ProjectClasses classes) throws AnalysisException {
    String alias = null;
    String owner = null;
    for (ClassNode node : classes.project()) {
      Optional<AnnotationNode> found = Annotations.find(Annotations.of(node), SERVICE_NAME);
      if (found.isEmpty()) {
        continue;
      }
      if (owner != null) {
        throw new AnalysisException(
            "@ContractServiceName is on more than one class: "
                + owner.replace('/', '.') + " and " + node.name.replace('/', '.'),
            null);
      }
      owner = node.name;
      alias =
          Annotations.string(found.get(), "value")
              .orElseThrow(
                  () -> new AnalysisException("@ContractServiceName has an empty name", null));
    }
    return alias;
  }
}
