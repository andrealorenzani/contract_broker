// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Flags a field, a record component or a getter of a response type as EXPECTED. On the provider it
 * promises the data is always returned; on the consumer it says the data is needed. A later version
 * of the provider that removes an EXPECTED field breaks the contract.
 *
 * <p>The standard not-null annotations ({@code @NotNull} of Jakarta or javax validation, of
 * JetBrains, {@code @NonNull} of Spring, {@code @Nonnull} of JSR-305) are read as well: they make an
 * input item mandatory.
 *
 * <p>It is read from the compiled classes and has no effect at run time.
 */
@Documented
@Retention(RetentionPolicy.CLASS)
@Target({ElementType.FIELD, ElementType.METHOD, ElementType.RECORD_COMPONENT})
public @interface ContractExpected {}
