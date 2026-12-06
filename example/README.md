# Example

Two small Spring Boot services that use the contract broker.

- `producer` offers `GET /bookings/{id}` and takes the alias `BookingEngine` with `@ContractServiceName`.
- `consumer` calls it with a `RestTemplate` marked `@ContractProvider("BookingEngine")`.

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

1. Start the broker on this machine in plain HTTP, with a database:
   `contract_broker serve --listen 127.0.0.1:8080` (set `CONTRACTBROKER_DATABASE_URL`).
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
