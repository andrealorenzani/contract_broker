// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.MethodNode;

/** Reading annotations from the bytecode, whatever their retention. */
public final class Annotations {
  private Annotations() {}

  /** All annotations of a class. */
  public static List<AnnotationNode> of(ClassNode node) {
    return join(node.visibleAnnotations, node.invisibleAnnotations);
  }

  /** All annotations of a method. */
  public static List<AnnotationNode> of(MethodNode node) {
    return join(node.visibleAnnotations, node.invisibleAnnotations);
  }

  /** All annotations of a field. */
  public static List<AnnotationNode> of(FieldNode node) {
    return join(node.visibleAnnotations, node.invisibleAnnotations);
  }

  /** All annotations of a parameter, counted from zero. */
  public static List<AnnotationNode> ofParameter(MethodNode method, int index) {
    int parameters = org.objectweb.asm.Type.getArgumentTypes(method.desc).length;
    return join(
        at(method.visibleParameterAnnotations, index, parameters),
        at(method.invisibleParameterAnnotations, index, parameters));
  }

  private static List<AnnotationNode> at(List<AnnotationNode>[] lists, int index, int parameters) {
    if (lists == null) {
      return null;
    }
    // Compilers may leave synthetic leading parameters out of the annotation table.
    int position = index - (parameters - lists.length);
    return position >= 0 && position < lists.length ? lists[position] : null;
  }

  /** Both lists, either of which may be null. */
  public static List<AnnotationNode> join(
      List<AnnotationNode> visible, List<AnnotationNode> invisible) {
    List<AnnotationNode> all = new ArrayList<>();
    if (visible != null) {
      all.addAll(visible);
    }
    if (invisible != null) {
      all.addAll(invisible);
    }
    return all;
  }

  /** The annotation of a type, given by its internal name. */
  public static Optional<AnnotationNode> find(List<AnnotationNode> annotations, String type) {
    String descriptor = "L" + type + ";";
    return annotations.stream().filter(a -> a.desc.equals(descriptor)).findFirst();
  }

  /** Whether any of the types is present. */
  public static boolean has(List<AnnotationNode> annotations, String... types) {
    for (String type : types) {
      if (find(annotations, type).isPresent()) {
        return true;
      }
    }
    return false;
  }

  /** The raw value of an attribute, or null when it is not written. */
  public static Object value(AnnotationNode annotation, String name) {
    if (annotation.values != null) {
      for (int i = 0; i + 1 < annotation.values.size(); i += 2) {
        if (annotation.values.get(i).equals(name)) {
          return annotation.values.get(i + 1);
        }
      }
    }
    return null;
  }

  /** The strings of an attribute that is a string or an array; enum constants give their name. */
  public static List<String> strings(AnnotationNode annotation, String name) {
    List<String> result = new ArrayList<>();
    collect(value(annotation, name), result);
    return result;
  }

  private static void collect(Object value, List<String> into) {
    if (value instanceof String text) {
      into.add(text);
    } else if (value instanceof String[] constant) {
      into.add(constant[1]);
    } else if (value instanceof List<?> list) {
      list.forEach(item -> collect(item, into));
    }
  }

  /** The first non-empty string among the attributes. */
  public static Optional<String> string(AnnotationNode annotation, String... names) {
    for (String name : names) {
      for (String text : strings(annotation, name)) {
        if (!text.isEmpty()) {
          return Optional.of(text);
        }
      }
    }
    return Optional.empty();
  }

  /** A boolean attribute with its default. */
  public static boolean flag(AnnotationNode annotation, String name, boolean otherwise) {
    return value(annotation, name) instanceof Boolean flag ? flag : otherwise;
  }
}
