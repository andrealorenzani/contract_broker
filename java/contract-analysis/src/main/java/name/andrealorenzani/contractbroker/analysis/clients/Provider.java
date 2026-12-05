// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Annotations;
import java.util.List;
import java.util.Optional;
import org.objectweb.asm.tree.AnnotationNode;

/** The provider written with {@code @ContractProvider}: name, kind and severity. */
record Provider(String name, boolean external, String severity) {
  static final String ANNOTATION = "name/andrealorenzani/contractbroker/ContractProvider";

  static Optional<Provider> of(List<AnnotationNode> annotations) {
    return Annotations.find(annotations, ANNOTATION)
        .flatMap(
            a ->
                Annotations.string(a, "value")
                    .map(
                        name ->
                            new Provider(
                                name, Annotations.flag(a, "external", false), severity(a))));
  }

  /** An enum value is written in the bytecode as its type and its name. */
  private static String severity(AnnotationNode annotation) {
    return Annotations.value(annotation, "severity") instanceof String[] value ? value[1] : "HIGH";
  }

  /** How the definition says the name was given. */
  String source() {
    return external ? "external" : "annotation";
  }

  /** The object with this provider, unless it already has one. */
  Obj applyTo(Obj client) {
    return client.field("provider") != null
        ? client
        : client
            .with("provider", new Value.Constant(name))
            .with("external", new Value.Constant(external))
            .with("severity", new Value.Constant(severity));
  }

  static Optional<Provider> of(Obj client) {
    if (client == null || Value.string(client.field("provider")) == null) {
      return Optional.empty();
    }
    boolean external =
        client.field("external") instanceof Value.Constant c && Boolean.TRUE.equals(c.value());
    String severity = Value.string(client.field("severity"));
    return Optional.of(
        new Provider(
            Value.string(client.field("provider")),
            external,
            severity == null ? "HIGH" : severity));
  }
}
