// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.Mappings;
import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Turns what is known about a URL into a path template, its parameters and the query. A URL whose
 * path cannot be read is refused with the reason: nothing is guessed.
 */
final class UrlResolver {
  private static final Pattern VARIABLE = Pattern.compile("\\{([^{}/?&=]+)}");
  private static final Pattern SCHEME = Pattern.compile("^([a-zA-Z][a-zA-Z0-9+.-]*:)?//");
  private static final Set<String> NUMERIC =
      Set.of(
          "int", "long", "short", "java/lang/Integer", "java/lang/Long", "java/lang/Short",
          "java/math/BigInteger", "java/util/UUID");
  private static final int MAX_NESTING = 8;

  private UrlResolver() {}

  /** A parameter with its type; the type is null when it is not known. */
  record Parameter(String name, TypeRef type) {}

  /** A resolved URL. */
  record Url(String path, List<Parameter> pathParams, List<Parameter> query) {}

  /** Why a URL cannot be resolved. */
  static final class Failure extends Exception {
    private final boolean parametric;

    Failure(String message, boolean parametric) {
      super(message, null, false, false);
      this.parametric = parametric;
    }

    boolean parametric() {
      return parametric;
    }
  }

  private static final class Context {
    final State state;
    final Map<String, Value> query = new LinkedHashMap<>();
    Value vars;

    Context(State state) {
      this.state = state;
    }
  }

  /**
   * Resolves a URL.
   *
   * @param base the base URL of the client, or null
   * @param uri the URL given to the call, or null
   * @param vars the template variables (an array, a map or one value), or null
   */
  static Url resolve(State state, Value base, Value uri, Value vars, Map<String, Value> query)
      throws Failure {
    Context context = new Context(state);
    context.vars = vars;
    context.query.putAll(query);
    List<Value.Part> parts = uri == null ? List.of() : flatten(context, uri, 0);
    boolean absolute = isAbsolute(parts);
    if (!parts.isEmpty() && parts.get(0) instanceof Value.Hole hole) {
      throw failure("the beginning of the URL is not known", hole);
    }
    if (!absolute && base != null) {
      List<Value.Part> prefix = flatten(context, base, 0);
      if (!prefix.isEmpty() && prefix.get(0) instanceof Value.Hole hole) {
        throw failure("the base URL is not known", hole);
      }
      parts = join(prefix, parts);
      absolute = isAbsolute(parts);
    }
    if (parts.isEmpty() && uri == null && base == null) {
      throw new Failure("the call has no URL that can be read", false);
    }
    parts = expand(context, parts);
    if (absolute) {
      parts = withoutAuthority(parts);
    }
    return split(context, parts);
  }

  private static Failure failure(String message, Value.Hole hole) {
    return new Failure(
        hole.reason() == null ? message : message + ": " + hole.reason(), hole.parametric());
  }

  private static List<Value.Part> flatten(Context context, Value value, int nesting)
      throws Failure {
    Obj object = context.state.object(value);
    if (object == null || !object.kind().equals("uri")) {
      return Models.parts(context.state, value);
    }
    if (nesting > MAX_NESTING) {
      throw new Failure("the URL is built from itself", false);
    }
    Value computed = object.field("computedQuery");
    if (computed != null) {
      throw new Failure(
          "the name of a query parameter is computed", Value.parametric(computed));
    }
    List<Value.Part> parts = new ArrayList<>();
    if (object.field("base") != null) {
      parts.addAll(flatten(context, object.field("base"), nesting + 1));
    }
    for (Value item : object.items()) {
      List<Value.Part> piece = Models.parts(context.state, item);
      parts = new ArrayList<>(parts.isEmpty() ? piece : append(parts, piece));
    }
    context.query.putAll(object.query());
    if (object.field("vars") != null) {
      context.vars = object.field("vars");
    }
    return parts;
  }

  /** Appends path pieces as the builders do: a missing slash after the host is added. */
  private static List<Value.Part> append(List<Value.Part> first, List<Value.Part> piece) {
    List<Value.Part> result = new ArrayList<>(first);
    String known = literalText(first);
    Matcher scheme = SCHEME.matcher(known);
    boolean hostOnly = scheme.find() && known.indexOf('/', scheme.end()) < 0;
    if (hostOnly && !startsWith(piece, "/")) {
      result.add(new Value.Literal("/"));
    }
    result.addAll(piece);
    return result;
  }

  private static String literalText(List<Value.Part> parts) {
    StringBuilder text = new StringBuilder();
    parts.forEach(p -> text.append(p instanceof Value.Literal l ? l.text() : "x"));
    return text.toString();
  }

  private static boolean startsWith(List<Value.Part> parts, String prefix) {
    return !parts.isEmpty()
        && parts.get(0) instanceof Value.Literal literal
        && literal.text().startsWith(prefix);
  }

  private static boolean isAbsolute(List<Value.Part> parts) {
    StringBuilder start = new StringBuilder();
    for (Value.Part part : parts) {
      if (!(part instanceof Value.Literal literal)) {
        break;
      }
      start.append(literal.text());
    }
    return SCHEME.matcher(start).find();
  }

  private static List<Value.Part> join(List<Value.Part> base, List<Value.Part> uri) {
    if (uri.isEmpty()) {
      return base;
    }
    List<Value.Part> result = new ArrayList<>(base);
    if (!startsWith(uri, "/") && !startsWith(uri, "?")) {
      result.add(new Value.Literal("/"));
    } else if (!result.isEmpty()
        && result.get(result.size() - 1) instanceof Value.Literal last
        && last.text().endsWith("/")) {
      result.set(
          result.size() - 1,
          new Value.Literal(last.text().substring(0, last.text().length() - 1)));
    }
    result.addAll(uri);
    return result;
  }

  /** Replaces the template variables of the known text by holes typed from the arguments. */
  private static List<Value.Part> expand(Context context, List<Value.Part> parts) {
    List<Value.Part> result = new ArrayList<>();
    StringBuilder pending = new StringBuilder();
    int[] position = {0};
    for (Value.Part part : parts) {
      if (part instanceof Value.Literal literal) {
        pending.append(literal.text());
      } else {
        expand(context, pending, position, result);
        result.add(part);
      }
    }
    expand(context, pending, position, result);
    return result;
  }

  private static void expand(
      Context context, StringBuilder text, int[] position, List<Value.Part> into) {
    Matcher matcher = VARIABLE.matcher(text);
    int end = 0;
    while (matcher.find()) {
      if (matcher.start() > end) {
        into.add(new Value.Literal(text.substring(end, matcher.start())));
      }
      String name = matcher.group(1);
      Value value = variable(context, name, position[0]++);
      TypeRef type = value instanceof Value.Typed typed ? typed.type() : null;
      into.add(new Value.Hole(type, name, false, null, true));
      end = matcher.end();
    }
    if (end < text.length()) {
      into.add(new Value.Literal(text.substring(end)));
    }
    text.setLength(0);
  }

  private static Value variable(Context context, String name, int position) {
    Obj object = context.vars == null ? null : context.state.object(context.vars);
    if (object != null && object.kind().equals("map")) {
      return object.field(name);
    }
    if (object != null && (object.kind().equals("array") || object.kind().equals("list"))) {
      return position < object.items().size() ? object.items().get(position) : null;
    }
    return position == 0 ? context.vars : null;
  }

  /** Removes scheme and host: they do not belong to the contract. */
  private static List<Value.Part> withoutAuthority(List<Value.Part> parts) throws Failure {
    List<Value.Part> result = new ArrayList<>();
    boolean inside = true;
    boolean started = false;
    for (int i = 0; i < parts.size(); i++) {
      Value.Part part = parts.get(i);
      if (!inside) {
        result.add(part);
      } else if (part instanceof Value.Literal literal) {
        String text = literal.text();
        int from = 0;
        if (!started) {
          int slashes = text.indexOf("//");
          from = slashes < 0 ? 0 : slashes + 2;
          started = slashes >= 0;
        }
        for (int c = from; started && c < text.length(); c++) {
          if (text.charAt(c) == '/' || text.charAt(c) == '?') {
            inside = false;
            result.add(new Value.Literal(text.substring(c)));
            break;
          }
        }
      } else if (part instanceof Value.Hole hole && i + 1 == parts.size()) {
        // Nothing follows: the value could hold the whole path.
        String before = i > 0 && parts.get(i - 1) instanceof Value.Literal l ? l.text() : "";
        if (!before.endsWith("//") && !before.endsWith(":")) {
          throw failure("the path of the URL is computed", hole);
        }
      }
    }
    return result;
  }

  private static Url split(Context context, List<Value.Part> parts) throws Failure {
    List<List<Value.Part>> segments = new ArrayList<>();
    List<List<Value.Part>> pairs = new ArrayList<>();
    List<Value.Part> current = new ArrayList<>();
    boolean query = false;
    for (Value.Part part : parts) {
      if (part instanceof Value.Literal literal) {
        StringBuilder text = new StringBuilder();
        for (char c : literal.text().toCharArray()) {
          if (c == '#') {
            break;
          }
          if ((!query && (c == '/' || c == '?')) || (query && c == '&')) {
            add(current, text);
            (query ? pairs : segments).add(current);
            current = new ArrayList<>();
            query |= c == '?';
          } else {
            text.append(c);
          }
        }
        add(current, text);
      } else {
        current.add(part);
      }
    }
    (query ? pairs : segments).add(current);
    List<Parameter> pathParams = new ArrayList<>();
    StringBuilder path = new StringBuilder();
    for (List<Value.Part> segment : segments) {
      if (!segment.isEmpty()) {
        path.append('/').append(segment(segment, pathParams));
      }
    }
    return new Url(
        Mappings.join(path.toString()), pathParams, query(context, pairs));
  }

  private static void add(List<Value.Part> into, StringBuilder text) {
    if (text.length() > 0) {
      into.add(new Value.Literal(text.toString()));
      text.setLength(0);
    }
  }

  private static String segment(List<Value.Part> segment, List<Parameter> parameters)
      throws Failure {
    StringBuilder text = new StringBuilder();
    for (int i = 0; i < segment.size(); i++) {
      Value.Part part = segment.get(i);
      if (part instanceof Value.Literal literal) {
        text.append(literal.text());
        continue;
      }
      Value.Hole hole = (Value.Hole) part;
      if (!hole.template()) {
        boolean separated =
            i == 0
                || !(segment.get(i - 1) instanceof Value.Literal before)
                || before.text().matches(".*[.\\-_=:;,(]");
        boolean numeric = hole.type() != null && NUMERIC.contains(hole.type().name());
        if (hole.reason() != null || !(separated || numeric)) {
          throw failure("a part of the path is computed", hole);
        }
      }
      String base = hole.name() == null ? "param" : hole.name();
      String name = base;
      for (int n = 2; taken(parameters, name); n++) {
        name = base + n;
      }
      parameters.add(new Parameter(name, hole.type()));
      text.append('{').append(name).append('}');
    }
    return text.toString();
  }

  private static boolean taken(List<Parameter> parameters, String name) {
    return parameters.stream().anyMatch(p -> p.name().equals(name));
  }

  private static List<Parameter> query(Context context, List<List<Value.Part>> pairs)
      throws Failure {
    Map<String, Parameter> result = new LinkedHashMap<>();
    for (List<Value.Part> pair : pairs) {
      if (pair.isEmpty()) {
        continue;
      }
      if (!(pair.get(0) instanceof Value.Literal literal)) {
        throw failure("the name of a query parameter is computed", (Value.Hole) pair.get(0));
      }
      int equals = literal.text().indexOf('=');
      if (equals < 0 && pair.size() > 1) {
        throw failure("the name of a query parameter is computed", (Value.Hole) pair.get(1));
      }
      String name = equals < 0 ? literal.text() : literal.text().substring(0, equals);
      boolean literalRest = equals >= 0 && equals + 1 < literal.text().length();
      TypeRef type = null;
      if (!literalRest && pair.size() == 2 && pair.get(1) instanceof Value.Hole hole) {
        type = hole.type();
      } else if (pair.size() > 1) {
        type = TypeRef.STRING;
      }
      result.put(name, new Parameter(name, type));
    }
    context.query.forEach(
        (name, value) ->
            result.put(
                name,
                new Parameter(
                    name, value instanceof Value.Typed typed ? typed.type() : null)));
    return List.copyOf(result.values());
  }
}
