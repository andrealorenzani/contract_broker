// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodNode;

/**
 * The classes of the analysed project and of its classpath, read as bytes with ASM. No class is
 * ever loaded, so none of the project's code runs.
 */
public final class ProjectClasses implements AutoCloseable {
  /** Larger class files do not exist in real builds; they are not read. */
  private static final int MAX_CLASS_BYTES = 8 * 1024 * 1024;

  private final Map<String, ClassNode> project = new LinkedHashMap<>();
  private final Map<String, Optional<ClassNode>> others = new HashMap<>();
  private final List<Path> directories = new ArrayList<>();
  private final List<ZipFile> jars = new ArrayList<>();
  private final List<String> warnings = new ArrayList<>();
  private final List<Path> roots = new ArrayList<>();

  private ProjectClasses() {}

  /**
   * Reads every class of the output directory and opens the classpath.
   *
   * @param classesDirectory the compiled classes of the project
   * @param classpath jars and directories of the dependencies
   */
  public static ProjectClasses open(Path classesDirectory, Collection<Path> classpath)
      throws AnalysisException {
    return open(List.of(classesDirectory), classpath);
  }

  /**
   * Reads every class of the output directories and opens the classpath.
   *
   * @param classesDirectories the compiled classes and resources of the project
   * @param classpath jars and directories of the dependencies
   */
  public static ProjectClasses open(List<Path> classesDirectories, Collection<Path> classpath)
      throws AnalysisException {
    ProjectClasses classes = new ProjectClasses();
    try {
      for (Path directory : classesDirectories) {
        if (Files.isDirectory(directory)) {
          classes.roots.add(directory);
          classes.readProject(directory);
        }
      }
      for (Path entry : classpath) {
        if (Files.isDirectory(entry)) {
          classes.directories.add(entry);
        } else if (Files.isRegularFile(entry) && entry.toString().endsWith(".jar")) {
          classes.jars.add(new ZipFile(entry.toFile()));
        }
      }
    } catch (IOException | UncheckedIOException e) {
      classes.close();
      throw new AnalysisException("cannot read the classes: " + e.getMessage(), e);
    }
    return classes;
  }

  private void readProject(Path root) throws IOException {
    List<Path> files;
    try (Stream<Path> walk = Files.walk(root)) {
      files =
          walk.filter(path -> path.toString().endsWith(".class"))
              .filter(path -> !path.endsWith("module-info.class"))
              .sorted()
              .toList();
    }
    for (Path file : files) {
      if (Files.size(file) > MAX_CLASS_BYTES) {
        warnings.add("skipped, too large: " + file);
        continue;
      }
      parse(Files.readAllBytes(file), file.toString())
          .ifPresent(node -> project.put(node.name, node));
    }
  }

  private Optional<ClassNode> parse(byte[] bytes, String origin) {
    try {
      ClassNode node = new ClassNode();
      new ClassReader(bytes).accept(node, ClassReader.SKIP_FRAMES);
      return Optional.of(node);
    } catch (RuntimeException e) {
      // ASM rejects damaged files and unknown class versions with unchecked exceptions.
      warnings.add("cannot read the class " + origin + ": " + e);
      return Optional.empty();
    }
  }

  /** The directories of the compiled classes and resources of the project that exist. */
  public List<Path> directories() {
    return roots;
  }

  /** The classes of the project, by internal name order. */
  public Collection<ClassNode> project() {
    return project.values();
  }

  /** Whether the class belongs to the project. */
  public boolean isProject(String internalName) {
    return project.containsKey(internalName);
  }

  /** A class of the project or of the classpath. JDK classes are not read. */
  public Optional<ClassNode> find(String internalName) {
    ClassNode own = project.get(internalName);
    if (own != null) {
      return Optional.of(own);
    }
    Optional<ClassNode> known = others.get(internalName);
    if (known == null) {
      known = load(internalName);
      others.put(internalName, known);
    }
    return known;
  }

  private Optional<ClassNode> load(String internalName) {
    String file = internalName + ".class";
    if (internalName.contains("..") || internalName.startsWith("/")) {
      return Optional.empty();
    }
    try {
      for (Path directory : directories) {
        Path candidate = directory.resolve(file);
        if (Files.isRegularFile(candidate) && Files.size(candidate) <= MAX_CLASS_BYTES) {
          return parse(Files.readAllBytes(candidate), candidate.toString());
        }
      }
      for (ZipFile jar : jars) {
        ZipEntry entry = jar.getEntry(file);
        if (entry != null && entry.getSize() <= MAX_CLASS_BYTES) {
          try (InputStream stream = jar.getInputStream(entry)) {
            return parse(stream.readNBytes(MAX_CLASS_BYTES), jar.getName() + "!" + file);
          }
        }
      }
    } catch (IOException e) {
      warnings.add("cannot read the class " + internalName + ": " + e);
    }
    return Optional.empty();
  }

  /** The method of a class or of its superclasses. */
  public Optional<Member> method(String owner, String name, String descriptor) {
    String current = owner;
    while (current != null) {
      Optional<ClassNode> node = find(current);
      if (node.isEmpty()) {
        break;
      }
      for (MethodNode method : node.get().methods) {
        if (method.name.equals(name) && method.desc.equals(descriptor)) {
          return Optional.of(new Member(node.get(), method));
        }
      }
      current = node.get().superName;
    }
    return Optional.empty();
  }

  /** A method with the class that declares it. */
  public record Member(ClassNode owner, MethodNode method) {
    /** A key unique among the methods. */
    public String key() {
      return owner.name + "." + method.name + method.desc;
    }
  }

  /** Problems met while reading classes. */
  public List<String> warnings() {
    return warnings;
  }

  @Override
  public void close() {
    for (ZipFile jar : jars) {
      try {
        jar.close();
      } catch (IOException e) {
        warnings.add("cannot close " + jar.getName() + ": " + e);
      }
    }
    jars.clear();
  }
}
