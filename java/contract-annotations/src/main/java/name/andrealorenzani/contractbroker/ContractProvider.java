// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Names the provider that is called. Put it on a client class, a client method, an OpenFeign or
 * {@code @HttpExchange} interface, or the {@code @Bean} method that builds the HTTP client. When
 * several apply, the nearest one wins: method, then class or interface, then bean.
 *
 * <p>It is read from the compiled classes and has no effect at run time.
 */
@Documented
@Retention(RetentionPolicy.CLASS)
@Target({ElementType.TYPE, ElementType.METHOD})
public @interface ContractProvider {
  /** The service name of the provider, as it is known to the broker. */
  String value();

  /** The provider is outside the organisation and publishes nothing to the broker. */
  boolean external() default false;

  /**
   * How severe it is for this project that the provider is unavailable: the broker sends it to the
   * provider's team when an outage is declared.
   */
  Severity severity() default Severity.HIGH;

  /** From the least to the most severe. */
  enum Severity {
    /** This project keeps working. */
    WARNING,
    /** The default. */
    HIGH,
    /** This project cannot work. */
    CRITICAL
  }
}
