// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.core.model.Call;
import name.andrealorenzani.contractbroker.core.model.Unresolved;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;
import java.util.function.UnaryOperator;

/**
 * What was seen at each call site, possibly several times: from the method that holds the call and
 * from the methods that lead to it. {@link #select} keeps the most informative view of each site.
 */
final class Observations {
  /** One view of a call site: exactly one of call and unresolved is set. */
  record Observation(
      String site,
      int depth,
      String root,
      Call call,
      Unresolved unresolved,
      boolean parametric) {}

  /** The calls and the unresolved calls of the project. */
  record Selection(List<Call> calls, List<Unresolved> unresolved) {}

  private final Map<String, Observation> seen = new LinkedHashMap<>();

  /** Records a view; a later evaluation of the same place replaces it. */
  void put(String key, Observation observation) {
    seen.put(key, observation);
  }

  void update(String key, UnaryOperator<Observation> change) {
    seen.computeIfPresent(key, (k, o) -> change.apply(o));
  }

  /**
   * Chooses the views of each site.
   *
   * @param hasCallers whether a method is called by other methods of the project
   */
  Selection select(Predicate<String> hasCallers) {
    Map<String, List<Observation>> sites = new LinkedHashMap<>();
    seen.values()
        .forEach(o -> sites.computeIfAbsent(o.site(), k -> new ArrayList<>()).add(o));
    Set<Call> calls = new LinkedHashSet<>();
    Set<Unresolved> unresolved = new LinkedHashSet<>();
    for (List<Observation> views : sites.values()) {
      List<Observation> resolved = views.stream().filter(o -> o.call() != null).toList();
      if (!resolved.isEmpty()) {
        // A view with the response beats one without; the holding method beats its callers.
        resolved = preferred(resolved, o -> o.call().response() != null);
        List<Observation> chosen = preferred(resolved, o -> o.depth() == 0);
        chosen.forEach(o -> calls.add(o.call()));
        if (chosen.stream().anyMatch(o -> o.depth() == 0)) {
          continue;
        }
      }
      List<Observation> failed = views.stream().filter(o -> o.unresolved() != null).toList();
      // Callers know more about a value that depends on a parameter than the method itself.
      List<Observation> own =
          failed.stream()
              .filter(o -> !(o.parametric() && hasCallers.test(o.root())))
              .toList();
      if (own.isEmpty() && resolved.isEmpty()) {
        own = failed;
      }
      own.stream().map(Observation::unresolved).findFirst().ifPresent(unresolved::add);
    }
    return new Selection(List.copyOf(calls), List.copyOf(unresolved));
  }

  private static List<Observation> preferred(
      List<Observation> views, Predicate<Observation> better) {
    List<Observation> chosen = views.stream().filter(better).toList();
    return chosen.isEmpty() ? views : chosen;
  }
}
