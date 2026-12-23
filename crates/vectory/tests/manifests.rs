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

#[test]
fn the_release_rehearsal_dry_runs_every_publishable_crate() {
    let workflow = workspace_file(".github/workflows/release.yml");
    let dry_run = workflow
        .lines()
        .find(|line| line.contains("cargo publish --dry-run"))
        .expect("release.yml has no `cargo publish --dry-run` step");
    let words: Vec<&str> = dry_run.split_whitespace().collect();
    let selected: Vec<&str> = words
        .windows(2)
        .filter(|pair| pair[0] == "-p")
        .map(|pair| pair[1])
        .collect();
    for name in publishable() {
        assert!(
            selected.contains(&name),
            "release.yml dry-run does not select `-p {name}`: {}",
            dry_run.trim()
        );
    }
}

#[test]
fn the_release_rehearsal_checks_packaged_metadata_for_every_publishable_crate() {
    let workflow = workspace_file(".github/workflows/release.yml");
    let list = workflow
        .lines()
        .find(|line| line.trim_start().starts_with("for name in ["))
        .expect("release.yml has no packaged-metadata loop");
    for name in publishable() {
        assert!(
            list.contains(&format!("'{name}'")),
            "release.yml packaged-metadata check skips {name}: {}",
            list.trim()
        );
    }
}

#[test]
fn the_changelog_lists_every_publishable_crate() {
    let changelog = workspace_file("CHANGELOG.md");
    for name in publishable() {
        let entry = format!("- `{name}`:");
        assert!(
            changelog.lines().any(|line| line.starts_with(&entry)),
            "CHANGELOG.md has no `{entry}` entry"
        );
    }
}
