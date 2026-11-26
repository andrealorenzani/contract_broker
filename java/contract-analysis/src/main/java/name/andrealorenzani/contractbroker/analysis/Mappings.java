// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.MethodNode;

/** The mapping and parameter annotations of Spring, shared by servers and clients. */
public final class Mappings {
  /** Package of the Spring MVC annotations. */
  public static final String WEB = "org/springframework/web/bind/annotation/";

  /** Package of the HTTP interface annotations. */
  public static final String EXCHANGE = "org/springframework/web/service/annotation/";

  private static final List<String> VERBS = List.of("Get", "Post", "Put", "Delete", "Patch");

  private Mappings() {}

  /**
   * A mapping annotation. No method means any method; no path means the empty path.
   *
   * @param params static query parameters ({@code name=value})
   * @param headers static headers ({@code name=value})
   */
  public record Mapping(
      List<String> methods, List<String> paths, List<String> params, List<String> headers) {}

  /** The Spring MVC mapping among the annotations. */
  public static Optional<Mapping> web(List<AnnotationNode> annotations) {
    return read(annotations, WEB, "RequestMapping", "Mapping", "path");
  }

  /** The HTTP interface mapping among the annotations. */
  public static Optional<Mapping> exchange(List<AnnotationNode> annotations) {
    return read(annotations, EXCHANGE, "HttpExchange", "Exchange", "url");
  }

  private static Optional<Mapping> read(
      List<AnnotationNode> annotations,
      String packageName,
      String general,
      String suffix,
      String pathAttribute) {
    for (AnnotationNode annotation : annotations) {
      List<String> methods = null;
      if (annotation.desc.equals("L" + packageName + general + ";")) {
        methods = Annotations.strings(annotation, "method");
      }
      for (String verb : VERBS) {
        if (annotation.desc.equals("L" + packageName + verb + suffix + ";")) {
          methods = List.of(verb.toUpperCase(java.util.Locale.ROOT));
        }
      }
      if (methods != null) {
        List<String> paths = new ArrayList<>(Annotations.strings(annotation, pathAttribute));
        if (paths.isEmpty()) {
          paths.addAll(Annotations.strings(annotation, "value"));
        }
        return Optional.of(
            new Mapping(
                methods.stream().filter(m -> !m.isEmpty()).toList(),
                paths,
                Annotations.strings(annotation, "params"),
                Annotations.strings(annotation, "headers")));
      }
    }
    return Optional.empty();
  }

  /** The parts of paths joined with single slashes, without variable patterns. */
  public static String join(String... parts) {
    String path = "/" + String.join("/", parts);
    path = path.replaceAll("/{2,}", "/");
    // {id:[0-9]+} becomes {id} and {*rest} becomes {rest}.
    path = path.replaceAll("\\{\\*?([^{}:/]+):(?:[^{}]|\\{[^{}]*})*}", "{$1}");
    path = path.replace("{*", "{");
    return path.length() > 1 && path.endsWith("/") ? path.substring(0, path.length() - 1) : path;
  }

  /** The name of a parameter, from the class file when it was kept. */
  public static String parameterName(MethodNode method, int index) {
    if (method.parameters != null && index < method.parameters.size()) {
      return method.parameters.get(index).name;
    }
    if (method.localVariables != null) {
      org.objectweb.asm.Type[] types = org.objectweb.asm.Type.getArgumentTypes(method.desc);
      int slot = (method.access & org.objectweb.asm.Opcodes.ACC_STATIC) != 0 ? 0 : 1;
      for (int i = 0; i < index; i++) {
        slot += types[i].getSize();
      }
      for (var variable : method.localVariables) {
        if (variable.index == slot) {
          return variable.name;
        }
      }
    }
    return "p" + index;
  }
}
