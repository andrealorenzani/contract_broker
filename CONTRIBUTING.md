# Contributing

Thank you for wanting to improve contract_broker. This guide says how to build the project, run the checks and send a change.

By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Before you start

- For a bug, open an issue with the bug report form. For an idea, open an issue with the feature request form and wait for an answer before you write a large change.
- Questions are welcome too: see [SUPPORT.md](SUPPORT.md).

## Build and test

You need the latest stable Rust, Java 17 or later and Maven. Docker is needed by the broker tests that start a database.

```sh
cargo build                                   # the broker
mvn -f java/pom.xml install                   # the Maven plugin and its libraries
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
scripts/coverage.sh --fail-under 85           # Rust line coverage
scripts/java-coverage.sh --fail-under 85      # Java line coverage
scripts/feature-coverage.sh                   # every requirement has a test
```

## Sending a change

1. Fork the repository and create a branch from `main`.
2. Keep the change small and focused; add or update tests with it.
3. Every Rust and Java file starts with the licence header (`// SPDX-License-Identifier: GPL-3.0-only` and `// Copyright (C) <year> Andrea Lorenzani`).
4. Make sure the checks above pass.
5. Open a pull request and fill in the template.

## Licence

The project is released under the GNU General Public License v3.0 (see [LICENSE](LICENSE)). Your contribution is released under the same licence (assumption: this is what contributors expect; say so in the pull request if you disagree).
