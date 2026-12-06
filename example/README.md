# Example

Two small Spring Boot services and two Apache Camel services that use the contract broker.

- `producer` offers `GET /bookings/{id}` and takes the alias `BookingEngine` with `@ContractServiceName`.
- `consumer` calls it with a `RestTemplate` marked `@ContractProvider("BookingEngine")`.
- `camel-producer` offers `GET /bookings/{id}` with Apache Camel's REST DSL and takes the alias `BookingEngine`.
- `camel-consumer` offers `GET /guests/{booking}` and calls the producer from a route marked `@ContractProvider("BookingEngine")`.

## Build

Until the libraries are published for your version, install them from this repository first (JDK 17 or later):

```sh
mvn -f java/pom.xml install -DskipTests
mvn -f example/producer/pom.xml package -Dcontractbroker.skip=true
mvn -f example/consumer/pom.xml package -Dcontractbroker.skip=true
```

Both POMs run the `verify` and `publish` goals in `package`, and these need a running broker.
`-Dcontractbroker.skip=true` builds without one.

## Publish and verify

1. Start the broker on this machine with a database (set `CONTRACTBROKER_DATABASE_URL`). The example POMs reach it over plain HTTP on `127.0.0.1:8080`, the one place where plain HTTP is accepted, so the broker serves HTTPS on a further port: run `contract_broker certificate` once (with the default names and folder), then
   `contract_broker serve --listen 127.0.0.1:8443 --http-listen 127.0.0.1:8080`. The example POMs use the plain address `http://127.0.0.1:8080` (the loopback exception); a POM that reaches the broker at another address must use `https://` and `caCertificate`.
2. Create a team and a token (`contract_broker admin team add demo`, `contract_broker admin token issue demo`)
   and set `CONTRACTBROKER_TOKEN` to it.
3. Run both builds, the producer first:

```sh
mvn -f example/producer/pom.xml package
mvn -f example/consumer/pom.xml package
```

Each service is registered to the team of the token on its first build; nothing has to be granted.

The map page of the broker then shows a line from `example-consumer` to `example-producer`.
Publishing happens only on the `main` branch (`-Dcontractbroker.branch=main` forces it).

The steps of the [usage documents](../docs/usage.md) explain each setting.

## Apache Camel services

`camel-producer` serves on port 8093 and `camel-consumer` on port 8094. The consumer's route calls the producer at the address of the property `booking.url` in its `application.properties` (`http://localhost:8093`), so the two services find each other on one machine.

Publish them after the Spring Boot services, with the same broker and token:

```sh
mvn -f example/camel-producer/pom.xml package
mvn -f example/camel-consumer/pom.xml package
```

Add `-Dcontractbroker.skip=true` to build them without a broker. The Camel services use Camel 4 on Spring Boot 3.5, the Camel line that runs on that Spring Boot version. The analysis reads the Java DSL routes and the REST DSL of the producer and the `camel-http` calls of the consumer; the XML and YAML DSL are not read.
