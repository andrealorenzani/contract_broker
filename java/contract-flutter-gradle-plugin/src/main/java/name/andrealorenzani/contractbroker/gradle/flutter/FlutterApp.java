// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle.flutter;

import java.io.File;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Locale;
import java.util.Properties;
import org.gradle.api.GradleException;

/** Where the Flutter app and the Flutter SDK are. */
final class FlutterApp {
  private FlutterApp() {}

  /** The nearest folder, from {@code start} upwards, that holds {@code pubspec.yaml}. */
  static File root(File start) {
    for (File at = start.getAbsoluteFile(); at != null; at = at.getParentFile()) {
      if (new File(at, "pubspec.yaml").isFile()) {
        return at;
      }
    }
    throw new GradleException(
        "not a Flutter project: there is no pubspec.yaml in " + start + " or above it");
  }

  /**
   * The {@code dart} of the Flutter SDK named by {@code flutter.sdk}, as the Flutter template of an
   * Android build writes it; without one, the {@code dart} of the PATH.
   */
  static String dart(File localProperties) {
    boolean windows =
        System.getProperty("os.name").toLowerCase(Locale.ROOT).startsWith("windows");
    String program = windows ? "dart.bat" : "dart";
    if (!localProperties.isFile()) {
      return program;
    }
    Properties properties = new Properties();
    try (Reader reader =
        Files.newBufferedReader(localProperties.toPath(), StandardCharsets.UTF_8)) {
      properties.load(reader);
    } catch (IOException | IllegalArgumentException e) {
      throw new GradleException(localProperties + " cannot be read", e);
    }
    String sdk = properties.getProperty("flutter.sdk", "").trim();
    if (sdk.isEmpty()) {
      return program;
    }
    File found = new File(new File(sdk, "bin"), program);
    if (!found.isFile()) {
      throw new GradleException(
          "flutter.sdk of " + localProperties + " is not a Flutter SDK: there is no " + found);
    }
    return found.getPath();
  }
}
