# contract_broker_flutter

Contract testing for Flutter apps (Android and iOS) with
[contract_broker](https://github.com/andrealorenzani/contract_broker): it reads the HTTP calls of
the app's Dart code, publishes them to the broker, and checks them against the services they call.
The app is never run, and no phone talks to the broker.

## Set up

```yaml
# pubspec.yaml
dependencies:
  contract_broker_annotations: ^2.0.1
dev_dependencies:
  contract_broker_flutter: ^2.0.1
```

```yaml
# contract_broker.yaml, next to pubspec.yaml
broker: https://broker.example.org
environment: test
```

Name the service of each API client:

```dart
@ContractProvider('orders')
class OrdersClient {
  OrdersClient(this.client);

  final http.Client client;

  Future<Order> order(int id) async {
    final response = await client.get(Uri.parse('$baseUrl/orders/$id'));
    return Order.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
  }
}
```

## Commands

Run `flutter pub get` first. The team token is read from the environment variable
`CONTRACT_BROKER_TOKEN` only; never write it in a file of the project.

| Command | What it does |
|---|---|
| `dart run contract_broker_flutter verify` | checks the app's calls against the services; fails when one no longer matches |
| `dart run contract_broker_flutter publish` | sends the app's calls to the broker, under the name and version of `pubspec.yaml` (without `+build`), so that a service build fails before it breaks the app |
| `dart run contract_broker_flutter scan` | prints what is read from the code; contacts nobody |

Options: `--project <folder>`, `--broker <url>`, `--environment <name>`, `--mode <mode>`,
`--current-branch <name>` (for a CI checkout without a branch).

## Settings

| Key of `contract_broker.yaml` | Meaning | Default |
|---|---|---|
| `broker` | broker URL; `https://`, or `http://` to `127.0.0.1` only | none |
| `environment` | environment to check against (needed by `verify`) | none |
| `service` | name of the app in the broker | the `name` of `pubspec.yaml` |
| `mode` | `fail`, `warn` or `ignore` | `fail` |
| `branch` | the only branch `publish` acts on | `main` |
| `caCertificate` | file with the certificate authority of the broker, relative to the project | the system's |

For a broker whose certificate authority the machine does not know, set the environment variable
`CONTRACT_BROKER_CA_CERTIFICATE` to its PEM file; it wins over `caCertificate`.

## What is read

- Calls of `package:http` (`get`, `post`, `put`, `patch`, `delete`, `head`, `read`, `send` with a
  `Request` written next to it, and the top-level functions) and of `package:dio` (`get`, `post`,
  `put`, `patch`, `delete`, `head`, `request` and their `Uri` forms).
- The URL: a string literal, constants, interpolations (`'$baseUrl/orders/$id'`), `Uri.parse`,
  `Uri.https`.
- Query parameters and headers: maps with constant keys.
- Request bodies: the map that the `toJson` of the class sent builds, written by hand or generated.
- Responses: the keys read by the `fromJson` of the class the response is decoded into.

Everything else is reported as unresolved, never guessed.

## Licence

GPL-3.0-only. Copyright (C) 2026 Andrea Lorenzani.
