# Business: Gradle and Kotlin (1.0.1)

Until 1.0.1 the Maven plugin serves Maven projects written in Java. Teams that build with Gradle, or that write their Spring Boot services in Kotlin, cannot publish or verify their contracts. This document adds both, with the same rules as Maven and Java.

## Users

- **Gradle teams**: Spring Boot 3.x projects built with Gradle, in the Groovy or the Kotlin build script.
- **Kotlin teams**: Spring Boot 3.x services written in Kotlin.

## Requirements

- REQ-164 (implemented): A Gradle plugin in `java/` publishes and verifies the contracts of Spring Boot 3.x projects built with Gradle, with its own publish and verify tasks and the rules of REQ-010 to REQ-024. Build scripts in Groovy and in Kotlin are both supported. The project's version is the one Gradle gives it.
- REQ-165 (implemented): Spring Boot 3.x services written in Kotlin are analysed from their compiled classes, with the same rules as the Java sources (REQ-012 to REQ-014). The Kotlin source files are not read.

## Decisions

- Projects that use neither Maven nor Gradle, and projects that use neither Spring Boot 3.x nor Camel 4, still stop the build with a clear message (REQ-017, MINOR).
- The Maven plugin's rules, its configuration names and the broker's API do not change for Gradle projects (MINOR).

## Out of scope (1.0.1)

- Gradle projects without Spring Boot 3.x, Kotlin Multiplatform, and Spring Boot 2.x.

## Known limitations (expected)

- A Gradle or Kotlin construct that the analysis does not read is reported as unresolved or undeclared (REQ-028, REQ-018), not guessed.
