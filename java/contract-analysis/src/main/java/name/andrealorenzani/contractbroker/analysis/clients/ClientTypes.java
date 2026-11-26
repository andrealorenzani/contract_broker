// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

/** The names of the supported HTTP libraries. */
final class ClientTypes {
  static final String REST_TEMPLATE = "org/springframework/web/client/RestTemplate";
  static final String REST_OPERATIONS = "org/springframework/web/client/RestOperations";
  static final String REST_CLIENT = "org/springframework/web/client/RestClient";
  static final String WEB_CLIENT = "org/springframework/web/reactive/function/client/WebClient";
  static final String OK_CLIENT = "okhttp3/OkHttpClient";

  private ClientTypes() {}

  /** The library of a client type, or null. */
  static String library(String type) {
    return switch (type) {
      case REST_TEMPLATE, REST_OPERATIONS -> "resttemplate";
      case REST_CLIENT -> "restclient";
      case WEB_CLIENT -> "webclient";
      case OK_CLIENT -> "okhttp";
      default -> null;
    };
  }

  /** The library of the builder of a client, or null. */
  static String builderLibrary(String type) {
    if (type.endsWith("/RestTemplateBuilder")) {
      return "resttemplate";
    }
    if (type.equals(REST_CLIENT + "$Builder")) {
      return "restclient";
    }
    if (type.equals(WEB_CLIENT + "$Builder")) {
      return "webclient";
    }
    if (type.equals(OK_CLIENT + "$Builder")) {
      return "okhttp";
    }
    return null;
  }

  static boolean isClient(String type) {
    return library(type) != null || builderLibrary(type) != null;
  }
}
