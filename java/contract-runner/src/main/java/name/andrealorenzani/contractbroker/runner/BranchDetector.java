// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Optional;

/** The branch of the build: the property, else the one named in {@code .git/HEAD}. */
final class BranchDetector {
  private static final String REFERENCE = "ref: refs/heads/";
  private static final String DIRECTORY = "gitdir: ";
  private static final int MAX_BYTES = 4096;

  private BranchDetector() {}

  /** Empty when the branch cannot be told, for example with a detached HEAD. */
  static Optional<String> detect(String property, Path basedir) {
    if (property != null && !property.isBlank()) {
      return Optional.of(property.trim());
    }
    for (Path directory = basedir.toAbsolutePath();
        directory != null;
        directory = directory.getParent()) {
      Path git = directory.resolve(".git");
      if (Files.exists(git)) {
        return head(directory, git);
      }
    }
    return Optional.empty();
  }

  private static Optional<String> head(Path directory, Path git) {
    // In a worktree or submodule, .git is a file that points to the real directory.
    if (Files.isRegularFile(git)) {
      Optional<String> pointer = read(git).filter(line -> line.startsWith(DIRECTORY));
      if (pointer.isEmpty()) {
        return Optional.empty();
      }
      git = directory.resolve(pointer.get().substring(DIRECTORY.length()));
    }
    return read(git.resolve("HEAD"))
        .filter(line -> line.startsWith(REFERENCE))
        .map(line -> line.substring(REFERENCE.length()));
  }

  private static Optional<String> read(Path file) {
    try {
      if (!Files.isRegularFile(file) || Files.size(file) > MAX_BYTES) {
        return Optional.empty();
      }
      return Files.readString(file, StandardCharsets.UTF_8).lines().findFirst().map(String::trim);
    } catch (IOException e) {
      return Optional.empty();
    }
  }
}
