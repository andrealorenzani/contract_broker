// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpsConfigurator;
import com.sun.net.httpserver.HttpsServer;
import java.io.InputStream;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.time.Duration;
import java.util.List;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class TrustedCertificatesTest {
  private static final char[] PASSWORD = "test-only".toCharArray();

  @TempDir Path directory;

  /** Runs the keytool of the running JDK. */
  private void keytool(String... arguments) throws Exception {
    List<String> command = new java.util.ArrayList<>();
    command.add(Path.of(System.getProperty("java.home"), "bin", "keytool").toString());
    command.addAll(List.of(arguments));
    command.addAll(List.of("-storetype", "PKCS12", "-storepass", new String(PASSWORD)));
    if (!List.of(arguments).contains("-alias")) {
      command.addAll(List.of("-alias", "broker"));
    }
    Process process =
        new ProcessBuilder(command).redirectErrorStream(true).directory(directory.toFile()).start();
    String output = new String(process.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
    assertEquals(0, process.waitFor(), output);
  }

  // covers: REQ-105
  @Test
  void aBrokerOfAnInternalAuthorityIsTrustedWithItsFileOnly() throws Exception {
    keytool("-genkeypair", "-keystore", "server.p12", "-keyalg", "EC", "-dname", "CN=broker",
        "-ext", "SAN=ip:127.0.0.1", "-validity", "2");
    keytool("-exportcert", "-keystore", "server.p12", "-rfc", "-file", "ca.pem");
    KeyStore keys = KeyStore.getInstance("PKCS12");
    try (InputStream in = Files.newInputStream(directory.resolve("server.p12"))) {
      keys.load(in, PASSWORD);
    }
    KeyManagerFactory managers =
        KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
    managers.init(keys, PASSWORD);
    SSLContext serving = SSLContext.getInstance("TLS");
    serving.init(managers.getKeyManagers(), null, null);

    HttpsServer server = HttpsServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.setHttpsConfigurator(new HttpsConfigurator(serving));
    server.createContext(
        "/",
        exchange -> {
          exchange.sendResponseHeaders(204, -1);
          exchange.close();
        });
    server.start();
    try {
      URI base = URI.create("https://127.0.0.1:" + server.getAddress().getPort());
      Duration wait = Duration.ofSeconds(5);
      SSLContext trusting = TrustedCertificates.with(directory.resolve("ca.pem"));
      try (BrokerClient client = new BrokerClient(base, "cbt_x", wait, trusting)) {
        client.register("billing", null);
      }
      try (BrokerClient client = new BrokerClient(base, "cbt_x", wait)) {
        assertThrows(UnreachableBrokerException.class, () -> client.register("billing", null));
      }
    } finally {
      server.stop(0);
    }
  }

  private HttpsServer localhostServer(String... extensions) throws Exception {
    List<String> arguments = new java.util.ArrayList<>(List.of(
        "-genkeypair", "-keystore", "local.p12", "-keyalg", "EC", "-dname", "CN=localhost",
        "-validity", "2", "-ext", "san=dns:localhost,ip:127.0.0.1"));
    arguments.addAll(List.of(extensions));
    keytool(arguments.toArray(String[]::new));
    keytool("-exportcert", "-keystore", "local.p12", "-rfc", "-file", "local.pem");
    KeyStore keys = KeyStore.getInstance("PKCS12");
    try (InputStream in = Files.newInputStream(directory.resolve("local.p12"))) {
      keys.load(in, PASSWORD);
    }
    KeyManagerFactory managers =
        KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
    managers.init(keys, PASSWORD);
    SSLContext serving = SSLContext.getInstance("TLS");
    serving.init(managers.getKeyManagers(), null, null);
    HttpsServer server = HttpsServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.setHttpsConfigurator(new HttpsConfigurator(serving));
    server.createContext(
        "/",
        exchange -> {
          exchange.sendResponseHeaders(204, -1);
          exchange.close();
        });
    server.start();
    return server;
  }

  // covers: REQ-123, REQ-105
  @Test
  void aSelfSignedLocalhostCertificateIsTrustedThroughItsFileWithOrWithoutTheCaFlag()
      throws Exception {
    // The leaf of the launcher has no CA flag; the JDK accepts a self-signed trust entry either way.
    for (String[] extensions : new String[][] {{}, {"-ext", "bc:c"}}) {
      HttpsServer server = localhostServer(extensions);
      try {
        Duration wait = Duration.ofSeconds(5);
        SSLContext trusting = TrustedCertificates.with(directory.resolve("local.pem"));
        for (String host : List.of("localhost", "127.0.0.1")) {
          URI base = URI.create("https://" + host + ":" + server.getAddress().getPort());
          try (BrokerClient client = new BrokerClient(base, "cbt_x", wait, trusting)) {
            client.register("billing", null);
          }
          try (BrokerClient client = new BrokerClient(base, "cbt_x", wait)) {
            assertThrows(UnreachableBrokerException.class, () -> client.register("billing", null));
          }
        }
      } finally {
        server.stop(0);
        Files.deleteIfExists(directory.resolve("local.p12"));
        Files.deleteIfExists(directory.resolve("local.pem"));
      }
    }
  }

  // covers: REQ-146, REQ-123, REQ-105
  @Test
  void aServerCertificateSignedByTheAuthorityIsTrustedThroughTheAuthorityFileOnly()
      throws Exception {
    // An authority (CA, no names) and a server certificate for localhost and 127.0.0.1 that it signs.
    keytool("-genkeypair", "-alias", "ca", "-keystore", "ca.p12", "-keyalg", "EC",
        "-dname", "CN=contract_broker local CA", "-ext", "bc:c", "-ext", "ku:c=keyCertSign,cRLSign",
        "-validity", "2");
    keytool("-exportcert", "-alias", "ca", "-keystore", "ca.p12", "-rfc", "-file", "ca.pem");
    keytool("-genkeypair", "-alias", "server", "-keystore", "server.p12", "-keyalg", "EC",
        "-dname", "CN=localhost", "-validity", "2");
    keytool("-certreq", "-alias", "server", "-keystore", "server.p12", "-file", "server.csr");
    keytool("-gencert", "-alias", "ca", "-keystore", "ca.p12", "-infile", "server.csr",
        "-outfile", "server-signed.pem", "-rfc", "-validity", "2",
        "-ext", "san=dns:localhost,ip:127.0.0.1", "-ext", "eku=serverAuth");
    keytool("-importcert", "-alias", "ca", "-keystore", "server.p12", "-file", "ca.pem",
        "-noprompt");
    keytool("-importcert", "-alias", "server", "-keystore", "server.p12",
        "-file", "server-signed.pem", "-noprompt");
    KeyStore keys = KeyStore.getInstance("PKCS12");
    try (InputStream in = Files.newInputStream(directory.resolve("server.p12"))) {
      keys.load(in, PASSWORD);
    }
    KeyManagerFactory managers =
        KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
    managers.init(keys, PASSWORD);
    SSLContext serving = SSLContext.getInstance("TLS");
    serving.init(managers.getKeyManagers(), null, null);
    HttpsServer server = HttpsServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.setHttpsConfigurator(new HttpsConfigurator(serving));
    server.createContext(
        "/",
        exchange -> {
          exchange.sendResponseHeaders(204, -1);
          exchange.close();
        });
    server.start();
    try {
      Duration wait = Duration.ofSeconds(5);
      SSLContext trusting = TrustedCertificates.with(directory.resolve("ca.pem"));
      for (String host : List.of("localhost", "127.0.0.1")) {
        URI base = URI.create("https://" + host + ":" + server.getAddress().getPort());
        try (BrokerClient client = new BrokerClient(base, "cbt_x", wait, trusting)) {
          client.register("billing", null);
        }
        try (BrokerClient client = new BrokerClient(base, "cbt_x", wait)) {
          assertThrows(UnreachableBrokerException.class, () -> client.register("billing", null));
        }
      }
    } finally {
      server.stop(0);
    }
  }

  // covers: REQ-123
  @Test
  void theSameClientReachesALoopbackBrokerOverPlainHttp() throws Exception {
    com.sun.net.httpserver.HttpServer server =
        com.sun.net.httpserver.HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
    server.createContext(
        "/",
        exchange -> {
          exchange.sendResponseHeaders(204, -1);
          exchange.close();
        });
    server.start();
    try {
      URI base = BrokerAddress.parse("http://127.0.0.1:" + server.getAddress().getPort() + "/");
      assertTrue(BrokerAddress.isPlainLoopback(base));
      try (BrokerClient client = new BrokerClient(base, "cbt_x", Duration.ofSeconds(5))) {
        client.register("billing", null);
      }
    } finally {
      server.stop(0);
    }
  }

  // covers: REQ-105
  @Test
  void aFileThatIsMissingOrHasNoCertificateIsRefused() throws Exception {
    Path empty = Files.writeString(directory.resolve("empty.pem"), "");
    Path text = Files.writeString(directory.resolve("text.pem"), "not a certificate");
    for (Path file : List.of(directory.resolve("absent.pem"), empty, text)) {
      IllegalArgumentException refused =
          assertThrows(IllegalArgumentException.class, () -> TrustedCertificates.with(file));
      assertTrue(refused.getMessage().contains(file.getFileName().toString()),
          refused.getMessage());
    }
  }

  // covers: REQ-154
  @Test
  void everyFileOfAListIsTrustedAndTheOneThatIsWrongIsNamed() throws Exception {
    HttpsServer server = localhostServer();
    try {
      keytool("-genkeypair", "-keystore", "other.p12", "-keyalg", "EC", "-dname", "CN=other",
          "-validity", "2");
      keytool("-exportcert", "-keystore", "other.p12", "-rfc", "-file", "other.pem");
      Path other = directory.resolve("other.pem");
      Path local = directory.resolve("local.pem");
      URI base = URI.create("https://127.0.0.1:" + server.getAddress().getPort());
      // The authority of the server is the second of the list.
      SSLContext trusting = TrustedCertificates.with(List.of(other, local));
      try (BrokerClient client =
          new BrokerClient(base, "cbt_x", Duration.ofSeconds(5), trusting)) {
        client.register("billing", null);
      }
      IllegalArgumentException refused =
          assertThrows(
              IllegalArgumentException.class,
              () -> TrustedCertificates.with(List.of(local, directory.resolve("absent.pem"))));
      assertTrue(refused.getMessage().contains("absent.pem"), refused.getMessage());
    } finally {
      server.stop(0);
    }
  }
}
