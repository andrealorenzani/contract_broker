// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.core.openapi.ContractFormatException;
import name.andrealorenzani.contractbroker.core.openapi.OpenApiReader;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import org.apache.maven.plugin.logging.Log;

/** An API file the POM declares in {@code externalSwaggers}, read the same way by both goals. */
final class ExternalFile {
  private ExternalFile() {}

  /** Why the file cannot be used. The message names the file as the POM writes it. */
  static final class Unusable extends Exception {
    Unusable(String message, Throwable cause) {
      super(message, cause);
    }
  }

  /**
   * Reads the file, converting Swagger 2.0 to OpenAPI 3, and logs what the reader has to tell.
   *
   * @param declared the path written in the POM, relative to the project directory
   */
  static OpenApiReader.Result read(Path basedir, String declared, Log log) throws Unusable {
    if (declared == null || declared.isBlank()) {
      throw new Unusable("no file path is written for it", null);
    }
    OpenApiReader.Result read;
    try (InputStream content = Files.newInputStream(basedir.resolve(declared.trim()))) {
      // One byte more than allowed is enough to refuse a larger file without reading it all.
      read = OpenApiReader.read(content.readNBytes(OpenApiReader.MAX_BYTES + 1));
    } catch (IOException | IllegalArgumentException e) {
      // The exception text holds the absolute path of the build machine: only its kind is kept.
      throw new Unusable(
          "cannot read " + declared + " (" + e.getClass().getSimpleName() + ")", e);
    } catch (ContractFormatException e) {
      throw new Unusable(declared + " is not usable: " + e.getMessage(), e);
    }
    read.warnings().forEach(warning -> log.warn(declared + ": " + warning));
    return read;
  }
}
