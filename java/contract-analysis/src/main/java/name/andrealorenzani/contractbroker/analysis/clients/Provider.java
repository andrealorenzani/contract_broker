// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Annotations;
import java.util.List;
import java.util.Optional;
import org.objectweb.asm.tree.AnnotationNode;

/** The provider name written with {@code @ContractProvider}. */
record Provider(String name, boolean external) {
  static final String ANNOTATION = "name/andrealorenzani/contractbroker/ContractProvider";

  static Optional<Provider> of(List<AnnotationNode> annotations) {
    return Annotations.find(annotations, ANNOTATION)
        .flatMap(
            a ->
                Annotations.string(a, "value")
                    .map(name -> new Provider(name, Annotations.flag(a, "external", false))));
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
            .with("external", new Value.Constant(external));
  }

  static Optional<Provider> of(Obj client) {
    if (client == null || Value.string(client.field("provider")) == null) {
      return Optional.empty();
    }
    boolean external =
        client.field("external") instanceof Value.Constant c && Boolean.TRUE.equals(c.value());
    return Optional.of(new Provider(Value.string(client.field("provider")), external));
  }
}
