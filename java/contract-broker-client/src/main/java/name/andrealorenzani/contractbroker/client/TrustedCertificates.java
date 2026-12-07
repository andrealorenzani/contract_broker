// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.client;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.cert.Certificate;
import java.security.cert.CertificateException;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManager;
import javax.net.ssl.TrustManagerFactory;
import javax.net.ssl.X509TrustManager;

/**
 * The trust of the JDK with the certificates of further files, for a broker signed by an
 * internal certificate authority. Certificate and host name checks stay as they are.
 */
public final class TrustedCertificates {
  private TrustedCertificates() {}

  /**
   * A TLS context that trusts the JDK's authorities and those of the file.
   *
   * @param file a PEM or DER file with one or more certificates
   * @return the context
   * @throws IllegalArgumentException when the file cannot be read or holds no certificate
   */
  public static SSLContext with(Path file) {
    return with(List.of(file));
  }

  /**
   * A TLS context that trusts the JDK's authorities and those of every file.
   *
   * @param files PEM or DER files, each with one or more certificates
   * @return the context
   * @throws IllegalArgumentException when a file cannot be read or holds no certificate; the
   *     message names it
   */
  public static SSLContext with(List<Path> files) {
    List<Certificate> added = new ArrayList<>();
    for (Path file : files) {
      added.addAll(certificates(file));
    }
    try {
      KeyStore store = KeyStore.getInstance(KeyStore.getDefaultType());
      store.load(null, null);
      int next = 0;
      for (X509Certificate certificate : jdkAuthorities()) {
        store.setCertificateEntry("jdk-" + next++, certificate);
      }
      for (Certificate certificate : added) {
        store.setCertificateEntry("added-" + next++, certificate);
      }
      SSLContext context = SSLContext.getInstance("TLS");
      context.init(null, trustManagers(store), null);
      return context;
    } catch (GeneralSecurityException | IOException e) {
      throw new IllegalStateException("cannot build the trust store", e);
    }
  }

  private static Collection<? extends Certificate> certificates(Path file) {
    Collection<? extends Certificate> found;
    try (InputStream in = Files.newInputStream(file)) {
      found = CertificateFactory.getInstance("X.509").generateCertificates(in);
    } catch (IOException e) {
      throw new IllegalArgumentException("cannot read the CA certificate file " + file, e);
    } catch (CertificateException e) {
      throw noCertificate(file, e);
    }
    if (found.isEmpty()) {
      throw noCertificate(file, null);
    }
    return found;
  }

  private static IllegalArgumentException noCertificate(Path file, Exception cause) {
    return new IllegalArgumentException(
        "the CA certificate file " + file + " holds no certificate", cause);
  }

  private static X509Certificate[] jdkAuthorities() throws GeneralSecurityException {
    for (TrustManager manager : trustManagers(null)) {
      if (manager instanceof X509TrustManager trust) {
        return trust.getAcceptedIssuers();
      }
    }
    return new X509Certificate[0];
  }

  /** The trust managers of a store; of the JDK's own store for null. */
  private static TrustManager[] trustManagers(KeyStore store) throws GeneralSecurityException {
    TrustManagerFactory factory =
        TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
    factory.init(store);
    return factory.getTrustManagers();
  }
}
