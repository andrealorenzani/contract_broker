// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The Camel REST DSL: {@code rest("/base").get("/{id}").param()...outType(X.class)}. The whole
 * chain is one object of the evaluation; each call changes it and the operation it describes is
 * recorded again with what the chain says so far.
 */
final class CamelRest {
  private static final Set<String> VERBS = Set.of("get", "post", "put", "delete", "patch", "head");
  private static final String REST = "org/apache/camel/model/rest/";

  private CamelRest() {}

  /** The definition of a parameter: {@code ParamDefinition} in Camel 4, its older name before. */
  static boolean isParameter(String owner) {
    return owner.equals(REST + "ParamDefinition")
        || owner.equals(REST + "RestOperationParamDefinition");
  }

  /** {@code rest(path)}: starts a chain. */
  static Value start(Engine engine, Invocation call) {
    String base = call.args().isEmpty() ? "" : Value.string(call.arg(0));
    Obj chain =
        Obj.of("camelRest", TypeRef.OBJECT)
            .with("base", base == null ? call.arg(0) : new Value.Constant(base));
    return call.allocate(chain, "");
  }

  static Value invoke(Engine engine, Invocation call) {
    Obj chain = call.target();
    String name = call.name();
    if (chain == null) {
      return null;
    }
    if (isParameter(call.owner())) {
      chain = parameter(call, chain);
    } else if (VERBS.contains(name)) {
      chain = verb(call, chain, name.toUpperCase(Locale.ROOT), call.args().isEmpty() ? null : call.arg(0));
    } else if (name.equals("verb") && call.args().size() == 2) {
      String verb = Value.string(call.arg(0));
      chain = verb == null ? chain : verb(call, chain, verb.toUpperCase(Locale.ROOT), call.arg(1));
    } else {
      chain = other(engine, call, chain, name);
    }
    call.state().update(call.receiver(), chain);
    record(engine, call, chain);
    return call.receiver();
  }

  private static Obj other(Engine engine, Invocation call, Obj chain, String name) {
    boolean inVerb = chain.field("verb") != null;
    switch (name) {
      case "consumes", "produces" -> {
        String types = Value.string(call.arg(0));
        if (types != null) {
          return chain.with((inVerb ? "op" : "") + name, new Value.Constant(types));
        }
      }
      case "type", "outType" -> {
        if (call.arg(0) instanceof Value.TypeValue type && inVerb) {
          return chain.with(name, type);
        }
      }
      case "param" -> {
        return chain.with("pn", Value.NONE).with("pk", Value.NONE).with("pd", Value.NONE).with("pr", Value.NONE);
      }
      case "to", "toD" -> {
        // A REST route may bridge to an HTTP service: that is a call.
        CamelModel.endpoints(engine, call, Obj.of("camelRoute", TypeRef.OBJECT));
      }
      default -> {
        // Descriptions, identifiers, binding modes and the like are not part of the contract.
      }
    }
    return chain;
  }

  private static Obj verb(Invocation call, Obj chain, String verb, Value path) {
    Obj fresh = Obj.of("camelRest", TypeRef.OBJECT);
    for (String keep : List.of("base", "consumes", "produces")) {
      if (chain.field(keep) != null) {
        fresh = fresh.with(keep, chain.field(keep));
      }
    }
    String text = path == null ? "" : Value.string(path);
    Value known = text == null ? path : new Value.Constant(text);
    return fresh.with("verb", new Value.Constant(verb)).with("path", known);
  }

  /** The methods of a parameter definition: name, kind, data type, required. */
  private static Obj parameter(Invocation call, Obj chain) {
    Obj changed = chain;
    switch (call.name()) {
      case "name" -> changed = chain.with("pn", call.arg(0));
      case "type" -> {
        if (call.arg(0) instanceof Value.Typed kind && kind.name() != null) {
          changed = chain.with("pk", new Value.Constant(kind.name()));
        }
      }
      case "dataType" -> changed = chain.with("pd", call.arg(0));
      case "required" -> changed = chain.with("pr", call.arg(0));
      case "endParam" -> {
        // The parameter is complete: it joins those of the operation.
      }
      default -> {
        return chain;
      }
    }
    if (!call.name().equals("endParam")) {
      return changed;
    }
    String name = Value.string(changed.field("pn"));
    if (name == null) {
      return changed;
    }
    String kind = Value.string(changed.field("pk"));
    String type = Value.string(changed.field("pd"));
    boolean required =
        changed.field("pr") instanceof Value.Constant c
            && (Boolean.TRUE.equals(c.value()) || Integer.valueOf(1).equals(c.value()));
    String kindName = kind == null ? "query" : kind;
    return changed.query(
        kindName + ":" + name,
        new Value.Constant((type == null ? "string" : type) + "|" + required));
  }

  /** Records the operation the chain describes, when its path is known. */
  private static void record(Engine engine, Invocation call, Obj chain) {
    String verb = Value.string(chain.field("verb"));
    String base = Value.string(chain.field("base"));
    String path = Value.string(chain.field("path"));
    if (verb == null || base == null || path == null || !call.frame().record()) {
      return;
    }
    List<RestOperation.Parameter> params = new ArrayList<>();
    chain.query().forEach(
        (key, value) -> {
          String[] kind = key.split(":", 2);
          String[] type = Value.string(value).split("\\|", 2);
          params.add(new RestOperation.Parameter(kind[0], kind[1], type[0], Boolean.parseBoolean(type[1])));
        });
    String consumes = first(chain, "opconsumes", "consumes");
    String produces = first(chain, "opproduces", "produces");
    engine.rest(
        new RestOperation(
            CamelModel.join(engine, base, path),
            verb,
            List.copyOf(params),
            type(chain, "type"),
            type(chain, "outType"),
            split(consumes),
            split(produces)));
  }

  private static String first(Obj chain, String own, String general) {
    String value = Value.string(chain.field(own));
    return value != null ? value : Value.string(chain.field(general));
  }

  private static TypeRef type(Obj chain, String name) {
    return chain.field(name) instanceof Value.TypeValue type
            && !type.type().name().equals("java/lang/Void")
        ? type.type()
        : null;
  }

  private static List<String> split(String types) {
    return types == null ? List.of() : List.of(types.split("\\s*,\\s*"));
  }
}
