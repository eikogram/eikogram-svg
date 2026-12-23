//! The crates.io metadata every workspace crate must carry. `cargo metadata`
//! reads these same manifests, so a missing line here is a missing field there.

use std::fs;
use std::path::PathBuf;

/// Crates that are published, so docs.rs will have a page for them.
const PUBLISHED: [&str; 4] = ["vectory", "vectory-svg", "vectory-vim", "claricle-svg"];

const CRATES: [&str; 5] = [
    "vectory",
    "vectory-svg",
    "vectory-vim",
    "vectory-wasm",
    "claricle-svg",
];

fn manifest(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(name)
        .join("Cargo.toml");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn every_published_crate_points_documentation_at_its_own_docs_rs_page() {
    for name in PUBLISHED {
        let expected = format!("documentation = \"https://docs.rs/{name}\"");
        assert!(
            manifest(name).lines().any(|line| line.trim() == expected),
            "{name}: Cargo.toml has no `{expected}`"
        );
    }
}

#[test]
fn the_unpublished_wasm_crate_has_no_documentation_url() {
    let text = manifest("vectory-wasm");
    assert!(text.lines().any(|line| line.trim() == "publish = false"));
    assert!(
        !text
            .lines()
            .any(|line| line.trim_start().starts_with("documentation")),
        "vectory-wasm is publish = false, so docs.rs will never have a page for it"
    );
}

#[test]
fn every_crate_inherits_the_shared_publishing_fields() {
    for name in CRATES {
        let text = manifest(name);
        for field in [
            "readme",
            "keywords",
            "categories",
            "rust-version",
            "repository",
        ] {
            let expected = format!("{field}.workspace = true");
            assert!(
                text.lines().any(|line| line.trim() == expected),
                "{name}: Cargo.toml has no `{expected}`"
            );
        }
    }
}

fn workspace_file(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every workspace crate whose manifest does not opt out with `publish = false`:
/// the set `cargo publish` would upload.
fn publishable() -> Vec<&'static str> {
    CRATES
        .into_iter()
        .filter(|name| {
            !manifest(name)
                .lines()
                .any(|line| line.trim() == "publish = false")
        })
        .collect()
}

#[test]
fn the_published_list_matches_the_manifests() {
    let mut expected = PUBLISHED.to_vec();
    expected.sort_unstable();
    let mut actual = publishable();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

/// The crates release.yml's `CRATES:` env line lists; its dry-run, metadata
/// check and publish steps all loop over it.
fn release_crates(workflow: &str) -> Vec<&str> {
    workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("CRATES:"))
        .expect("release.yml has no `CRATES:` env line")
        .split_whitespace()
        .collect()
}

#[test]
fn the_release_workflow_lists_every_publishable_crate() {
    let workflow = workspace_file(".github/workflows/release.yml");
    let listed = release_crates(&workflow);
    for name in publishable() {
        assert!(
            listed.contains(&name),
            "release.yml CRATES does not list {name}: {listed:?}"
        );
    }
}

#[test]
fn the_release_workflow_dry_runs_and_checks_metadata_for_the_listed_crates() {
    let workflow = workspace_file(".github/workflows/release.yml");
    for needle in [
        "for crate in $CRATES; do args+=(-p \"$crate\"); done",
        "cargo publish --dry-run \"${args[@]}\"",
        "for name in os.environ['CRATES'].split():",
        "for field in ['description', 'keywords', 'categories', 'readme', 'documentation']:",
    ] {
        assert!(
            workflow.lines().any(|line| line.trim() == needle),
            "release.yml has no `{needle}`"
        );
    }
}

#[test]
fn the_changelog_lists_every_publishable_crate() {
    let changelog = workspace_file("CHANGELOG.md");
    for name in publishable() {
        let entry = format!("- **`{name}`**:");
        assert!(
            changelog.lines().any(|line| line.starts_with(&entry)),
            "CHANGELOG.md has no `{entry}` entry"
        );
    }
}
