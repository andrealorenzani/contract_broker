# Example

Two small Spring Boot services and two Apache Camel services that use the contract broker.

- `producer` offers `GET /bookings/{id}` and takes the alias `BookingEngine` with `@ContractServiceName`.
- `consumer` calls it with a `RestTemplate` marked `@ContractProvider("BookingEngine")`.
- `camel-producer` offers `GET /bookings/{id}` with Apache Camel's REST DSL and takes the alias `CamelBookingEngine` (a broker gives one name to one service).
- `camel-consumer` offers `GET /guests/{booking}` and calls the Camel producer from a route marked `@ContractProvider("CamelBookingEngine")`.

## Build

Until the libraries are published for your version, install them from this repository first (JDK 17 or later):

```sh
mvn -f java/pom.xml install -DskipTests
mvn -f example/producer/pom.xml package -Dcontractbroker.skip=true
mvn -f example/consumer/pom.xml package -Dcontractbroker.skip=true
```

Every POM runs the `verify` and `publish` goals in `package`, and these need a running broker. The
plugin is off by default; these examples switch it on with `<contractbroker.skip>false</contractbroker.skip>`
in their properties (a real project switches it on only for its release build).
`-Dcontractbroker.skip=true` builds without a broker.

## Publish and verify

The POMs reach the broker over HTTPS at its default address, `https://127.0.0.1:8080`. All commands
run from the root of this repository.

1. Make the local certificates, once, and start the broker with a database:

```sh
cargo build --release
./target/release/contract_broker certificate \
  --ca local-tls/ca.crt --ca-key local-tls/ca.key \
  --certificate local-tls/broker.crt --key local-tls/broker.key
export CONTRACTBROKER_DATABASE_URL="sqlite://$PWD/local-tls/example-broker.db"
./target/release/contract_broker serve --tls-cert local-tls/broker.crt --tls-key local-tls/broker.key
```

2. In a second terminal, create a team and a token, and tell the builds which certificate authority
   to trust (`ca.crt`, not the server certificate; the path must be absolute):

```sh
export CONTRACTBROKER_DATABASE_URL="sqlite://$PWD/local-tls/example-broker.db"
./target/release/contract_broker admin team add demo
./target/release/contract_broker admin token issue demo
export CONTRACTBROKER_TOKEN=paste-the-token-printed-above
export CONTRACTBROKER_CA_CERTIFICATE="$PWD/local-tls/ca.crt"
```

   The variable is not needed when the authority is already in the trust store of the JDK.

3. Run the builds, each producer before its consumer:

```sh
mvn -f example/producer/pom.xml package
mvn -f example/consumer/pom.xml package
```

Each service is registered to the team of the token on its first build; nothing has to be granted.
A broker at another address is given with `-Dcontractbroker.url=https://host:port`.

The map page of the broker then shows a line from `example-consumer` to `example-producer`.
Publishing happens only on the `main` branch (`-Dcontractbroker.branch=main` forces it).

The steps of the [usage documents](../docs/usage.md) explain each setting.

## Apache Camel services

`camel-producer` serves on port 8093 and `camel-consumer` on port 8094. The consumer's route calls the producer at the address of the property `booking.url` in its `application.properties` (`http://localhost:8093`), so the two services find each other on one machine.

Publish them with the same broker, token and certificate variable, the producer first:

```sh
mvn -f example/camel-producer/pom.xml package
mvn -f example/camel-consumer/pom.xml package
```

Add `-Dcontractbroker.skip=true` to build them without a broker. The Camel services use Camel 4 on Spring Boot 3.5, the Camel line that runs on that Spring Boot version. The producer uses the REST DSL and the consumer a Java DSL route with `camel-http`.
