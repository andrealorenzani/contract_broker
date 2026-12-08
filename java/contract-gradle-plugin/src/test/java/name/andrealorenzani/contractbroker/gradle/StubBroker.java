// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** A broker that accepts every write, has no consumer and knows no provider. */
final class StubBroker implements AutoCloseable {
  final List<String> requests = Collections.synchronizedList(new ArrayList<>());
  private final HttpServer server;

  StubBroker() throws IOException {
    server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.createContext(
        "/",
        exchange -> {
          String path = exchange.getRequestURI().getPath().replace("/api/v1", "");
          String body =
              new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8);
          requests.add(exchange.getRequestMethod() + " " + path + " " + body);
          int status = 204;
          byte[] answer = new byte[0];
          if (path.endsWith("/consumers")) {
            status = 200;
            answer = "{\"consumers\":[]}".getBytes(StandardCharsets.UTF_8);
          } else if (path.endsWith("/endpoints/resolve")
              || (path.endsWith("/swagger") && "GET".equals(exchange.getRequestMethod()))) {
            status = 404;
            answer = "{\"error\":\"not_found\"}".getBytes(StandardCharsets.UTF_8);
          }
          exchange.sendResponseHeaders(status, answer.length == 0 ? -1 : answer.length);
          exchange.getResponseBody().write(answer);
          exchange.close();
        });
    server.start();
  }

  String url() {
    return "http://127.0.0.1:" + server.getAddress().getPort();
  }

  /** The request lines without their bodies. */
  List<String> lines() {
    return List.copyOf(requests).stream()
        .map(r -> r.substring(0, r.indexOf(' ', r.indexOf(' ') + 1)))
        .toList();
  }

  @Override
  public void close() {
    server.stop(0);
  }
}
