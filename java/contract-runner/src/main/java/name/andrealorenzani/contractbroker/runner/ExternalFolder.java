// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * The folder of API files of {@code externalSwaggerDirectory}: every {@code .json}, {@code .yaml}
 * and {@code .yml} file in it is the file of the provider it is named after. Files declared one by
 * one in {@code externalSwaggers} win over it.
 */
final class ExternalFolder {
  private static final Pattern PROVIDER = Pattern.compile("[A-Za-z0-9][A-Za-z0-9._-]{0,99}");
  private static final List<String> EXTENSIONS = List.of(".json", ".yaml", ".yml");

  private ExternalFolder() {}

  /**
   * The declared files with those of the folder, as paths relative to the project directory.
   *
   * @param folder the folder as the build writes it, or null or blank for none
   * @throws ContractFailure when the folder cannot be used: nothing outside the project is read
   */
  static Map<String, String> merge(
      Path basedir, String folder, Map<String, String> declared, BuildLog log)
      throws ContractFailure {
    Map<String, String> files = new HashMap<>(declared == null ? Map.of() : declared);
    if (folder != null && !folder.isBlank()) {
      for (var file : read(basedir, folder.trim(), log).entrySet()) {
        files.putIfAbsent(file.getKey(), file.getValue());
      }
    }
    return files;
  }

  private static Map<String, String> read(Path basedir, String folder, BuildLog log)
      throws ContractFailure {
    String named = "externalSwaggerDirectory " + folder;
    try {
      Path relative = Path.of(folder).normalize();
      if (relative.isAbsolute() || relative.startsWith("..")) {
        throw new ContractFailure(named + " must be a folder inside the project directory");
      }
      Path project = basedir.toRealPath();
      Path directory = project.resolve(relative);
      if (!Files.isDirectory(directory)) {
        throw new ContractFailure(named + " is not a folder");
      }
      inside(project, directory, named);
      List<Path> entries;
      try (Stream<Path> list = Files.list(directory)) {
        // A stable order makes the log and a failure the same on every build.
        entries = list.sorted().toList();
      }
      Map<String, String> files = new TreeMap<>();
      for (Path entry : entries) {
        String name = entry.getFileName().toString();
        String provider = provider(name);
        if (provider == null || !Files.isRegularFile(entry)) {
          continue;
        }
        if (!PROVIDER.matcher(provider).matches()) {
          log.warn(named + ": " + name + " is not named after a provider and is not read");
          continue;
        }
        inside(project, entry, named + ": " + name);
        if (files.put(provider, relative.resolve(name).toString()) != null) {
          throw new ContractFailure(named + " has more than one file for " + provider);
        }
      }
      return files;
    } catch (IOException | InvalidPathException e) {
      // The exception text holds the absolute path of the build machine: only its kind is kept.
      throw new ContractFailure("cannot read " + named + " (" + e.getClass().getSimpleName() + ")");
    }
  }

  /** The name of the file without its extension, or null when it is not an API file. */
  private static String provider(String file) {
    String lower = file.toLowerCase(Locale.ROOT);
    for (String extension : EXTENSIONS) {
      if (lower.endsWith(extension)) {
        return file.substring(0, file.length() - extension.length());
      }
    }
    return null;
  }

  /** Refuses a link that leads out of the project. */
  private static void inside(Path project, Path path, String named)
      throws IOException, ContractFailure {
    if (!path.toRealPath().startsWith(project)) {
      throw new ContractFailure(named + " leads out of the project directory");
    }
  }
}
