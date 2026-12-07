// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import java.util.ArrayList;
import java.util.List;
import org.objectweb.asm.tree.ClassNode;

/**
 * What the compiled classes of Kotlin say differently from those of Java. Everything needed is in
 * the class files themselves: the generic signatures and the annotations of the compiler.
 */
final class Kotlin {
  // Joined at run time: the shaded jars relocate some packages and would rewrite the constants.
  private static final String PACKAGE = String.join("", "kot", "lin/");

  static final String UNIT = PACKAGE + "Unit";
  static final String FLOW = String.join("", "kot", "linx/coroutines/flow/Flow");
  static final String JETBRAINS = "org/jetbrains/annotations/";
  static final String NULLABLE = JETBRAINS + "Nullable";

  private static final String CONTINUATION = PACKAGE + "coroutines/Continuation";

  private Kotlin() {}

  static boolean isKotlin(ClassNode node) {
    return Annotations.has(Annotations.of(node), PACKAGE + "Metadata");
  }

  /**
   * The types a method has in the source: a {@code suspend} function takes a {@code
   * Continuation<T>} last and returns {@code Object} in the class file, and returns {@code T} in
   * Kotlin.
   */
  static TypeRef.Method method(TypeRef.Method compiled) {
    List<TypeRef> parameters = compiled.parameters();
    int last = parameters.size() - 1;
    if (last < 0
        || !parameters.get(last).name().equals(CONTINUATION)
        || !compiled.result().equals(TypeRef.OBJECT)) {
      return compiled;
    }
    return new TypeRef.Method(
        new ArrayList<>(parameters.subList(0, last)), parameters.get(last).arg(0));
  }
}
