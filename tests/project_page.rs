// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The project page in `github_page/`: static HTML, checked against the repository's own files.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const REPOSITORY: &str = "https://github.com/andrealorenzani/contract_broker";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn page() -> String {
    read("github_page/index.html")
}

/// The text between `<tag ...>` and `</tag>` of the first element with that id.
fn section(html: &str, id: &str) -> String {
    let start = html
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("no element with id {id}"));
    let begin = html[..start].rfind("<section").expect("a section");
    let end = html[begin..].find("</section>").expect("a closed section");
    html[begin..begin + end].to_string()
}

fn paragraphs(html: &str) -> Vec<String> {
    html.split("<p>")
        .skip(1)
        .filter_map(|rest| rest.split("</p>").next())
        .map(str::to_string)
        .collect()
}

/// The text of a fragment without its tags.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

// covers: REQ-134
#[test]
fn the_title_comes_first_and_the_download_link_just_after_it() {
    let html = page();
    let title = html.find("<h1>contract_broker</h1>").expect("the title");
    let after = &html[title + "<h1>contract_broker</h1>".len()..];
    let link = after.trim_start();
    assert!(
        link.starts_with("<a class=\"download\" href=\"#downloads\">Download</a>"),
        "{}",
        &link[..80.min(link.len())]
    );
    assert!(
        html[..title].find("<h2").is_none(),
        "nothing precedes the title"
    );
    assert!(html.contains("id=\"downloads\""));
    for link in [
        "https://andrealorenzani.github.io/contract_broker/",
        "/actions/workflows/build.yml?query=branch%3Amain",
    ] {
        assert!(html.contains(link), "{link}");
    }
    check_header(&html, &Releases::of_repository());
}

/// The header names the release of the page, or says that there is none.
fn check_header(html: &str, releases: &Releases) {
    if let Some(version) = releases.expected_by(html) {
        let header = html
            .split("class=\"links\"")
            .nth(1)
            .and_then(|r| r.split("</ul>").next())
            .unwrap();
        assert!(header.contains(&format!(
            "Latest release: <a href=\"{REPOSITORY}/releases/tag/v{version}\">{version}"
        )));
    } else {
        // No release: nothing points to a file that does not exist.
        assert!(html.contains("Latest release: none yet"));
        assert!(!html.contains("/releases/download/"));
        assert!(!html.contains("/releases/tag/"));
        assert!(!html.contains("/releases/latest"));
    }
}

// covers: REQ-135
#[test]
fn the_introduction_has_the_contract_testing_picture_and_the_aims() {
    let html = page();
    let intro = section(&html, "introduction");
    assert!(intro.contains("images/contract_testing.png"));
    let words = text(&intro).to_lowercase();
    for aim in [
        "tools that write code for people",
        "one place",
        "fails the build",
        "who depends on whom",
    ] {
        assert!(words.contains(aim), "{aim}");
    }
    assert!(
        root()
            .join("github_page/images/contract_testing.png")
            .is_file()
    );
}

// covers: REQ-136
#[test]
fn the_maven_and_spring_section_lists_what_was_added() {
    let html = page();
    let part = section(&html, "maven-and-spring");
    assert!(part.contains("<h2>Thought for Maven and Spring</h2>"));
    assert!(part.contains("images/maven_to_spring.png"));
    for word in [
        "Maven plugin",
        "@ContractProvider",
        "database engines",
        "outages",
        "teams",
        "Apache Camel",
        "configuration page",
    ] {
        assert!(part.contains(word), "{word}");
    }
}

// covers: REQ-137
#[test]
fn the_incident_tracking_section_explains_the_impact() {
    let html = page();
    let part = section(&html, "incident-tracking");
    assert!(part.contains("<h2>Incident tracking</h2>"));
    assert!(part.contains("images/incident_impact.png"));
    for word in [
        "map of the services",
        "faulty",
        "severity",
        "affected endpoints",
        "REST API and MCP",
    ] {
        assert!(part.contains(word), "{word}");
    }
}

// covers: REQ-138
#[test]
fn the_security_section_states_the_measures_and_links_the_remaining_limits() {
    let html = page();
    let part = section(&html, "security");
    assert!(part.contains("<h2>Security</h2>"));
    assert!(part.contains("images/security.png"));
    for word in [
        "every connection that leaves the machine is encrypted with HTTPS",
        "TLS 1.3",
        "<code>127.0.0.1</code>",
        "plain HTTP is off by default and switched on by the operator",
        "a token per team for writes",
        "reads are open without a token",
        "passwords, session cookies and tokens are sent over HTTPS",
        "over plain HTTP only on the same machine",
        "Argon2id",
        "initial administrator must change its password",
        "HTTPS with your own certificate",
        "certificate authority (CA) certificate",
        "server certificate signed by it",
        "contract_broker certificate",
        "double-click start",
    ] {
        assert!(part.contains(word), "{word}");
    }
    // The accepted risks are stated in the documentation, which the section links, not here.
    let words = text(&part).to_lowercase();
    for risk in [
        "accepted risk",
        "leaked",
        "whoever reaches the broker",
        "other programs of that machine",
    ] {
        assert!(!words.contains(risk), "{risk}");
    }
    for doc in ["docs/usage-limitations.md", "docs/architecture-security.md"] {
        assert!(
            part.contains(&format!("href=\"{REPOSITORY}/blob/main/{doc}\"")),
            "{doc}"
        );
        assert!(root().join(doc).is_file(), "{doc}");
    }
}

/// The `## <version>` headers of a changelog or of release notes.
fn versions_in(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines().filter_map(|line| {
        let version = line.strip_prefix("## ")?.split_whitespace().next()?;
        version
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
            .then(|| version.to_string())
    })
}

/// What the repository says about its releases.
///
/// `/release` writes the snapshot of version V first, commits and tags it while `Cargo.toml` still
/// says V, then moves to the next major version and only then regenerates the page. So while the
/// project version is the newest snapshot, the page may still name the release before it; once the
/// version has moved on, it must name the newest one.
#[derive(Clone)]
struct Releases {
    /// The project version.
    version: String,
    /// The version and the release notes of every snapshot in `releases/`, oldest first.
    snapshots: Vec<(String, String)>,
}

impl Releases {
    fn new(version: &str, mut snapshots: Vec<(String, String)>) -> Self {
        snapshots.sort_by_key(|(version, _)| key(version));
        Self {
            version: version.to_string(),
            snapshots,
        }
    }

    fn of_repository() -> Self {
        let mut found = Vec::new();
        if let Ok(entries) = std::fs::read_dir(root().join("releases")) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some((version, _)) = name.split_once(" - ") {
                    let notes = std::fs::read_to_string(entry.path().join("RELEASE_NOTES.md"))
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    found.push((version.to_string(), notes));
                }
            }
        }
        Self::new(env!("CARGO_PKG_VERSION"), found)
    }

    /// The release the page is for (`None`: it says that there is none), when it may name it now.
    fn page_release(&self, html: &str) -> Result<Option<String>, String> {
        let named = if html.contains("No release exists yet") {
            None
        } else {
            let tag = format!("{REPOSITORY}/releases/tag/v");
            let rest = html.split(&tag).nth(1).ok_or("the page names no release")?;
            rest.split('"').next().map(str::to_string)
        };
        let mut newest_first = self.snapshots.iter().rev().map(|(v, _)| v.clone());
        let newest = newest_first.next();
        let mut allowed = vec![newest.clone()];
        if newest.as_deref() == Some(self.version.as_str()) {
            // The release is in progress: the page is regenerated after the version moves.
            allowed.push(newest_first.next());
        }
        if allowed.contains(&named) {
            Ok(named)
        } else {
            Err(format!(
                "the page is for {named:?}, version {} wants one of {allowed:?}",
                self.version
            ))
        }
    }

    fn expected_by(&self, html: &str) -> Option<String> {
        self.page_release(html).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The versions the timeline shows: those in the release notes up to the release of the page
    /// (the version in development is not on the page until it is released); before the first
    /// release, the versions of the changelog.
    fn documented(&self, release: Option<&str>) -> BTreeSet<String> {
        match release {
            None => versions_in(&read("docs/changelog.md")).collect(),
            Some(release) => self
                .snapshots
                .iter()
                .flat_map(|(_, notes)| versions_in(notes))
                .filter(|version| key(version) <= key(release))
                .collect(),
        }
    }
}

fn key(version: &str) -> Vec<u32> {
    version.split('.').filter_map(|n| n.parse().ok()).collect()
}

// covers: REQ-139
#[test]
fn the_timeline_lists_every_documented_version_newest_first() {
    check_timeline(&page(), &Releases::of_repository());
    let css = read("github_page/style.css");
    assert!(css.contains("overflow-x: auto"), "the timeline scrolls");
    assert!(css.contains("flex-direction: row"));
}

fn check_timeline(html: &str, releases: &Releases) {
    let part = section(html, "timeline");
    let shown: Vec<String> = part
        .split("<h3>")
        .skip(1)
        .filter_map(|rest| rest.split("</h3>").next())
        .map(str::to_string)
        .collect();
    assert_eq!(shown.last().map(String::as_str), Some("0.0.1"));
    let mut sorted = shown.clone();
    sorted.sort_by_key(|v| std::cmp::Reverse(key(v)));
    assert_eq!(shown, sorted, "newest first");
    let documented = releases.documented(releases.expected_by(html).as_deref());
    for version in &shown {
        assert!(documented.contains(version), "{version} is not documented");
    }
    // The newest version of the documents is the one on the left.
    let newest = documented.iter().max_by_key(|v| key(v)).unwrap();
    assert_eq!(&shown[0], newest);
    // One entry per version, none lost: every version of the documents is shown.
    for version in &documented {
        assert!(shown.contains(version), "{version} is missing");
    }
}

// covers: REQ-140
#[test]
fn the_downloads_section_lists_the_release_or_says_there_is_none() {
    check_downloads(&page(), &Releases::of_repository());
}

fn check_downloads(html: &str, releases: &Releases) {
    let part = section(html, "downloads");
    if let Some(version) = releases.expected_by(html) {
        let base = format!("{REPOSITORY}/releases/download/v{version}/contract_broker-{version}-");
        // Executables for three systems and the Java artefacts, the names the build gives them.
        for file in [
            "x86_64-unknown-linux-gnu",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc.exe",
            "maven-repository.zip",
        ] {
            assert!(part.contains(&format!("href=\"{base}{file}\"")), "{file}");
        }
        // Every download link points to the last release only.
        let links = part.matches("/releases/download/").count();
        assert_eq!(links, part.matches(&base).count());
        assert!(part.contains(&format!(
            "ghcr.io/andrealorenzani/contract_broker:{version}"
        )));
    } else {
        assert!(part.contains("No release exists yet"));
        assert!(
            !part.contains("href=\"https://github.com/andrealorenzani/contract_broker/releases")
        );
        assert!(!part.contains("/releases/download/"));
    }
}

/// The names of the direct dependencies of the broker, from `Cargo.toml`.
fn direct_dependencies() -> Vec<String> {
    let manifest = read("Cargo.toml");
    let section = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("a dependencies table");
    section
        .lines()
        .filter_map(|line| {
            line.split_once(" = ")
                .map(|(name, _)| name.trim().to_string())
        })
        .collect()
}

/// The versions of a package in `Cargo.lock`.
fn locked(name: &str) -> Vec<String> {
    let lock = read("Cargo.lock");
    lock.split("[[package]]")
        .filter(|block| block.contains(&format!("name = \"{name}\"\n")))
        .filter_map(|block| {
            block
                .lines()
                .find_map(|line| line.strip_prefix("version = \""))
                .map(|v| v.trim_end_matches('"').to_string())
        })
        .collect()
}

/// The cells of every table row of a fragment.
fn rows(html: &str) -> Vec<Vec<String>> {
    html.split("<tr>")
        .skip(1)
        .map(|row| {
            row.split("<td>")
                .skip(1)
                .map(|cell| text(cell.split("</td>").next().unwrap()))
                .collect::<Vec<_>>()
        })
        .filter(|cells| !cells.is_empty())
        .collect()
}

/// The libraries that define what the broker does: web server, TLS and certificates, database
/// drivers, password hashing, MCP, pages, command line and JSON.
const BROKER_LIBRARIES: [&str; 15] = [
    "axum",
    "tokio",
    "rustls",
    "rcgen",
    "x509-parser",
    "sqlx",
    "scylla",
    "redis",
    "aws-sdk-dynamodb",
    "argon2",
    "rmcp",
    "askama",
    "clap",
    "serde",
    "serde_json",
];

// covers: REQ-141
#[test]
fn the_libraries_section_lists_the_main_libraries_with_holder_and_licence() {
    let html = page();
    let part = section(&html, "libraries");
    let (broker, plugin) = part
        .split_once("<h3>Maven plugin (Java)</h3>")
        .expect("a broker and a plugin table");
    let (broker, plugin) = (rows(broker), rows(plugin));
    for cells in broker.iter().chain(&plugin) {
        assert_eq!(cells.len(), 4, "{cells:?}");
        assert!(cells.iter().all(|c| !c.trim().is_empty()), "{cells:?}");
        assert!(!cells[3].contains("TODO"), "{cells:?}");
    }
    // The most important libraries only, each a direct dependency at its locked version.
    assert_eq!(broker.len(), BROKER_LIBRARIES.len(), "{broker:?}");
    let direct = direct_dependencies();
    for name in BROKER_LIBRARIES {
        assert!(
            direct.iter().any(|d| d == name),
            "{name} is not a direct dependency"
        );
        let versions = locked(name);
        let listed = broker.iter().any(|cells| {
            versions
                .iter()
                .any(|v| cells[0] == format!("{name} {}", v.split('+').next().unwrap()))
        });
        assert!(listed, "{name} {versions:?} is not listed");
    }
    // The Java libraries the plugin ships, with the versions of the Maven build.
    let pom = read("java/pom.xml");
    for (name, property) in [
        ("jackson-databind", "jackson.version"),
        ("jackson-dataformat-yaml", "jackson.version"),
        ("swagger-parser-v3", "swagger-parser.version"),
        ("swagger-parser-v2-converter", "swagger-parser.version"),
        ("asm", "asm.version"),
        ("asm-tree", "asm.version"),
    ] {
        let tag = format!("<{property}>");
        let version = pom
            .split(&tag)
            .nth(1)
            .and_then(|r| r.split('<').next())
            .unwrap();
        assert!(
            plugin.iter().any(|c| c[0] == format!("{name} {version}")),
            "{name} {version}"
        );
    }
    assert_eq!(plugin.len(), 6, "{plugin:?}");
    // A holder that a package does not state is said so, never guessed.
    assert!(
        broker
            .iter()
            .any(|c| c[2].contains("not stated by the package"))
    );
}

// covers: REQ-142
#[test]
fn the_footer_has_the_three_lines() {
    check_footer(&page(), &Releases::of_repository());
}

fn check_footer(html: &str, releases: &Releases) {
    let footer = html
        .split("<footer>")
        .nth(1)
        .and_then(|f| f.split("</footer>").next())
        .unwrap();
    let lines = paragraphs(footer);
    assert_eq!(lines.len(), 3, "{lines:?}");
    let first = text(&lines[0]);
    let (date, rest) = first
        .strip_prefix("Page updated on ")
        .and_then(|r| r.split_once(' '))
        .and_then(|(day, r)| {
            let mut words = r.splitn(3, ' ');
            let month = words.next()?;
            let year = words.next()?;
            let rest = words.next()?;
            Some((format!("{day} {month} {year}"), rest.to_string()))
        })
        .expect("the date");
    assert!(
        date.split(' ').next().unwrap().parse::<u32>().is_ok(),
        "{date}"
    );
    if let Some(version) = releases.expected_by(html) {
        assert_eq!(rest, format!("for release {version}."));
    } else {
        assert_eq!(rest, "before the first release.");
    }
    assert_eq!(
        text(&lines[1]),
        format!(
            "Copyright (C) {} Andrea Lorenzani.",
            &date[date.len() - 4..]
        )
    );
    assert!(
        lines[1].contains("<a href=\"https://andrealorenzani.github.io\">Andrea Lorenzani</a>")
    );
    assert_eq!(
        text(&lines[2]),
        "Released under the GNU General Public License v3.0. See LICENSE, and the source code on GitHub."
    );
    assert!(lines[2].contains(&format!(
        "<a href=\"{REPOSITORY}/blob/main/LICENSE\">LICENSE</a>"
    )));
    assert!(lines[2].contains(&format!("<a href=\"{REPOSITORY}\">source code</a>")));
}

/// Words that never appear on the page: the internal way of working is not a page subject.
fn forbidden(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    for term in [
        "agent",
        "claude",
        "ai-docs",
        ".claude",
        "workflow",
        "agents.md",
        "llm",
        "chatbot",
    ] {
        if lower.contains(term) {
            return Some(term);
        }
    }
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| word == "AI")
        .then_some("AI")
}

// covers: REQ-143
#[test]
fn the_page_is_short_static_and_says_nothing_about_how_it_was_made() {
    let html = page();
    // The words a visitor reads; the address of the build page is not one of them.
    assert_eq!(forbidden(&text(&html)), None);
    assert!(!html.contains("<script"));
    assert!(!html.contains("javascript:"));
    assert!(html.contains("Content-Security-Policy"));
    // The outline: introduction, three themes, timeline, downloads, libraries, footer.
    let ids: Vec<&str> = html
        .split("<section id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(
        ids,
        [
            "introduction",
            "maven-and-spring",
            "incident-tracking",
            "security",
            "timeline",
            "downloads",
            "libraries"
        ]
    );
    for id in &ids {
        let part = section(&html, id);
        assert!(part.matches("<img").count() <= 1, "{id}");
        for paragraph in paragraphs(&part) {
            let words = text(&paragraph).split_whitespace().count();
            assert!(words <= 80, "{id}: {words} words");
        }
    }
    // The first screen: the title, the links and the introduction come before everything else.
    let first = html.find("id=\"introduction\"").unwrap();
    assert!(html.find("<h1>").unwrap() < first);
    assert!(html.find("class=\"links\"").unwrap() < first);
    assert!(first < html.find("id=\"maven-and-spring\"").unwrap());
    // Every external link goes to the project or to its author's page; the rest is local.
    for href in html
        .split("href=\"")
        .skip(1)
        .filter_map(|r| r.split('"').next())
    {
        let allowed = href.starts_with('#')
            || !href.contains("://")
            || href.starts_with(REPOSITORY)
            || href.starts_with("https://andrealorenzani.github.io");
        assert!(allowed, "{href}");
    }
    assert!(root().join("github_page/.nojekyll").is_file());
    assert!(root().join("github_page/style.css").is_file());
    assert!(root().join(".github/workflows/pages.yml").is_file());
}

#[test]
fn the_forbidden_word_check_works() {
    assert_eq!(forbidden("an agent"), Some("agent"));
    assert_eq!(forbidden("made with AI tools"), Some("AI"));
    assert_eq!(forbidden("said the maid"), None);
}

/// Runs the script that writes the libraries and the timeline, from the tree it is in.
fn page_data(tree: &Path, page: &Path, check: bool) -> std::process::Output {
    let mut command = std::process::Command::new("python3");
    command
        .arg(tree.join("scripts/page-data.py"))
        .arg("--page")
        .arg(page);
    if check {
        command.arg("--check");
    }
    command
        .output()
        .expect("python3 is needed to check the project page")
}

fn assert_success(output: std::process::Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The three-part versions in a text; an address such as 127.0.0.1 has four parts.
fn versions_typed(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|word| word.trim_matches('.'))
        .filter(|word| {
            let parts: Vec<&str> = word.split('.').collect();
            parts.len() == 3 && parts.iter().all(|part| !part.is_empty())
        })
        .map(str::to_owned)
        .collect()
}

// covers: REQ-180
#[test]
fn the_libraries_and_the_timeline_are_what_the_script_writes() {
    assert_success(page_data(
        root(),
        &root().join("github_page/index.html"),
        true,
    ));
    // A version typed by hand inside a block is found out.
    let changed = page().replacen("<td>asm ", "<td>asm 0", 1);
    assert_ne!(changed, page());
    let copy = std::env::temp_dir().join(format!("page-{}.html", std::process::id()));
    std::fs::write(&copy, changed).unwrap();
    let output = page_data(root(), &copy, true);
    std::fs::remove_file(&copy).unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("out of date"));
    check_typed_versions(&page(), &Releases::of_repository());
}

/// Outside the generated blocks the page names no version but the release it is for.
fn check_typed_versions(html: &str, releases: &Releases) {
    let mut rest = html.to_string();
    for name in ["libraries", "timeline"] {
        let start = rest.find(&format!("<!-- generated:{name} -->")).unwrap();
        let end = rest.find(&format!("<!-- end:{name} -->")).unwrap();
        rest.replace_range(start..end, "");
    }
    assert_eq!(
        versions_typed(&rest),
        releases.expected_by(html).into_iter().collect()
    );
}

/// A copy of what the page script reads, with the given snapshots; removed on drop.
struct Tree(PathBuf);

impl Tree {
    fn new(releases: &Releases) -> Self {
        let tree = Self(std::env::temp_dir().join(format!("release-{}", std::process::id())));
        for path in [
            "scripts/page-data.py",
            "Cargo.toml",
            "Cargo.lock",
            "java/pom.xml",
        ] {
            tree.write(path, &read(path));
        }
        for (version, notes) in &releases.snapshots {
            tree.write(
                &format!("releases/{version} - simulated/RELEASE_NOTES.md"),
                notes,
            );
        }
        tree
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn check_all(html: &str, releases: &Releases) {
    check_header(html, releases);
    check_timeline(html, releases);
    check_downloads(html, releases);
    check_footer(html, releases);
    check_typed_versions(html, releases);
}

// covers: REQ-134, REQ-139, REQ-140, REQ-142, REQ-180
#[test]
fn the_page_tests_pass_in_every_state_of_a_release_and_refuse_a_page_left_behind() {
    // Today's page and the snapshots up to its release; then a release that does not exist yet.
    let old_page = page();
    let repository = Releases::of_repository();
    let old = repository.expected_by(&old_page).expect("a released page");
    let mut snapshots = repository.snapshots.clone();
    snapshots.retain(|(version, _)| key(version) <= key(&old));
    let (new, next) = ("998.0.0", "999.0.0");
    // The snapshot is written before the version moves: the gate before it, ...
    check_all(&old_page, &Releases::new(new, snapshots.clone()));
    snapshots.push((
        new.to_string(),
        format!(
            "# contract_broker {new} — Simulated\n\nReleased on 2030-01-02.\n\n\
             ## {new} — 2030-01-02 10:00 +0000\n- Added: a simulated change\n"
        ),
    ));
    // ... then the gate and the continuous integration of the release commit and its tag.
    let in_progress = Releases::new(new, snapshots.clone());
    check_all(&old_page, &in_progress);
    let tree = Tree::new(&in_progress);
    tree.write("index.html", &old_page);
    let written = tree.0.join("index.html");
    assert_success(page_data(&tree.0, &written, true));
    // The version has moved: the old page is refused until it is regenerated.
    let moved = Releases::new(next, snapshots);
    let refused = moved.page_release(&old_page).unwrap_err();
    assert!(refused.contains(&old), "{refused}");
    tree.write("index.html", &old_page.replace(&old, new));
    assert_success(page_data(&tree.0, &written, false));
    assert_success(page_data(&tree.0, &written, true));
    let new_page = std::fs::read_to_string(&written).unwrap();
    check_all(&new_page, &moved);
    assert_eq!(moved.expected_by(&new_page), Some(new.to_string()));
}

#[test]
fn the_page_may_lag_behind_only_while_its_successor_is_being_released() {
    let named = |v: &str| format!("<a href=\"{REPOSITORY}/releases/tag/v{v}\">{v}</a>");
    let none = "No release exists yet";
    let snapshots = |versions: &[&str]| {
        versions
            .iter()
            .map(|v| (v.to_string(), String::new()))
            .collect::<Vec<_>>()
    };
    // Newest by number, not by text: 10.0.0 comes after 9.0.0.
    let releasing = Releases::new("10.0.0", snapshots(&["10.0.0", "2.0.0", "9.0.0"]));
    assert!(releasing.page_release(&named("10.0.0")).is_ok());
    assert!(releasing.page_release(&named("9.0.0")).is_ok());
    assert!(releasing.page_release(&named("2.0.0")).is_err());
    assert!(releasing.page_release(none).is_err());
    for version in ["11.0.0", "10.0.1"] {
        let moved = Releases::new(version, releasing.snapshots.clone());
        assert!(moved.page_release(&named("10.0.0")).is_ok());
        assert!(moved.page_release(&named("9.0.0")).is_err());
    }
    // A page for a release without a snapshot is refused.
    assert!(releasing.page_release(&named("11.0.0")).is_err());
    assert!(releasing.page_release("nothing").is_err());
    // The first release.
    let first = Releases::new("0.1.0", Vec::new());
    assert_eq!(first.page_release(none), Ok(None));
    let first = Releases::new("0.1.0", snapshots(&["0.1.0"]));
    assert_eq!(first.page_release(none), Ok(None));
    let after = Releases::new("1.0.0", first.snapshots.clone());
    assert!(after.page_release(none).is_err());
}
