// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * An immutable snapshot of an object of the evaluation: a builder, a client, a collection and so on.
 * Changing it returns a new snapshot, which keeps the states of the evaluation independent.
 */
record Obj(
    String kind,
    TypeRef type,
    Map<String, Value> fields,
    Map<String, Value> headers,
    Map<String, Value> query,
    List<Value> items) {

  static Obj of(String kind, TypeRef type) {
    return new Obj(kind, type, Map.of(), Map.of(), Map.of(), List.of());
  }

  Value field(String name) {
    return fields.get(name);
  }

  Obj kind(String other) {
    return new Obj(other, type, fields, headers, query, items);
  }

  Obj with(String name, Value value) {
    return new Obj(kind, type, put(fields, name, value), headers, query, items);
  }

  Obj header(String name, Value value) {
    return new Obj(kind, type, fields, put(headers, name, value), query, items);
  }

  Obj query(String name, Value value) {
    return new Obj(kind, type, fields, headers, put(query, name, value), items);
  }

  Obj headersFrom(Obj other) {
    Map<String, Value> all = new LinkedHashMap<>(headers);
    all.putAll(other.headers);
    return new Obj(kind, type, fields, Collections.unmodifiableMap(all), query, items);
  }

  Obj queryFrom(Obj other) {
    Map<String, Value> all = new LinkedHashMap<>(query);
    all.putAll(other.query);
    return new Obj(kind, type, fields, headers, Collections.unmodifiableMap(all), items);
  }

  Obj item(Value value) {
    List<Value> all = new ArrayList<>(items);
    all.add(value);
    return new Obj(kind, type, fields, headers, query, List.copyOf(all));
  }

  Obj items(List<Value> values) {
    return new Obj(kind, type, fields, headers, query, List.copyOf(values));
  }

  private static Map<String, Value> put(Map<String, Value> map, String name, Value value) {
    Map<String, Value> copy = new LinkedHashMap<>(map);
    copy.put(name, value);
    return Collections.unmodifiableMap(copy);
  }

  /** The object where two paths of the code meet: what either path adds is kept. */
  Obj merge(Obj other) {
    if (equals(other)) {
      return this;
    }
    List<Value> merged = new ArrayList<>();
    if (items.size() == other.items.size()) {
      for (int i = 0; i < items.size(); i++) {
        merged.add(Value.merge(items.get(i), other.items.get(i)));
      }
    } else {
      merged.add(new Value.Unknown("built differently on different paths of the code", false));
    }
    return new Obj(
        kind,
        type,
        merge(fields, other.fields),
        merge(headers, other.headers),
        merge(query, other.query),
        List.copyOf(merged));
  }

  private static Map<String, Value> merge(Map<String, Value> first, Map<String, Value> second) {
    Map<String, Value> result = new LinkedHashMap<>(first);
    second.forEach((name, value) -> result.merge(name, value, Value::merge));
    return Collections.unmodifiableMap(result);
  }
}
