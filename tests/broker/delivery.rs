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
    ] {
        assert!(job.contains(expected), "{expected}");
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

// covers: REQ-080
#[test]
fn the_examples_run_their_checks_without_any_setting_to_switch_them_on() {
    for example in ["producer", "consumer"] {
        let pom = read(&format!("example/{example}/pom.xml"));
        assert!(!pom.contains("contractbroker.skip"), "{example}");
        assert!(pom.contains("<goal>verify</goal>"), "{example}");
        assert!(pom.contains("<goal>publish</goal>"), "{example}");
    }
    let readme = read("example/README.md");
    assert!(!readme.contains("contractbroker.skip=false"));
    assert!(readme.contains("-Dcontractbroker.skip=true"));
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
    ] {
        assert!(script.contains(expected), "{expected}");
    }
}
