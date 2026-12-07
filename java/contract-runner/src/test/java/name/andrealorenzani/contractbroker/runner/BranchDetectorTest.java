// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.runner;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Optional;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class BranchDetectorTest {
  @TempDir Path directory;

  // covers: REQ-015, REQ-016
  @Test
  void theBranchComesFromThePropertyOrFromGit() throws Exception {
    assertEquals(Optional.of("x"), BranchDetector.detect(" x ", directory));
    Path repository = Files.createDirectories(directory.resolve("repo/.git"));
    Files.writeString(repository.resolve("HEAD"), "ref: refs/heads/feature/one\n");
    Path module = Files.createDirectories(directory.resolve("repo/module"));
    assertEquals(Optional.of("feature/one"), BranchDetector.detect(null, module));
    Path worktree = Files.createDirectories(directory.resolve("tree"));
    Files.writeString(worktree.resolve(".git"), "gitdir: ../repo/.git\n");
    assertEquals(Optional.of("feature/one"), BranchDetector.detect("", worktree));
    Files.writeString(worktree.resolve(".git"), "nonsense\n");
    assertEquals(Optional.empty(), BranchDetector.detect(null, worktree));
    Files.writeString(repository.resolve("HEAD"), "a".repeat(5000));
    assertEquals(Optional.empty(), BranchDetector.detect(null, module));
    Files.delete(repository.resolve("HEAD"));
    assertEquals(Optional.empty(), BranchDetector.detect(null, module));
  }
}
