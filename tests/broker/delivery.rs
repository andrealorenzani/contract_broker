// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What the container image and its publication must hold, read from the files that define them.

use std::path::Path;

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The lines without comments, with continued lines joined.
fn instructions(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\\\n", " ")
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

// covers: REQ-041, REQ-044
#[test]
fn the_image_runs_the_service_with_mounted_certificates_and_no_secret() {
    let lines = instructions(&read("Dockerfile"));
    let has = |expected: &str| {
        assert!(
            lines.iter().any(|line| line == expected),
            "{expected}: {lines:#?}"
        );
    };
    // covers: REQ-100
    has(
        "FROM rust:1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS build",
    );
    has("RUN cargo build --release --locked --bin contract_broker");
    has(
        "FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f",
    );
    // covers: REQ-096
    has(r#"HEALTHCHECK CMD ["/usr/local/bin/contract_broker", "health"]"#);
    has("ENV CONTRACTBROKER_LISTEN=0.0.0.0:8443 \
         CONTRACTBROKER_TLS_CERT=/run/contract-broker/tls/tls.crt \
         CONTRACTBROKER_TLS_KEY=/run/contract-broker/tls/tls.key");
    has("EXPOSE 8443");
    has("USER nonroot:nonroot");
    has(r#"ENTRYPOINT ["/usr/local/bin/contract_broker"]"#);
    has(r#"CMD ["serve"]"#);
    // Every source that is compiled in is copied, and nothing else from the build context.
    let copies: Vec<&str> = lines
        .iter()
        .filter(|line| line.starts_with("COPY ") || line.starts_with("ADD "))
        .map(String::as_str)
        .collect();
    assert_eq!(
        copies,
        [
            "COPY Cargo.toml Cargo.lock build.rs ./",
            "COPY src ./src",
            "COPY migrations ./migrations",
            "COPY templates ./templates",
            "COPY static ./static",
            "COPY assets/images/splash_screen.png ./assets/images/splash_screen.png",
            "COPY docs/changelog.md ./docs/changelog.md",
            "COPY releases ./releases",
            "COPY --from=build /build/target/release/contract_broker \
             /usr/local/bin/contract_broker",
        ]
    );
    let text = lines.join("\n");
    for secret in ["DATABASE_URL", "TOKEN", "PASSWORD", "postgres://"] {
        assert!(!text.contains(secret), "{secret}");
    }
    // HTTPS only: no plain setting, and no key or certificate copied into the image.
    assert!(!text.contains("HTTP_LISTEN") && !text.contains("http-listen"));
    assert!(!lines.iter().any(|line| {
        line.starts_with("COPY") && (line.contains(".crt") || line.contains(".key"))
    }));
}

// covers: REQ-041
#[test]
fn only_the_sources_reach_the_image_build() {
    let lines = instructions(&read(".dockerignore"));
    assert_eq!(lines[0], "*", "everything is excluded first");
    let kept: Vec<&str> = lines.iter().filter_map(|l| l.strip_prefix('!')).collect();
    assert_eq!(
        kept,
        [
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "src",
            "migrations",
            "templates",
            "static",
            "assets/images/splash_screen.png",
            "docs/changelog.md",
            "releases",
            "releases/*/RELEASE_NOTES.md"
        ]
    );
    // Of a release only its notes stay: the other files of a snapshot are excluded again.
    assert!(lines.iter().any(|line| line == "releases/*/*"));
    // Certificates and keys are excluded after the exceptions, so none can slip back in.
    let last_kept = lines
        .iter()
        .rposition(|line| line.starts_with('!'))
        .unwrap();
    for pattern in ["**/*.pem", "**/*.crt", "**/*.key"] {
        let at = lines.iter().position(|line| line == pattern);
        assert!(at.is_some_and(|at| at > last_kept), "{pattern}");
    }
}

// covers: REQ-042
#[test]
fn a_version_tag_publishes_the_image_to_the_github_registry() {
    let workflow = read(".github/workflows/build.yml");
    assert!(
        workflow.contains("tags: [\"v*\"]"),
        "tags start the workflow"
    );
    let (before, job) = workflow
        .split_once("\n  container:\n")
        .expect("a container job");
    for expected in [
        // covers: REQ-106
        "needs: [check, java]",
        "if: startsWith(github.ref, 'refs/tags/v')",
        "packages: write",
        "uses: docker/login-action@",
        "registry: ghcr.io",
        "password: ${{ secrets.GITHUB_TOKEN }}",
        "images: ghcr.io/${{ github.repository }}",
        "type=semver,pattern={{version}}",
        "type=raw,value=latest",
        "uses: docker/build-push-action@",
        "platforms: linux/amd64",
        "push: true",
        "tags: ${{ steps.image.outputs.tags }}",
    ] {
        assert!(job.contains(expected), "{expected}");
    }
    assert!(
        !before.contains("packages: write"),
        "only this job may write"
    );
    // Actions are pinned to a commit.
    for line in job.lines().filter(|line| line.contains("uses: ")) {
        let pin = line
            .split('@')
            .nth(1)
            .and_then(|rest| rest.split(' ').next());
        assert!(
            pin.is_some_and(|sha| sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())),
            "{line}"
        );
    }
}

#[test]
fn the_maven_mirror_and_retries_belong_to_the_ci_build_only() {
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow.split_once("\n  java:\n").expect("a java job");
    let (job, _) = rest.split_once("\n  container:\n").expect("a next job");
    let order = [
        "-Daether.transport.http.retryHandler.count=",
        "-Daether.connector.http.retryHandler.count=",
        "uses: actions/setup-java@",
        "uses: actions/cache/restore@",
        "restore-keys:",
        r#"install -D -m 644 java/ci-settings.xml "$HOME/.m2/settings.xml""#,
        "scripts/java-coverage.sh --fail-under 85",
        "uses: actions/cache/save@",
    ];
    let mut from = 0;
    for expected in order {
        let at = job[from..].find(expected);
        from += at.unwrap_or_else(|| panic!("missing or out of order: {expected}"));
    }
    // The mirror is an extra repository: Maven Central stays behind it.
    let settings = read("java/ci-settings.xml");
    assert!(settings.contains("maven-central.storage-download.googleapis.com"));
    assert!(!settings.contains("<mirror>"));
    for module in [
        "",
        "contract-annotations/",
        "contract-core/",
        "contract-broker-client/",
        "contract-analysis/",
        "contract-maven-plugin/",
        "contract-runner/",
        "contract-gradle-plugin/",
        "contract-gradle-marker/",
        "contract-flutter-gradle-plugin/",
        "contract-flutter-gradle-marker/",
    ] {
        let pom = read(&format!("java/{module}pom.xml"));
        for ci_only in ["ci-settings", "storage-download.googleapis.com"] {
            assert!(!pom.contains(ci_only), "{module}pom.xml: {ci_only}");
        }
    }
}

// covers: REQ-060
#[test]
fn only_a_version_tag_publishes_the_signed_libraries_to_maven_central() {
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow
        .split_once("\n  maven-central:\n")
        .expect("a maven-central job");
    let (job, _) = rest.split_once("\n  java:\n").expect("a next job");
    for expected in [
        "if: startsWith(github.ref, 'refs/tags/v')",
        "needs: [check, java, example]",
        "secrets.CENTRAL_USERNAME",
        "secrets.CENTRAL_PASSWORD",
        "secrets.GPG_PRIVATE_KEY",
        "secrets.GPG_PASSPHRASE",
        "deploy -DskipTests -P central",
        // Downloads are retried and go to the mirror first, as in the other Java jobs.
        "-Daether.transport.http.retryHandler.count=5",
        "-Daether.connector.http.retryHandler.count=5",
        "server-id: central",
        "run: mvn -B -ntp -gs java/ci-settings.xml -f java/pom.xml deploy -DskipTests -P central",
    ] {
        assert!(job.contains(expected), "{expected}");
    }
    // The mirror is passed as global settings only: the user settings that setup-java wrote,
    // with the credentials, are neither overwritten nor replaced.
    for overwrite in [".m2/settings.xml\"", "-s java/", "--settings"] {
        assert!(!job.contains(overwrite), "{overwrite}");
    }
    let pom = read("java/pom.xml");
    for expected in [
        "<developers>",
        "<scm>",
        "<id>central</id>",
        "central-publishing-maven-plugin",
        "maven-gpg-plugin",
        "maven-source-plugin",
        "maven-javadoc-plugin",
    ] {
        assert!(pom.contains(expected), "{expected}");
    }
}

// covers: REQ-164, REQ-150
#[test]
fn the_gradle_plugin_is_published_with_its_marker_and_windows_runs_its_tests() {
    // Both the release zip and Maven Central take every module of the build.
    let modules = read("java/pom.xml");
    for module in [
        "contract-runner",
        "contract-gradle-plugin",
        "contract-gradle-marker",
    ] {
        assert!(modules.contains(&format!("<module>{module}</module>")));
    }
    let marker = read("java/contract-gradle-marker/pom.xml");
    assert!(
        marker
            .contains("<artifactId>name.andrealorenzani.contractbroker.gradle.plugin</artifactId>")
    );
    assert!(marker.contains("<artifactId>contract-gradle-plugin</artifactId>"));
    let applied = read(
        "java/contract-gradle-plugin/src/main/resources/META-INF/gradle-plugins/\
         name.andrealorenzani.contractbroker.properties",
    );
    assert!(applied.contains("ContractBrokerPlugin"));
    let workflow = read(".github/workflows/build.yml");
    assert!(workflow.contains("~/.gradle/wrapper/dists"));
    let (_, job) = workflow
        .split_once("\n  windows-keys:\n")
        .expect("a Windows job");
    assert!(job.contains("runs-on: windows-2025"));
    assert!(job.contains("cargo test --locked --lib -- windows_acl key_check"));
}

// covers: REQ-197, REQ-202
#[test]
fn the_flutter_gradle_plugin_goes_to_maven_central_with_the_other_libraries() {
    // The maven-central job deploys every module of the build.
    let modules = read("java/pom.xml");
    for module in [
        "contract-flutter-gradle-plugin",
        "contract-flutter-gradle-marker",
    ] {
        assert!(modules.contains(&format!("<module>{module}</module>")));
    }
    // Gradle finds a plugin by a group and an artefact named after its id.
    let marker = read("java/contract-flutter-gradle-marker/pom.xml");
    for expected in [
        "<groupId>name.andrealorenzani.contractbroker.flutter</groupId>",
        "<artifactId>name.andrealorenzani.contractbroker.flutter.gradle.plugin</artifactId>",
        "<artifactId>contract-flutter-gradle-plugin</artifactId>",
    ] {
        assert!(marker.contains(expected), "{expected}");
    }
    let applied = read(
        "java/contract-flutter-gradle-plugin/src/main/resources/META-INF/gradle-plugins/\
         name.andrealorenzani.contractbroker.flutter.properties",
    );
    assert!(applied.contains("ContractBrokerFlutterPlugin"));
}

// covers: REQ-202
#[test]
fn only_a_version_tag_publishes_the_dart_packages_to_pub_dev() {
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow
        .split_once("\n  pub-dev:\n")
        .expect("a pub-dev job");
    let (job, _) = rest.split_once("\n  advisories:\n").expect("a next job");
    for expected in [
        "if: startsWith(github.ref, 'refs/tags/v')",
        "needs: [check, dart]",
        // pub.dev trusts the identity of the workflow: no token is stored.
        "id-token: write",
        "working-directory: dart/contract_broker_annotations",
        "working-directory: dart/contract_broker_flutter",
        "dart pub publish --force",
    ] {
        assert!(job.contains(expected), "{expected}");
    }
    assert!(!job.contains("secrets."));
    // No other job publishes: the checks only try it.
    assert_eq!(workflow.matches("dart pub publish").count(), 2);
    assert!(read("scripts/dart-check.sh").contains("dart pub publish --dry-run"));
    for (package, licence) in [
        ("contract_broker_annotations", "BSD 3-Clause License"),
        ("contract_broker_flutter", "GNU GENERAL PUBLIC LICENSE"),
    ] {
        let pubspec = read(&format!("dart/{package}/pubspec.yaml"));
        assert!(pubspec.contains(&format!("name: {package}\n")));
        assert!(pubspec.contains(&format!("\nversion: {}\n", env!("CARGO_PKG_VERSION"))));
        assert!(!pubspec.contains("publish_to: none"), "{package}");
        assert!(read(&format!("dart/{package}/LICENSE")).contains(licence));
    }
}

// covers: REQ-061
#[test]
fn the_example_holds_a_producer_and_a_consumer_by_alias_and_is_built_by_ci() {
    let producer = read("example/producer/src/main/java/example/producer/ProducerApplication.java");
    assert!(producer.contains("@ContractServiceName(\"BookingEngine\")"));
    let consumer = read("example/consumer/src/main/java/example/consumer/ConsumerApplication.java");
    assert!(consumer.contains("@ContractProvider(\"BookingEngine\")"));
    let workflow = read(".github/workflows/build.yml");
    for project in ["producer", "consumer"] {
        let pom = read(&format!("example/{project}/pom.xml"));
        assert!(pom.contains("<artifactId>contract-maven-plugin</artifactId>"));
        let build = format!("mvn -B -ntp -f example/{project}/pom.xml package");
        assert!(workflow.contains(&build), "{build}");
    }
}

// covers: REQ-080, REQ-218
#[test]
fn the_examples_switch_the_plugin_on_in_their_pom_and_can_build_without_a_broker() {
    for example in ["producer", "consumer", "camel-producer", "camel-consumer"] {
        let pom = read(&format!("example/{example}/pom.xml"));
        // The plugin is off by default (REQ-218): each example turns it on in its properties.
        assert!(
            pom.contains("<contractbroker.skip>false</contractbroker.skip>"),
            "{example}"
        );
        assert!(pom.contains("<goal>verify</goal>"), "{example}");
        assert!(pom.contains("<goal>publish</goal>"), "{example}");
    }
    let readme = read("example/README.md");
    assert!(readme.contains("-Dcontractbroker.skip=true"));
}

// covers: REQ-176
#[test]
fn the_examples_reach_the_broker_over_https_at_its_default_address() {
    let address = format!("https://{}", contract_broker::settings::DEFAULT_LISTEN);
    for example in ["producer", "consumer", "camel-producer", "camel-consumer"] {
        let pom = read(&format!("example/{example}/pom.xml"));
        let property = format!("<contractbroker.url>{address}</contractbroker.url>");
        assert!(pom.contains(&property), "{example}");
        assert!(
            pom.contains("<brokerUrl>${contractbroker.url}</brokerUrl>"),
            "{example}"
        );
        assert_eq!(pom.matches("<brokerUrl>").count(), 1, "{example}");
        // The trust comes from the machine, never from a path written in a shared file.
        assert!(!pom.contains("<caCertificate>"), "{example}");
    }
    let readme = read("example/README.md");
    for step in [
        address.as_str(),
        "contract_broker certificate",
        "contract_broker serve --tls-cert",
        "export CONTRACTBROKER_CA_CERTIFICATE=\"$PWD/local-tls/ca.crt\"",
    ] {
        assert!(readme.contains(step), "{step}");
    }
    assert!(!readme.contains("http://127.0.0.1:8080"));
}

// covers: REQ-041, REQ-043, REQ-145, REQ-147
#[test]
fn empty_certificate_variables_leave_the_container_without_a_pair_and_it_stops() {
    use contract_broker::settings::{Context, Settings, resolve};
    let env = [
        ("CONTRACTBROKER_LISTEN", "0.0.0.0:8443"),
        ("CONTRACTBROKER_TLS_CERT", ""),
        ("CONTRACTBROKER_TLS_KEY", ""),
    ];
    let context = Context {
        env: env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        ..Context::default()
    };
    let effective = resolve(&context, &Settings::default()).unwrap();
    assert!(effective.tls_cert.is_none());
    assert!(effective.tls_key.is_none());
    // Without mounted files the start stops: there is no plain fallback.
    let error =
        contract_broker::transport::prepare(effective.certificate(), effective.key()).unwrap_err();
    assert!(
        error.to_string().contains("contract_broker certificate"),
        "{error}"
    );
}

// covers: REQ-088
#[test]
fn the_build_fails_on_known_advisories_and_unaccepted_licences() {
    let workflow = read(".github/workflows/build.yml");
    for step in [
        "cargo deny --locked check advisories licenses",
        "aggregate-add-third-party",
        "scripts/licence-check.sh",
        "scan source -L java/target/bom.json",
        "sha256sum --check",
    ] {
        assert!(workflow.contains(step), "{step}");
    }
    let deny = read("deny.toml");
    assert!(deny.contains("[advisories]") && deny.contains("allow = ["));
    assert!(read("java/licence-allowed.txt").contains("Apache-2.0"));
    // The script refuses a licence that is not in the list.
    #[cfg(unix)]
    {
        let folder = crate::support::TempDir::new("licences");
        let report = folder.path().join("THIRD-PARTY.txt");
        let check = |text: &str| {
            std::fs::write(&report, text).unwrap();
            std::process::Command::new("bash")
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/licence-check.sh"))
                .arg(&report)
                .output()
                .unwrap()
                .status
                .success()
        };
        assert!(check(
            "     (Apache-2.0) a (g:a:1)\n     (SSPL) (MIT) b (g:b:1)\n"
        ));
        assert!(!check(
            "     (Apache-2.0) a (g:a:1)\n     (SSPL) b (g:b:1)\n"
        ));
        assert!(!check("nothing\n"));
    }
}

// covers: REQ-173
#[test]
fn a_yanked_version_fails_the_dependency_check() {
    let deny = read("deny.toml");
    assert!(
        instructions(&deny)
            .iter()
            .any(|l| l == r#"yanked = "deny""#)
    );
    // The proof on a locked yanked version needs cargo-deny and the registry: it runs in CI,
    // on this fixture.
    let lock = read("tests/fixtures/yanked/Cargo.lock");
    assert!(lock.contains("name = \"pin-project-lite\"\nversion = \"0.2.18\""));
    let workflow = read(".github/workflows/build.yml");
    for step in [
        "--manifest-path tests/fixtures/yanked/Cargo.toml",
        "grep -F 'error[yanked]'",
    ] {
        assert!(workflow.contains(step), "{step}");
    }
}

// covers: REQ-088, REQ-108
#[test]
fn whatever_publishes_waits_for_the_workflow_lint_and_the_dependency_check() {
    let workflow = read(".github/workflows/build.yml");
    let needs = |job: &str| {
        let from = workflow
            .find(&format!("\n  {job}:\n"))
            .unwrap_or_else(|| panic!("job {job}"));
        workflow[from..]
            .lines()
            .skip(2)
            // Up to the next job.
            .take_while(|line| line.starts_with("    ") || line.is_empty())
            .find_map(|line| line.strip_prefix("    needs: ["))
            .unwrap_or_else(|| panic!("{job} needs nothing"))
            .trim_end_matches(']')
            .split(", ")
            .collect::<Vec<_>>()
    };
    for job in ["build", "java"] {
        for gate in ["workflow-lint", "advisories"] {
            assert!(needs(job).contains(&gate), "{job} needs {gate}");
        }
    }
    // Through the java job.
    for job in ["container", "maven-central"] {
        assert!(needs(job).contains(&"java"), "{job}");
    }
}

// covers: REQ-107, REQ-108, REQ-109, REQ-110
#[test]
fn the_workflow_pulls_lints_caches_and_runs_the_pages() {
    let workflow = read(".github/workflows/build.yml");
    let pull = workflow.find("scripts/pull-images.sh").expect("the pull");
    let tests = workflow.find("cargo llvm-cov").expect("the tests");
    assert!(pull < tests, "images are pulled before the tests");
    for expected in [
        "uses: raven-actions/actionlint@b2c081142d48083ced1b35912160cab58b91b816",
        r#"echo "value=$(date +%Y-%m)" >> "$GITHUB_OUTPUT""#,
        "key: maven-${{ runner.os }}-${{ steps.month.outputs.value }}-${{ hashFiles",
        "npx playwright install --with-deps firefox",
        "npx playwright test --project=firefox",
    ] {
        assert!(workflow.contains(expected), "{expected}");
    }
    // Every image that the tests start is pulled.
    let script = read("scripts/pull-images.sh");
    for image in [
        "postgres:17-alpine",
        "mysql:9.7",
        "redis:8-alpine",
        "amazon/dynamodb-local:latest",
        "cassandra:5.0",
    ] {
        assert!(script.contains(image), "{image}");
    }
}

// covers: REQ-107
#[cfg(unix)]
#[test]
fn a_pull_is_tried_three_times() {
    use std::os::unix::fs::PermissionsExt;
    let folder = crate::support::TempDir::new("pulls");
    let calls = folder.path().join("calls");
    let docker = folder.path().join("docker");
    // A stand-in for docker that fails as often as asked.
    let run = |failures: u32| {
        std::fs::write(&calls, "").unwrap();
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{0}'\n[ \"$(wc -l < '{0}')\" -gt {failures} ]\n",
            calls.display()
        );
        std::fs::write(&docker, script).unwrap();
        std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!(
            "{}:{}",
            folder.path().display(),
            std::env::var("PATH").unwrap()
        );
        let ok = std::process::Command::new("bash")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/pull-images.sh"))
            .env("PATH", path)
            .env("PULL_PAUSE_SECONDS", "0")
            .output()
            .unwrap()
            .status
            .success();
        (ok, std::fs::read_to_string(&calls).unwrap().lines().count())
    };
    assert_eq!(run(2), (true, 7));
    assert_eq!(run(100), (false, 3));
}

// covers: REQ-113
#[test]
fn the_example_run_builds_the_plugin_and_checks_what_the_consumer_saw() {
    let script = read("scripts/example-run.sh");
    for expected in [
        "-f java/pom.xml install -DskipTests",
        "for project in producer consumer; do",
        "services/example-producer/consumers?environment=test",
        "Contract verification: [1-9][0-9]* passed, 0 warning",
        "checked consumer",
        // covers: REQ-176
        "for project in camel-producer camel-consumer; do",
        "checked camel-consumer",
        r#"url="https://127.0.0.1:$port""#,
        r#"export CONTRACTBROKER_CA_CERTIFICATE="$work/tls/ca.crt""#,
    ] {
        assert!(script.contains(expected), "{expected}");
    }
}

/// Whether the rules of the Docker ignore file leave this path in the build context: the last
/// rule that matches decides, and a rule on a folder decides for what is in it.
fn sent_to_the_image_build(rules: &[String], path: &str) -> bool {
    fn matches(pattern: &[&str], path: &[&str]) -> bool {
        match pattern.split_first() {
            None => true,
            Some((&"**", rest)) => (0..=path.len()).any(|skip| matches(rest, &path[skip..])),
            Some((first, rest)) => path.split_first().is_some_and(|(name, below)| {
                let same = match first.split_once('*') {
                    Some((start, end)) => name.starts_with(start) && name.ends_with(end),
                    None => first == name,
                };
                same && matches(rest, below)
            }),
        }
    }
    let path: Vec<&str> = path.split('/').collect();
    rules.iter().fold(true, |sent, rule| {
        let (keeps, pattern) = match rule.strip_prefix('!') {
            Some(pattern) => (true, pattern),
            None => (false, rule.as_str()),
        };
        let pattern: Vec<&str> = pattern.split('/').collect();
        if matches(&pattern, &path) {
            keeps
        } else {
            sent
        }
    })
}

// covers: REQ-177
#[test]
fn the_image_build_receives_the_splash_picture_the_changelog_and_the_release_notes() {
    let rules = instructions(&read(".dockerignore"));
    let copies: Vec<String> = instructions(&read("Dockerfile"))
        .into_iter()
        .filter_map(|line| line.strip_prefix("COPY ").map(str::to_owned))
        .collect();
    let mut needed = vec![
        "assets/images/splash_screen.png".to_owned(),
        "docs/changelog.md".to_owned(),
    ];
    let releases = Path::new(env!("CARGO_MANIFEST_DIR")).join("releases");
    for release in std::fs::read_dir(releases).unwrap().map(Result::unwrap) {
        if release.path().is_dir() {
            let name = release.file_name().into_string().unwrap();
            needed.push(format!("releases/{name}/RELEASE_NOTES.md"));
        }
    }
    assert!(needed.len() > 2, "a release exists");
    for path in &needed {
        assert!(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(path).is_file(),
            "{path}"
        );
        assert!(sent_to_the_image_build(&rules, path), "ignored: {path}");
        let copied = copies.iter().any(|copy| {
            let source = copy.split(' ').next().unwrap_or_default();
            path == source || path.starts_with(&format!("{source}/"))
        });
        assert!(copied, "not copied: {path}");
    }
    // The rules are read as Docker reads them: the rest of a release stays out.
    for left_out in ["releases/1.0.0 - a/sources.zip", "docs/code.md", "a/b.key"] {
        assert!(!sent_to_the_image_build(&rules, left_out), "{left_out}");
    }
}

// covers: REQ-178
#[test]
fn the_workflow_compiles_each_engine_alone_before_anything_is_published() {
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow
        .split_once("\n  engines:\n")
        .expect("an engines job");
    let (job, _) = rest.split_once("\n  workflow-lint:\n").expect("a next job");
    let manifest = read("Cargo.toml");
    let features = manifest
        .lines()
        .find_map(|line| line.strip_prefix("default = ["))
        .expect("default features")
        .trim_end_matches(']');
    let each = job
        .lines()
        .find_map(|line| line.trim().strip_prefix("for engine in "))
        .expect("a loop over the engines");
    for feature in features.split(", ") {
        let name = feature.trim_matches('"');
        assert!(
            each.split([' ', ';']).any(|word| word == name),
            "{name}: {each}"
        );
    }
    for expected in [
        "cargo check --locked --no-default-features --features \"$engine\"",
        "cargo build --locked --no-default-features --features sqlite",
    ] {
        assert!(job.contains(expected), "{expected}");
    }
    assert!(workflow.contains("needs: [check, engines, workflow-lint, advisories]"));
}

// covers: REQ-194
#[test]
fn only_a_default_jdk_too_new_for_the_oldest_gradle_takes_a_jdk_21() {
    use std::os::unix::fs::PermissionsExt;
    let home = crate::support::TempDir::new("jdk21");
    // Stand-ins for installed JDKs: their java only tells its version.
    let jdk = |folder: &str, feature: u32| {
        let jdk = home.path().join(folder);
        std::fs::create_dir_all(jdk.join("bin")).unwrap();
        let script = format!("#!/bin/sh\necho '    java.specification.version = {feature}' >&2\n");
        for tool in ["java", "javac"] {
            let file = jdk.join("bin").join(tool);
            std::fs::write(&file, &script).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let release = format!("JAVA_VERSION=\"{feature}.0.1\"\n");
        std::fs::write(jdk.join("release"), release).unwrap();
        jdk
    };
    let installed = jdk(".sdkman/candidates/java/21-test", 21);
    // Only prints the choice: neither Maven nor a JDK runs.
    let choose = |default: &Path, variable: Option<&Path>| {
        let mut command = std::process::Command::new("bash");
        command
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/java-coverage.sh"))
            .arg("--jdk21")
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap())
            .env("HOME", home.path())
            .env("JAVA_HOME", default);
        if let Some(variable) = variable {
            command.env("CONTRACTBROKER_TEST_JDK21_HOME", variable);
        }
        let output = command.output().unwrap();
        (
            output.status.success(),
            String::from_utf8(output.stdout).unwrap().trim().to_owned(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    // Up to 23 the default JDK serves, and the variable is not even looked at.
    for feature in [17, 21, 23] {
        let default = jdk(&format!("default-{feature}"), feature);
        for variable in [None, Some(home.path())] {
            assert_eq!(
                choose(&default, variable),
                (true, String::new(), String::new())
            );
        }
    }
    let found = installed.display().to_string();
    for feature in [24, 26] {
        let default = jdk(&format!("default-{feature}"), feature);
        for variable in [None, Some(installed.as_path())] {
            assert_eq!(
                choose(&default, variable),
                (true, found.clone(), String::new())
            );
        }
        // A variable that names something else is refused, not replaced by what is installed.
        let (ok, _, error) = choose(&default, Some(home.path()));
        assert!(
            !ok && error.contains("CONTRACTBROKER_TEST_JDK21_HOME"),
            "{error}"
        );
    }

    assert!(read("java/pom.xml").contains("<maven.compiler.release>17</maven.compiler.release>"));
    // Maven applies the same limit, and CI runs every Gradle test on Java 17.
    let gradle = read("java/contract-gradle-plugin/pom.xml");
    assert_eq!(gradle.matches("<jdk>[24,)</jdk>").count(), 2);
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow.split_once("\n  java:\n").expect("a java job");
    let (job, _) = rest.split_once("\n  container:\n").expect("a next job");
    assert!(job.contains("java-version: \"17\""));
    assert!(!job.contains("CONTRACTBROKER_TEST_JDK21_HOME"));
}

// covers: REQ-195
#[test]
fn the_gate_runs_each_suite_once_without_leaving_a_test_or_lowering_a_threshold() {
    let workflow = read(".github/workflows/build.yml");
    let (_, rest) = workflow.split_once("\n  check:\n").expect("a check job");
    let (job, _) = rest.split_once("\n  windows-keys:\n").expect("a next job");
    // The instrumented run is the only run of the Rust tests.
    assert_eq!(
        job.matches("cargo llvm-cov --locked --workspace").count(),
        1
    );
    assert!(!job.contains("run: cargo test"));
    assert!(job.contains("--fail-under-lines 85"));
    let rust = instructions(&read("scripts/coverage.sh")).join("\n");
    let java = instructions(&read("scripts/java-coverage.sh")).join("\n");
    assert!(rust.contains("cargo llvm-cov --quiet --workspace"));
    assert!(java.contains("mvn -B -ntp -T 1C -f java/pom.xml clean verify"));
    // Nothing leaves a test out of either run.
    for left_out in [
        "--skip",
        "--exclude",
        "-Dtest=",
        "skipTests",
        "--lib",
        "--test ",
    ] {
        assert!(!rust.contains(left_out), "coverage.sh: {left_out}");
        assert!(!java.contains(left_out), "java-coverage.sh: {left_out}");
    }
    assert!(!read("Cargo.toml").contains("test = false"));
    // The two executions of the Gradle tests share them out: what one excludes the other runs.
    let gradle = read("java/contract-gradle-plugin/pom.xml");
    assert!(gradle.contains("<excludedGroups>gradle-next</excludedGroups>"));
    assert!(gradle.contains("<groups>gradle-next</groups>"));
}

/// Every text file of the repository that a developer commits, without the build output.
fn repository_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if [".git", "target", "node_modules", "local-tls", "releases"].contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            repository_files(&path, found);
        } else {
            found.push(path);
        }
    }
}

// covers: REQ-220
#[test]
fn the_local_stack_runs_the_broker_with_mysql_and_makes_its_certificate_at_start() {
    let compose: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&read("deploy/local-stack/compose.yaml")).unwrap();
    let services = &compose["services"];
    // MySQL with the tag written in the file, a health check, and a volume.
    assert_eq!(services["mysql"]["image"], "mysql:latest");
    // The database presents a certificate of the same authority, for the name the broker checks,
    // and the broker trusts that authority through the URL (the identity check stays on).
    let mysql_command: Vec<&str> = services["mysql"]["command"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    for flag in [
        "--ssl-ca=/etc/mysql-tls/ca.crt",
        "--ssl-cert=/etc/mysql-tls/mysql.crt",
        "--ssl-key=/etc/mysql-tls/mysql.key",
    ] {
        assert!(mysql_command.contains(&flag), "{flag}");
    }
    let second: Vec<&str> = services["certificate-mysql"]["command"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    for flag in [
        "--ca=/tls/ca.crt",
        "--name=mysql",
        "--certificate=/tls/mysql.crt",
    ] {
        assert!(second.contains(&flag), "{flag}");
    }
    for service in ["mysql", "certificate-mysql", "mysql-tls"] {
        assert!(services[service].is_mapping(), "{service}");
    }
    assert!(services["mysql"]["healthcheck"]["test"].is_sequence());
    assert!(
        compose["volumes"]
            .as_mapping()
            .unwrap()
            .contains_key("mysql-data")
    );
    // The certificate is made by the broker image into a named volume, as the service's account.
    let image = |name: &str| services[name]["image"].as_str().unwrap().to_owned();
    assert!(image("broker").contains("contract_broker"));
    assert_eq!(image("broker"), image("certificate"));
    let command: Vec<&str> = services["certificate"]["command"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    assert_eq!(command[0], "certificate");
    for flag in [
        "--ca=/tls/ca.crt",
        "--certificate=/tls/tls.crt",
        "--key=/tls/tls.key",
        "--name=broker",
    ] {
        assert!(command.contains(&flag), "{flag}");
    }
    assert_eq!(services["certificate"]["user"], "65532:65532");
    // The broker starts after both, reads the pair read-only, and has no secret written in it.
    let depends = &services["broker"]["depends_on"];
    assert_eq!(depends["mysql"]["condition"], "service_healthy");
    assert_eq!(
        depends["certificate"]["condition"],
        "service_completed_successfully"
    );
    let url = services["broker"]["environment"]["CONTRACTBROKER_DATABASE_URL"]
        .as_str()
        .unwrap();
    assert!(
        url.starts_with("mysql://")
            && url.contains("${MYSQL_PASSWORD}")
            && url.contains("@mysql:3306/")
            && url.contains("ssl-ca=/run/contract-broker/tls/ca.crt")
            && !url.to_lowercase().contains("ssl-mode"),
        "{url}"
    );
    assert_eq!(
        services["broker"]["volumes"][0],
        "tls:/run/contract-broker/tls:ro"
    );
    // The passwords come from `.env`, which is not in the repository; its example holds no real one.
    assert!(
        read(".gitignore")
            .lines()
            .any(|line| line == "deploy/local-stack/.env")
    );
    let example = read("deploy/local-stack/.env.example");
    assert!(
        example.contains("MYSQL_ROOT_PASSWORD=change-me"),
        "{example}"
    );
    // No private key file is committed anywhere.
    let mut files = Vec::new();
    repository_files(Path::new(env!("CARGO_MANIFEST_DIR")), &mut files);
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        assert!(
            !text
                .lines()
                .any(|line| line.starts_with("-----BEGIN") && line.contains("PRIVATE KEY")),
            "a private key is in {}",
            file.display()
        );
    }
}
