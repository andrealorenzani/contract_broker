# Usage: contract tests in CI, on the release branch

Since 2.1.0 the contract plugins are off by default: the Maven plugin, the Gradle plugin and the Flutter Gradle plugin do nothing in a build until the switch `contractbroker.skip` is `false`. A build on a developer machine, or a build of a feature branch, therefore runs no contract test and needs no broker. The CI job of the release branch sets the switch, so the contracts are checked only when the release is built.

## The switch

| Plugin | Enable for one build | Enable in the build file |
|---|---|---|
| Maven | `mvn install -Dcontractbroker.skip=false` | `<contractbroker.skip>false</contractbroker.skip>` in the `properties` of the POM |
| Gradle | `./gradlew build -Pcontractbroker.skip=false` | `contractBroker { skip = false }` |
| Flutter Gradle (Android) | `./gradlew assembleRelease -Pcontractbroker.skip=false` | `contractBrokerFlutter { skip = false }` |

The default is `true`. With `true`, `mvn install` runs neither the verification nor the publication. A build that sets `false` also needs the broker address and the team token of the service: see [Maven plugin](usage-plugin.md) for the POM and the token (`CONTRACTBROKER_TOKEN`).

## GitHub Actions

One job checks the release branch with the switch, and every other branch builds without it. The branch pattern `release/` is an example: replace it with the name of the release branch of the team.

```yaml
name: build
on:
  push:
    branches: [main, "release/**"]
  pull_request:

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: "21"
      - name: Build, and check the contracts on the release branch only
        env:
          CONTRACTBROKER_TOKEN: ${{ secrets.CONTRACTBROKER_TOKEN }}
          RELEASE_BRANCH: ${{ startsWith(github.ref, 'refs/heads/release/') }}
        run: |
          if [ "$RELEASE_BRANCH" = "true" ]; then
            mvn -B install -Dcontractbroker.skip=false
          else
            mvn -B install
          fi
```

The token is a secret of the repository (`CONTRACTBROKER_TOKEN`). Keep it out of the POM and out of the logs.

## GitLab CI

The same rule with a branch condition in the script:

```yaml
build:
  image: maven:3.9-eclipse-temurin-21
  script:
    - |
      if [ "${CI_COMMIT_BRANCH#release/}" != "$CI_COMMIT_BRANCH" ]; then
        mvn -B install -Dcontractbroker.skip=false
      else
        mvn -B install
      fi
```

Set `CONTRACTBROKER_TOKEN` as a masked variable of the project. The condition `CI_COMMIT_BRANCH#release/` is true for a branch whose name starts with `release/`; replace the prefix with the name of the release branch of the team.

## Checking the release branch by hand

Run the same command on the release branch on a developer machine, with the broker of the machine (see [Local stack](usage-local-stack.md)):

```sh
mvn -B install -Dcontractbroker.skip=false
```

## What the release branch does not do

- The contract test is not run on `main` or on a feature branch: those builds set no switch.
- A build without the switch does not contact the broker, so a broker outage does not stop it.
- The default is set in the plugins, not in the CI: a job that forgets the switch checks nothing, and a job that sets it checks every time it runs.
