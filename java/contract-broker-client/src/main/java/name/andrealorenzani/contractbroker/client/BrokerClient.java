// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import name.andrealorenzani.contractbroker.core.Json;
import name.andrealorenzani.contractbroker.core.check.VerificationRun;
import name.andrealorenzani.contractbroker.core.model.ClientDefinition;
import java.io.IOException;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import javax.net.ssl.SSLContext;

/**
 * The broker REST API. The token is sent only in the {@code Authorization} header of writes,
 * redirects are not followed, and no message ever repeats the token.
 */
public final class BrokerClient implements AutoCloseable {
  private final URI base;
  private final String token;
  private final Duration timeout;
  private final HttpClient http;

  /**
   * Creates a client.
   *
   * @param base the broker URL, as returned by {@link BrokerAddress#parse}
   * @param token the team token, or null for reads only
   * @param timeout the longest time to connect and to wait for an answer
   */
  public BrokerClient(URI base, String token, Duration timeout) {
    this(base, token, timeout, null);
  }

  /**
   * Creates a client that trusts the authorities of a TLS context.
   *
   * @param base the broker URL, as returned by {@link BrokerAddress#parse}
   * @param token the team token, or null for reads only
   * @param timeout the longest time to connect and to wait for an answer
   * @param trust the context, as made by {@link TrustedCertificates#with}; null for the JDK's
   */
  public BrokerClient(URI base, String token, Duration timeout, SSLContext trust) {
    this.base = base;
    this.token = token == null || token.isBlank() ? null : token.trim();
    this.timeout = timeout;
    HttpClient.Builder builder =
        HttpClient.newBuilder()
            .connectTimeout(timeout)
            .followRedirects(HttpClient.Redirect.NEVER);
    if (trust != null) {
      builder.sslContext(trust);
    }
    this.http = builder.build();
  }

  /** Publishes the endpoint definition of a version. */
  public void publishEndpoints(String service, String version, JsonNode openApi)
      throws BrokerException, UnreachableBrokerException {
    write("PUT", versionPath(service, version) + "/endpoints", openApi);
  }

  /** Publishes the client definition. */
  public void publishClients(ClientDefinition definition)
      throws BrokerException, UnreachableBrokerException {
    write(
        "PUT",
        versionPath(definition.service(), definition.version()) + "/clients",
        definition);
  }

  /**
   * Registers the service to the team of the token, creating it when the broker does not know it.
   * A null alias leaves the alias as it is.
   */
  public void register(String service, String alias)
      throws BrokerException, UnreachableBrokerException {
    ObjectNode body = Json.mapper().createObjectNode();
    if (alias != null) {
      body.put("alias", alias);
    }
    write("PUT", "/services/" + segment(service) + "/registration", body);
  }

  /** Sets the alias of the service; null removes it. */
  public void publishAlias(String service, String alias)
      throws BrokerException, UnreachableBrokerException {
    write(
        "PUT",
        "/services/" + segment(service) + "/alias",
        Json.mapper().createObjectNode().put("alias", alias));
  }

  /** Attaches the definition of an external provider to a version of the consumer. */
  public void publishExternal(String service, String version, String provider, JsonNode openApi)
      throws BrokerException, UnreachableBrokerException {
    write(
        "PUT",
        versionPath(service, version) + "/external/" + segment(provider) + "/swagger",
        openApi);
  }

  /** Sends a verification run. */
  public void postVerification(String service, String version, VerificationRun run)
      throws BrokerException, UnreachableBrokerException {
    write("POST", versionPath(service, version) + "/verifications", run);
  }

  /** The endpoint definition of a provider for an environment, if the broker has one. */
  public Optional<Resolved> resolveEndpoints(String provider, String environment)
      throws BrokerException, UnreachableBrokerException {
    Optional<JsonNode> found =
        read(
            "/services/" + segment(provider) + "/endpoints/resolve?environment="
                + query(environment));
    return found.map(BrokerClient::resolved);
  }

  /** The client definitions of the consumers of a service in an environment. */
  public List<Resolved> consumers(String service, String environment)
      throws BrokerException, UnreachableBrokerException {
    JsonNode body =
        read("/services/" + segment(service) + "/consumers?environment=" + query(environment))
            .orElseThrow(
                () -> new BrokerException(404, "the broker has no consumers route: check its URL"));
    List<Resolved> consumers = new ArrayList<>();
    for (JsonNode consumer : body.path("consumers")) {
      consumers.add(resolved(consumer));
    }
    return consumers;
  }

  /** The definition attached for an external provider, if any. */
  public Optional<JsonNode> external(String consumer, String version, String provider)
      throws BrokerException, UnreachableBrokerException {
    return read(
        versionPath(consumer, version) + "/external/" + segment(provider) + "/swagger");
  }

  @Override
  public void close() {
    // The JDK client of Java 17 has nothing to close; kept for newer runtimes and callers.
  }

  private static Resolved resolved(JsonNode node) {
    return new Resolved(
        node.path("service").asText(),
        node.path("version").asText(),
        node.path("source").asText(),
        node.path("definition"));
  }

  private static String versionPath(String service, String version) throws BrokerException {
    return "/services/" + segment(service) + "/versions/" + segment(version);
  }

  /** One path segment. Values that would change the path are refused. */
  private static String segment(String value) throws BrokerException {
    if (value == null || value.isEmpty() || value.equals(".") || value.equals("..")) {
      throw new BrokerException(0, "invalid name '" + value + "'");
    }
    return URLEncoder.encode(value, StandardCharsets.UTF_8).replace("+", "%20");
  }

  private static String query(String value) {
    return URLEncoder.encode(value, StandardCharsets.UTF_8);
  }

  private HttpRequest.Builder request(String path) {
    return HttpRequest.newBuilder(URI.create(base + "/api/v1" + path))
        .timeout(timeout)
        .header("Accept", "application/json");
  }

  private void write(String method, String path, Object body)
      throws BrokerException, UnreachableBrokerException {
    if (token == null) {
      throw new BrokerException(
          0, "no team token: set CONTRACTBROKER_TOKEN or -Dcontractbroker.token");
    }
    HttpRequest request;
    try {
      request =
          request(path)
              .header("Content-Type", "application/json")
              .header("Authorization", "Bearer " + token)
              .method(
                  method,
                  HttpRequest.BodyPublishers.ofByteArray(Json.mapper().writeValueAsBytes(body)))
              .build();
    } catch (IllegalArgumentException e) {
      // The JDK repeats an invalid header value in its message: that value is the token.
      throw new BrokerException(0, "the team token holds characters that cannot be sent");
    } catch (IOException e) {
      throw new BrokerException(0, "the document cannot be written as JSON");
    }
    HttpResponse<String> response = send(request);
    if (response.statusCode() / 100 != 2) {
      throw failure(method, path, response);
    }
  }

  private Optional<JsonNode> read(String path)
      throws BrokerException, UnreachableBrokerException {
    HttpResponse<String> response = send(request(path).GET().build());
    if (response.statusCode() == 404) {
      return Optional.empty();
    }
    if (response.statusCode() != 200) {
      throw failure("GET", path, response);
    }
    try {
      return Optional.of(Json.mapper().readTree(response.body()));
    } catch (IOException e) {
      throw new BrokerException(200, "the broker answered something that is not JSON");
    }
  }

  private HttpResponse<String> send(HttpRequest request)
      throws BrokerException, UnreachableBrokerException {
    HttpResponse<String> response;
    try {
      response = http.send(request, HttpResponse.BodyHandlers.ofString());
    } catch (IOException e) {
      throw new UnreachableBrokerException(
          redact("the broker at " + base + " cannot be reached: " + e), e);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new UnreachableBrokerException("interrupted while waiting for the broker", e);
    }
    int status = response.statusCode();
    if (status == 502 || status == 503 || status == 504) {
      throw new UnreachableBrokerException(
          "the broker at " + base + " is not available (HTTP " + status + ")");
    }
    return response;
  }

  private BrokerException failure(String method, String path, HttpResponse<String> response) {
    String detail = "";
    try {
      detail = Json.mapper().readTree(response.body()).path("message").asText("");
    } catch (IOException e) {
      // The status alone describes an answer that is not from the broker.
    }
    return new BrokerException(
        response.statusCode(),
        redact(
            "the broker refused " + method + " " + path + " with HTTP " + response.statusCode()
                + (detail.isEmpty() ? "" : ": " + detail)));
  }

  private String redact(String message) {
    return token == null ? message : message.replace(token, "<token>");
  }
}
