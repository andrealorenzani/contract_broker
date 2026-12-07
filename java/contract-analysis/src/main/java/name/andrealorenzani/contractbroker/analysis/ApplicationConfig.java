// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.MappingIterator;
import com.fasterxml.jackson.dataformat.yaml.YAMLMapper;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Properties;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * The application properties of the build output. Values of the profiles named by
 * {@code spring.profiles.active} override the base files; a key defined only in other profiles
 * counts when all of them agree.
 */
public final class ApplicationConfig {
  private static final java.util.regex.Pattern CAMEL_PLACEHOLDER =
      java.util.regex.Pattern.compile("\\{\\{([^{}]+)}}");

  private static final Pattern FILE =
      Pattern.compile("application(-[A-Za-z0-9_.-]+)?\\.(properties|yml|yaml)");
  private static final int MAX_FILE_BYTES = 2 * 1024 * 1024;
  private static final int MAX_NESTING = 16;

  private final Map<String, String> values = new LinkedHashMap<>();
  private final List<String> warnings = new ArrayList<>();

  private ApplicationConfig() {}

  private record Source(String profile, Map<String, String> values) {}

  /** Reads {@code application*} files of the directory; files that cannot be read are reported. */
  public static ApplicationConfig load(Path directory) {
    return load(List.of(directory));
  }

  /** As {@link #load(Path)}, for builds with several output directories. */
  public static ApplicationConfig load(List<Path> directories) {
    ApplicationConfig config = new ApplicationConfig();
    List<Source> sources = new ArrayList<>();
    for (Path directory : directories) {
      if (!Files.isDirectory(directory)) {
        continue;
      }
      try (Stream<Path> files = Files.list(directory)) {
        // Properties files come last, because they win over YAML in Spring.
        files
            .filter(f -> FILE.matcher(f.getFileName().toString()).matches())
            .sorted(
                (a, b) -> {
                  int order = Boolean.compare(isProperties(a), isProperties(b));
                  return order != 0 ? order : a.compareTo(b);
                })
            .forEach(file -> config.read(file, sources));
      } catch (IOException e) {
        config.warnings.add("cannot list the configuration files: " + e);
      }
    }
    config.combine(sources);
    return config;
  }

  private static boolean isProperties(Path file) {
    return file.toString().endsWith(".properties");
  }

  private void read(Path file, List<Source> sources) {
    String name = file.getFileName().toString();
    var matcher = FILE.matcher(name);
    String profile =
        matcher.matches() && matcher.group(1) != null ? matcher.group(1).substring(1) : null;
    try {
      if (Files.size(file) > MAX_FILE_BYTES) {
        warnings.add("configuration file too large, skipped: " + name);
      } else if (isProperties(file)) {
        Properties properties = new Properties();
        try (Reader reader = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
          properties.load(reader);
        }
        Map<String, String> map = new LinkedHashMap<>();
        properties.stringPropertyNames().forEach(k -> map.put(k, properties.getProperty(k)));
        sources.add(new Source(profile, map));
      } else {
        readYaml(file, profile, sources);
      }
    } catch (IOException | RuntimeException e) {
      warnings.add("cannot read the configuration file " + name + ": " + e.getMessage());
    }
  }

  private static void readYaml(Path file, String profile, List<Source> sources)
      throws IOException {
    // A generic tree: YAML never creates objects here.
    YAMLMapper yaml = new YAMLMapper();
    try (Reader reader = Files.newBufferedReader(file, StandardCharsets.UTF_8);
        MappingIterator<JsonNode> documents =
            yaml.readerFor(JsonNode.class).readValues(reader)) {
      while (documents.hasNextValue()) {
        Map<String, String> map = new LinkedHashMap<>();
        flatten("", documents.nextValue(), map);
        String active = map.get("spring.config.activate.on-profile");
        sources.add(new Source(active != null ? active : profile, map));
      }
    }
  }

  private static void flatten(String prefix, JsonNode node, Map<String, String> into) {
    if (node.isObject()) {
      node.properties()
          .forEach(
              e ->
                  flatten(
                      prefix.isEmpty() ? e.getKey() : prefix + "." + e.getKey(),
                      e.getValue(),
                      into));
    } else if (node.isArray()) {
      for (int i = 0; i < node.size(); i++) {
        flatten(prefix + "[" + i + "]", node.get(i), into);
      }
    } else if (!node.isNull()) {
      into.put(prefix, node.asText());
    }
  }

  private void combine(List<Source> sources) {
    Map<String, String> base = new LinkedHashMap<>();
    sources.stream().filter(s -> s.profile() == null).forEach(s -> base.putAll(s.values()));
    values.putAll(base);
    List<String> active =
        Arrays.stream(base.getOrDefault("spring.profiles.active", "").split(","))
            .map(String::trim)
            .filter(p -> !p.isEmpty())
            .toList();
    for (String profile : active) {
      sources.stream()
          .filter(s -> profile.equals(s.profile()))
          .forEach(s -> values.putAll(s.values()));
    }
    Map<String, String> candidates = new LinkedHashMap<>();
    List<String> ambiguous = new ArrayList<>();
    for (Source source : sources) {
      if (source.profile() != null) {
        source
            .values()
            .forEach(
                (key, value) -> {
                  String previous = candidates.putIfAbsent(key, value);
                  if (previous != null && !previous.equals(value)) {
                    ambiguous.add(key);
                  }
                });
      }
    }
    ambiguous.forEach(candidates::remove);
    candidates.forEach(values::putIfAbsent);
  }

  /** The value of a key, with placeholders resolved. Relaxed (kebab-case) names are tried too. */
  public Optional<String> get(String key) {
    String value = values.get(key);
    if (value == null) {
      value = values.get(kebab(key));
    }
    return value == null ? Optional.empty() : resolve(value, 0);
  }

  /** Replaces {@code ${key:default}} placeholders; empty when a key is unknown. */
  public Optional<String> resolve(String text) {
    return resolve(text, 0);
  }

  /**
   * Replaces the Camel property placeholders {@code {{key:default}}}, which are read from the same
   * files as the Spring ones; empty when a key is unknown. Camel's {@code ${...}} is its own
   * expression language and stays as it is.
   */
  public Optional<String> resolvePlaceholders(String text) {
    java.util.regex.Matcher matcher = CAMEL_PLACEHOLDER.matcher(text);
    StringBuilder result = new StringBuilder();
    int end = 0;
    while (matcher.find()) {
      Optional<String> value = resolve("${" + matcher.group(1) + "}", 0);
      if (value.isEmpty()) {
        return value;
      }
      result.append(text, end, matcher.start()).append(value.get());
      end = matcher.end();
    }
    return Optional.of(result.append(text, end, text.length()).toString());
  }

  private Optional<String> resolve(String text, int nesting) {
    int start = text.indexOf("${");
    if (start < 0) {
      return Optional.of(text);
    }
    if (nesting > MAX_NESTING) {
      return Optional.empty();
    }
    int depth = 0;
    for (int i = start; i < text.length(); i++) {
      if (text.startsWith("${", i)) {
        depth++;
        i++;
      } else if (text.charAt(i) == '}' && --depth == 0) {
        String inside = text.substring(start + 2, i);
        int colon = inside.indexOf(':');
        String key = colon < 0 ? inside : inside.substring(0, colon);
        String value = values.get(key);
        if (value == null) {
          value = values.get(kebab(key));
        }
        if (value == null && colon >= 0) {
          value = inside.substring(colon + 1);
        }
        if (value == null) {
          return Optional.empty();
        }
        Optional<String> inner = resolve(value, nesting + 1);
        if (inner.isEmpty()) {
          return inner;
        }
        return resolve(text.substring(i + 1), nesting + 1)
            .map(rest -> text.substring(0, start) + inner.get() + rest);
      }
    }
    return Optional.of(text);
  }

  /** {@code order.baseUrl} becomes {@code order.base-url}. */
  public static String kebab(String key) {
    return key.replaceAll("([a-z0-9])([A-Z])", "$1-$2").toLowerCase(Locale.ROOT);
  }

  /** Problems met while reading the files. */
  public List<String> warnings() {
    return warnings;
  }
}
