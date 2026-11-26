// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.check;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/** Matching of path templates. Template variables are compared by position, not by name. */
final class PathTemplate {
  private static final Pattern VARIABLE = Pattern.compile("\\{[^/{}]*}");

  private PathTemplate() {}

  static List<String> segments(String path) {
    List<String> segments = new ArrayList<>();
    for (String segment : path.split("/")) {
      if (!segment.isEmpty()) {
        segments.add(segment);
      }
    }
    return segments;
  }

  /** True when the segment is exactly one variable. */
  static boolean isVariable(String segment) {
    return VARIABLE.matcher(segment).matches();
  }

  private static String shape(String segment) {
    return VARIABLE.matcher(segment).replaceAll("{}");
  }

  /**
   * How well a provider path accepts a consumer path: -1 when it does not, else the number of
   * segments that agree exactly (a literal path wins over a template).
   */
  static int score(List<String> consumer, List<String> provider) {
    if (consumer.size() != provider.size()) {
      return -1;
    }
    int score = 0;
    for (int i = 0; i < consumer.size(); i++) {
      String sent = consumer.get(i);
      String accepted = provider.get(i);
      if (shape(sent).equals(shape(accepted))) {
        score += isVariable(accepted) ? 1 : 2;
      } else if (!isVariable(accepted) && !accepts(accepted, sent)) {
        return -1;
      }
    }
    return score;
  }

  /** A literal consumer segment may fill a mixed template such as {@code {name}.json}. */
  private static boolean accepts(String template, String literal) {
    if (!VARIABLE.matcher(template).find() || VARIABLE.matcher(literal).find()) {
      return false;
    }
    StringBuilder regex = new StringBuilder();
    for (String part : VARIABLE.split(template, -1)) {
      if (regex.length() > 0) {
        regex.append(".+");
      }
      regex.append(Pattern.quote(part));
    }
    return literal.matches(regex.toString());
  }
}
