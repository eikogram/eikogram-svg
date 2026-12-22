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
