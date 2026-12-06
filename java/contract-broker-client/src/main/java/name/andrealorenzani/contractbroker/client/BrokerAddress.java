// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/**
 * Validation of the broker URL: {@code https://} to any host, and plain {@code http://} only to the
 * literal host {@code 127.0.0.1} (the same machine). Every other plain URL is refused, so a team
 * token never leaves the machine without encryption.
 */
public final class BrokerAddress {
  /** The one host that plain HTTP may name. */
  public static final String PLAIN_HOST = "127.0.0.1";

  private BrokerAddress() {}

  /** The base URL without a trailing slash. */
  public static URI parse(String url) {
    if (url == null || url.isBlank()) {
      throw new IllegalArgumentException("no broker URL: set <brokerUrl> or -Dcontractbroker.url");
    }
    URI uri;
    try {
      uri = new URI(url.trim().replaceAll("/+$", ""));
    } catch (URISyntaxException e) {
      throw new IllegalArgumentException("the broker URL is not valid", e);
    }
    String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.ROOT);
    if (uri.getHost() == null || !(scheme.equals("http") || scheme.equals("https"))) {
      throw new IllegalArgumentException("the broker URL must be an http or https URL");
    }
    if (uri.getUserInfo() != null || uri.getQuery() != null || uri.getFragment() != null) {
      throw new IllegalArgumentException(
          "the broker URL must not hold credentials, a query or a fragment");
    }
    if (scheme.equals("http") && !uri.getHost().equals(PLAIN_HOST)) {
      throw new IllegalArgumentException(
          "the broker URL must start with https://; plain http:// is accepted only to "
              + PLAIN_HOST
              + " (this machine), not to "
              + uri.getHost());
    }
    return uri;
  }

  /**
   * Whether this address is plain HTTP to this machine, the accepted exception: the token travels
   * without encryption, on the machine only.
   */
  public static boolean isPlainLoopback(URI uri) {
    return uri.getScheme().equalsIgnoreCase("http");
  }
}
