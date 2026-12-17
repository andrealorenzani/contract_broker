// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.testing;

import java.io.File;
import java.io.IOException;
import java.io.StringWriter;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.tools.JavaCompiler;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

/**
 * A small project compiled at test time against the libraries of the test classpath, so that no
 * binary is kept in the repository.
 */
public final class FixtureProject {
  private static final Pattern TYPE =
      Pattern.compile("(?m)^(?:public )?(?:final )?(?:abstract )?(?:class|interface|record|enum) (\\w+)");

  private static final String IMPORTS =
      """
      package fixture;

      import com.fasterxml.jackson.annotation.*;
      import jakarta.validation.constraints.*;
      import java.math.BigDecimal;
      import java.net.URI;
      import java.time.*;
      import java.util.*;
      import java.util.function.*;
      import name.andrealorenzani.contractbroker.ContractExpected;
      import name.andrealorenzani.contractbroker.ContractProvider;
      import name.andrealorenzani.contractbroker.ContractServiceName;
      import okhttp3.HttpUrl;
      import okhttp3.OkHttpClient;
      import okhttp3.Request;
      import org.springframework.beans.factory.annotation.*;
      import org.springframework.boot.context.properties.ConfigurationProperties;
      import org.springframework.cloud.openfeign.*;
      import org.springframework.context.annotation.*;
      import org.springframework.core.ParameterizedTypeReference;
      import org.springframework.core.env.Environment;
      import org.springframework.http.*;
      import org.springframework.stereotype.*;
      import org.springframework.web.bind.annotation.*;
      import org.springframework.web.client.*;
      import org.springframework.web.reactive.function.client.WebClient;
      import org.springframework.web.reactive.function.client.support.WebClientAdapter;
      import org.springframework.web.client.support.RestClientAdapter;
      import org.springframework.web.service.annotation.*;
      import org.springframework.web.service.invoker.HttpServiceProxyFactory;
      import org.springframework.web.util.*;
      import reactor.core.publisher.*;
      """;

  private final Map<String, String> sources = new LinkedHashMap<>();
  private final Map<String, String> resources = new LinkedHashMap<>();

  private String imports = IMPORTS;
  private String classpath = System.getProperty("java.class.path");

  /**
   * Compiles against these jars instead of the test classpath, with these imports; to be called
   * before the types are added.
   */
  public FixtureProject against(List<Path> jars, String usedImports) {
    classpath = String.join(File.pathSeparator, jars.stream().map(Path::toString).toList());
    imports = "package fixture;\n" + usedImports;
    return this;
  }

  /** Adds one top-level type, in the package {@code fixture}, with the usual imports. */
  public FixtureProject type(String source) {
    Matcher name = TYPE.matcher(source);
    if (!name.find()) {
      throw new IllegalArgumentException("no type in " + source);
    }
    sources.put(name.group(1), imports + "\n" + source);
    return this;
  }

  /** Adds a file of {@code src/main/resources}. */
  public FixtureProject resource(String name, String content) {
    resources.put(name, content);
    return this;
  }

  /** The jars of the test classpath. */
  public static List<Path> classpath() {
    return Arrays.stream(System.getProperty("java.class.path").split(File.pathSeparator))
        .map(Path::of)
        .toList();
  }

  /** Compiles into {@code directory/classes} and returns that directory. */
  public Path compile(Path directory) throws IOException {
    Path output = Files.createDirectories(directory.resolve("classes"));
    for (var resource : resources.entrySet()) {
      Path file = output.resolve(resource.getKey());
      Files.createDirectories(file.getParent());
      Files.writeString(file, resource.getValue());
    }
    if (sources.isEmpty()) {
      return output;
    }
    JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
    List<SimpleJavaFileObject> units = new ArrayList<>();
    sources.forEach(
        (name, source) ->
            units.add(
                new SimpleJavaFileObject(
                    URI.create("string:///fixture/" + name + ".java"),
                    SimpleJavaFileObject.Kind.SOURCE) {
                  @Override
                  public CharSequence getCharContent(boolean ignoreEncodingErrors) {
                    return source;
                  }
                }));
    StringWriter messages = new StringWriter();
    List<String> options =
        List.of(
            "--release", "17", "-g", "-parameters", "-proc:none", "-d", output.toString(),
            "-classpath", classpath, "-encoding",
            StandardCharsets.UTF_8.name());
    try (var files = compiler.getStandardFileManager(null, null, StandardCharsets.UTF_8)) {
      if (!compiler.getTask(messages, files, null, options, null, units).call()) {
        throw new AssertionError("the fixture does not compile:\n" + messages);
      }
    }
    return output;
  }
}
