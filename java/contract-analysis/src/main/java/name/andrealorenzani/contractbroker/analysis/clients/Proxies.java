// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.TypeRef;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;

/**
 * {@code HttpServiceProxyFactory}: remembers which client, and so which base URL and provider,
 * serves each HTTP interface.
 */
final class Proxies {
  private static final String FACTORY = "org/springframework/web/service/invoker/HttpServiceProxyFactory";

  private final Map<String, Obj> clients = new HashMap<>();

  static boolean handles(String owner) {
    return owner.startsWith(FACTORY)
        || owner.endsWith("/support/RestClientAdapter")
        || owner.endsWith("/support/WebClientAdapter")
        || owner.endsWith("/support/RestTemplateAdapter");
  }

  /** The client that serves an interface. */
  Optional<Obj> client(String type) {
    return Optional.ofNullable(clients.get(type));
  }

  Value invoke(Invocation call) {
    Obj factory = Obj.of("proxy", TypeRef.OBJECT);
    switch (call.name()) {
      case "create", "forClient" -> {
        return call.allocate(with(factory, call.state().object(call.arg(0))), "");
      }
      case "builderFor" -> {
        Obj adapter = call.state().object(call.arg(0));
        return call.allocate(adapter == null ? factory : adapter, "");
      }
      case "builder" -> {
        return call.allocate(factory, "");
      }
      case "exchangeAdapter" -> {
        Obj adapter = call.state().object(call.arg(0));
        if (adapter != null) {
          call.state().update(call.receiver(), adapter);
        }
        return call.receiver();
      }
      case "createClient" -> {
        register(call);
        return null;
      }
      default -> {
        return call.receiver();
      }
    }
  }

  private static Obj with(Obj proxy, Obj client) {
    if (client == null) {
      return proxy;
    }
    for (var field : client.fields().entrySet()) {
      proxy = proxy.with(field.getKey(), field.getValue());
    }
    return proxy.headersFrom(client);
  }

  private void register(Invocation call) {
    if (call.arg(0) instanceof Value.TypeValue type) {
      bind(
          call,
          type.type().name(),
          call.target() == null ? Obj.of("proxy", TypeRef.OBJECT) : call.target());
    }
  }

  /** Remembers the client that serves an interface, with the provider written around the call. */
  void bind(Invocation call, String type, Obj client) {
    Obj bound = client;
    Optional<Provider> provider = Engine.provider(call.frame(), bound);
    if (provider.isPresent()) {
      bound = provider.get().applyTo(bound);
    }
    // The first factory evaluated is the one with the injected values.
    clients.putIfAbsent(type, bound);
  }
}
