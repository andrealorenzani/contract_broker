// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;
import java.util.regex.Pattern;

/** Validation of the broker URL. */
public final class BrokerAddress {
  private static final Pattern LOOPBACK_V4 = Pattern.compile("127(\\.\\d{1,3}){3}");

  private BrokerAddress() {}

  /**
   * The base URL without a trailing slash. Plain HTTP is accepted only for a loopback address,
   * unless it is explicitly allowed, because the token would travel unencrypted. Host names are not
   * looked up.
   */
  public static URI parse(String url, boolean allowInsecureHttp) {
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
    if (scheme.equals("http") && !allowInsecureHttp && !isLoopback(uri.getHost())) {
      throw new IllegalArgumentException(
          "plain HTTP to " + uri.getHost() + " is refused because the token would not be encrypted:"
              + " use https, or set contractbroker.allowInsecureHttp=true");
    }
    return uri;
  }

  static boolean isLoopback(String host) {
    return host.equalsIgnoreCase("localhost")
        || host.equals("[::1]")
        || LOOPBACK_V4.matcher(host).matches();
  }
}
