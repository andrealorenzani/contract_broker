// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import com.fasterxml.jackson.databind.JsonNode;
import com.sun.net.httpserver.HttpServer;
import name.andrealorenzani.contractbroker.core.Json;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A broker that answers prepared responses and remembers what it receives. */
final class FakeBroker implements AutoCloseable {
  record Request(String method, String path, String authorization, String body) {
    JsonNode json() {
      try {
        return Json.mapper().readTree(body);
      } catch (IOException e) {
        throw new AssertionError(e);
      }
    }
  }

  private record Answer(int status, String body) {}

  final List<Request> requests = new ArrayList<>();
  private final Map<String, Answer> answers = new LinkedHashMap<>();
  private final HttpServer server;

  FakeBroker() throws IOException {
    server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.createContext(
        "/",
        exchange -> {
          String method = exchange.getRequestMethod();
          String path = exchange.getRequestURI().toString().replaceFirst("^/api/v1", "");
          requests.add(
              new Request(
                  method,
                  path,
                  exchange.getRequestHeaders().getFirst("Authorization"),
                  new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8)));
          Answer answer =
              answers.getOrDefault(
                  method + " " + path,
                  method.equals("GET") ? new Answer(404, "{}") : new Answer(204, ""));
          byte[] bytes = answer.body().getBytes(StandardCharsets.UTF_8);
          exchange.sendResponseHeaders(
              answer.status(), bytes.length == 0 ? -1 : bytes.length);
          exchange.getResponseBody().write(bytes);
          exchange.close();
        });
    server.start();
  }

  void answer(String request, int status, String body) {
    answers.put(request, new Answer(status, body));
  }

  String url() {
    return "http://127.0.0.1:" + server.getAddress().getPort();
  }

  List<String> lines() {
    return requests.stream().map(r -> r.method() + " " + r.path()).toList();
  }

  @Override
  public void close() {
    server.stop(0);
  }
}
