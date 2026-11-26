// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The methods of the JDK (and of the Spring environment) that carry values into URLs. */
final class JdkModel {
  private static final Set<String> BOXES =
      Set.of(
          "java/lang/Integer", "java/lang/Long", "java/lang/Boolean", "java/lang/Short",
          "java/lang/Byte", "java/lang/Double", "java/lang/Float", "java/lang/Character");
  private static final Pattern FORMAT = Pattern.compile("%(?:[0-9]+\\$)?[-#+ 0,(]*[0-9.]*[a-zA-Z%]");

  private JdkModel() {}

  /** The result of the call, or null when this model does not know it. */
  static Value invoke(Engine engine, Invocation call) {
    String owner = call.owner();
    if (owner.equals("java/lang/String")) {
      return string(call);
    }
    if (owner.equals("java/lang/StringBuilder") || owner.equals("java/lang/StringBuffer")) {
      return builder(call);
    }
    if (BOXES.contains(owner)) {
      if (call.name().equals("valueOf") || call.name().equals("toString")
          && call.receiver() == null) {
        return call.arg(0);
      }
      if (call.name().endsWith("Value") || call.name().equals("toString")) {
        return call.receiver();
      }
    }
    if (owner.equals("java/util/Objects")
        && (call.name().startsWith("requireNonNull") || call.name().equals("toString"))) {
      return call.arg(0);
    }
    if (owner.equals("java/net/URI")) {
      return uri(call);
    }
    if (owner.equals("java/util/Map") || owner.endsWith("HashMap")
        || owner.equals("java/util/TreeMap")) {
      return map(call);
    }
    if ((owner.equals("java/util/List") && call.name().equals("of"))
        || (owner.equals("java/util/Arrays") && call.name().equals("asList"))
        || (owner.equals("java/util/Collections") && call.name().equals("singletonList"))) {
      List<Value> items = new ArrayList<>();
      for (int i = 0; i < call.args().size(); i++) {
        items.addAll(call.elements(i));
      }
      return call.allocate(Obj.of("list", TypeRef.of("java/util/List")).items(items), "");
    }
    if (owner.equals("org/springframework/core/env/Environment")
        || owner.equals("org/springframework/core/env/PropertyResolver")) {
      return environment(engine, call);
    }
    if (owner.equals("java/lang/Class") && call.name().endsWith("Method")
        && call.receiver() instanceof Value.TypeValue type
        && ClientTypes.isClient(type.type().name())) {
      return call.allocate("reflected", type.type(), "");
    }
    if (call.name().equals("toString") && call.descriptor().equals("()Ljava/lang/String;")
        && call.receiver() instanceof Value.Typed) {
      return call.receiver();
    }
    return null;
  }

  private static Value string(Invocation call) {
    switch (call.name()) {
      case "valueOf", "copyValueOf" -> {
        return call.args().size() == 1 ? call.arg(0) : null;
      }
      case "concat" -> {
        return Models.concat(call.state(), List.of(call.receiver(), call.arg(0)));
      }
      case "trim", "strip", "toString", "intern" -> {
        return call.receiver();
      }
      case "format" -> {
        boolean locale = call.parameterType(0).name().equals("java/util/Locale");
        return format(call, call.arg(locale ? 1 : 0), call.elements(locale ? 2 : 1));
      }
      case "formatted" -> {
        return format(call, call.receiver(), call.elements(0));
      }
      case "replace" -> {
        String text = Value.string(call.receiver());
        String target = Value.string(call.arg(0));
        if (text == null || target == null || target.isEmpty() || !text.contains(target)) {
          return null;
        }
        String[] pieces = text.split(Pattern.quote(target), -1);
        List<Value> values = new ArrayList<>();
        for (int i = 0; i < pieces.length; i++) {
          if (i > 0) {
            values.add(call.arg(1));
          }
          values.add(new Value.Constant(pieces[i]));
        }
        return Models.concat(call.state(), values);
      }
      default -> {
        return null;
      }
    }
  }

  private static Value format(Invocation call, Value pattern, List<Value> values) {
    String text = Value.string(pattern);
    if (text == null) {
      return null;
    }
    List<Value> pieces = new ArrayList<>();
    Matcher matcher = FORMAT.matcher(text);
    int end = 0;
    int next = 0;
    while (matcher.find()) {
      pieces.add(new Value.Constant(text.substring(end, matcher.start())));
      if (matcher.group().endsWith("%")) {
        pieces.add(new Value.Constant("%"));
      } else {
        pieces.add(
            next < values.size()
                ? values.get(next++)
                : new Value.Unknown("a missing format argument", false));
      }
      end = matcher.end();
    }
    pieces.add(new Value.Constant(text.substring(end)));
    return Models.concat(call.state(), pieces);
  }

  private static Value builder(Invocation call) {
    Obj target = call.target();
    switch (call.name()) {
      case "<init>" -> {
        Obj text = Obj.of("text", TypeRef.STRING);
        if (call.descriptor().contains("String") || call.descriptor().contains("CharSequence")) {
          text = text.item(call.arg(0));
        }
        call.state().update(call.receiver(), text);
        return Value.NONE;
      }
      case "append" -> {
        if (target != null && call.args().size() == 1) {
          Value appended = call.arg(0);
          if (call.parameterType(0).name().equals("char")
              && appended instanceof Value.Constant c && c.value() instanceof Integer code) {
            appended = new Value.Constant(String.valueOf((char) code.intValue()));
          }
          // The text of another builder is copied as it is now.
          appended = Models.concat(call.state(), List.of(appended));
          call.state().update(call.receiver(), target.item(appended));
        }
        return call.receiver();
      }
      case "toString" -> {
        return target != null ? Models.concat(call.state(), target.items()) : null;
      }
      default -> {
        return null;
      }
    }
  }

  private static Value uri(Invocation call) {
    switch (call.name()) {
      case "create" -> {
        return call.arg(0);
      }
      case "<init>" -> {
        if (call.args().size() == 1) {
          Obj uri = Obj.of("uri", TypeRef.of("java/net/URI")).with("base", call.arg(0));
          call.state().update(call.receiver(), uri);
        }
        return Value.NONE;
      }
      case "resolve" -> {
        return Models.concat(call.state(), List.of(call.receiver(), call.arg(0)));
      }
      case "toString", "toASCIIString" -> {
        return call.receiver();
      }
      default -> {
        return null;
      }
    }
  }

  private static Value map(Invocation call) {
    if (call.name().equals("of")) {
      Obj map = Obj.of("map", TypeRef.of("java/util/Map"));
      for (int i = 0; i + 1 < call.args().size(); i += 2) {
        String key = Value.string(call.arg(i));
        if (key != null) {
          map = map.with(key, call.arg(i + 1));
        }
      }
      return call.allocate(map, "");
    }
    if (call.name().equals("<init>")) {
      call.state().update(call.receiver(), Obj.of("map", TypeRef.of("java/util/Map")));
      return Value.NONE;
    }
    Obj target = call.target();
    if (target != null && call.name().equals("put") && Value.string(call.arg(0)) != null) {
      call.state().update(call.receiver(), target.with(Value.string(call.arg(0)), call.arg(1)));
      return new Value.Constant(null);
    }
    return null;
  }

  private static Value environment(Engine engine, Invocation call) {
    if (!call.name().equals("getProperty") && !call.name().equals("getRequiredProperty")) {
      return null;
    }
    String key = Value.string(call.arg(0));
    if (key == null) {
      return new Value.Unknown("a configuration key that is computed", false);
    }
    String otherwise = call.args().size() > 1 ? Value.string(call.arg(1)) : null;
    return engine
        .config()
        .get(key)
        .<Value>map(Value.Constant::new)
        .orElseGet(
            () ->
                otherwise != null
                    ? new Value.Constant(otherwise)
                    : new Value.Unknown("configuration key " + key + " is missing", false));
  }
}
