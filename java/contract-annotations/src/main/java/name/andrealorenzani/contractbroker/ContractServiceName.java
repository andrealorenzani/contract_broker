// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Gives the service an alias that other services may use in {@link ContractProvider}. Put it on
 * one class of the project, usually the Spring Boot application class. The alias is published with
 * the service and must be unique in the broker.
 *
 * <p>It is read from the compiled classes and has no effect at run time.
 */
@Documented
@Retention(RetentionPolicy.CLASS)
@Target(ElementType.TYPE)
public @interface ContractServiceName {
  /** The alias: letters, digits, '.', '_' or '-', starting with a letter or digit. */
  String value();
}
