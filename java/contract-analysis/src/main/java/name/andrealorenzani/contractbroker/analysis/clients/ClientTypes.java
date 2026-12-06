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
  static final String HC5_CLIENT = "org/apache/hc/client5/http/impl/classic/CloseableHttpClient";
  static final String HC5_INTERFACE = "org/apache/hc/client5/http/classic/HttpClient";
  static final String HC5_BUILDER = "org/apache/hc/client5/http/impl/classic/HttpClientBuilder";
  static final String RETROFIT = "retrofit2/Retrofit";
  static final String PRODUCER_TEMPLATE = "org/apache/camel/ProducerTemplate";
  static final String FLUENT_TEMPLATE = "org/apache/camel/FluentProducerTemplate";

  private ClientTypes() {}

  /** The library of a client type, or null. */
  static String library(String type) {
    return switch (type) {
      case REST_TEMPLATE, REST_OPERATIONS -> "resttemplate";
      case REST_CLIENT -> "restclient";
      case WEB_CLIENT -> "webclient";
      case OK_CLIENT -> "okhttp";
      case HC5_CLIENT, HC5_INTERFACE -> "httpclient5";
      case RETROFIT -> "retrofit";
      case PRODUCER_TEMPLATE, FLUENT_TEMPLATE -> "camel";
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
    if (type.equals(HC5_BUILDER)) {
      return "httpclient5";
    }
    if (type.equals(RETROFIT + "$Builder")) {
      return "retrofit";
    }
    return null;
  }

  static boolean isClient(String type) {
    return library(type) != null || builderLibrary(type) != null;
  }
}
