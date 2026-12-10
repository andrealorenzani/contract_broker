# contract_broker_annotations

The annotation that [contract_broker](https://github.com/andrealorenzani/contract_broker) reads in a
Flutter or Dart app to know which service each HTTP call goes to.

```dart
import 'package:contract_broker_annotations/contract_broker_annotations.dart';

@ContractProvider('orders') // the name, or alias, of the service in the broker
class OrdersClient {
  // calls made with package:http or package:dio
}
```

The annotation goes on a class or on a method; the one nearest to a call wins. It is constant
metadata: nothing of it reaches the release build of the app.

The calls are published and checked by the package `contract_broker_flutter`, added as a
development dependency:

```sh
dart run contract_broker_flutter verify
dart run contract_broker_flutter publish
```

## Licence

BSD-3-Clause, so that an app of any licence may depend on this package.
Copyright (C) 2026 Andrea Lorenzani.
