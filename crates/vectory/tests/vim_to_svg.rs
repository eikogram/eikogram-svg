//! Canonical bytes and drawing equality through the public conversion API.

#[path = "../../vectory-vim/tests/common/mod.rs"]
mod common;

use vectory::svg::{serialize::serialize, SvgDocument};
use vectory::vim::Drawing;
use vectory::{svg_to_vim, to_svg_string, vim_to_svg};

fn drawing(name: &str) -> Drawing {
    let source = SvgDocument::parse(common::fixture(name)).expect("fixture parses");
    svg_to_vim(&source).expect("fixture converts").0
}

#[test]
fn canonical_presentation() {
    let output = to_svg_string(&drawing("presentation"));
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical");
    let golden = directory.join("presentation.svg");
    if std::env::var("UPDATE_CANONICAL_SVG").as_deref() == Ok("1") {
        std::fs::create_dir_all(directory).expect("create golden directory");
        std::fs::write(&golden, &output).expect("write canonical SVG");
    }
    assert_eq!(
        output,
        std::fs::read_to_string(golden).expect("read golden")
    );
}

const TEXT_SOURCE: &str = include_str!("fixtures/text.svg");

fn text_drawing() -> Drawing {
    let source = SvgDocument::parse(TEXT_SOURCE).expect("text fixture parses");
    svg_to_vim(&source).expect("text fixture converts").0
}

#[test]
fn canonical_text() {
    let output = to_svg_string(&text_drawing());
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical");
    let golden = directory.join("text.svg");
    if std::env::var("UPDATE_CANONICAL_SVG").as_deref() == Ok("1") {
        std::fs::create_dir_all(directory).expect("create golden directory");
        std::fs::write(&golden, &output).expect("write canonical SVG");
    }
    assert_eq!(
        output,
        std::fs::read_to_string(golden).expect("read golden")
    );
}

#[test]
fn text_survives_round_trips_byte_for_byte() {
    let original = text_drawing();
    let output = to_svg_string(&original);
    assert_eq!(serialize(&vim_to_svg(&original)), output);
    let parsed = SvgDocument::parse(&output).expect("canonical SVG parses");
    assert_eq!(serialize(&parsed), output);
    let (round_trip, _) = svg_to_vim(&parsed).expect("canonical SVG converts");
    // from_svg(to_svg(from_svg(d))) == from_svg(d)
    assert_eq!(round_trip, original);
    assert_eq!(to_svg_string(&round_trip), output);
}

#[test]
fn the_documented_text_example_matches_the_output() {
    let output = to_svg_string(&text_drawing());
    let docs = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/canonical-serialization.md"),
    )
    .expect("read docs");
    for element in ["rotated", "shifted"] {
        let line = output
            .lines()
            .find(|line| line.contains(element))
            .expect("example element is in the output")
            .trim();
        assert!(docs.contains(line), "docs should show `{line}`");
    }
}

#[test]
fn text_content_is_escaped_and_attributes_keep_a_fixed_order() {
    let output = to_svg_string(&text_drawing());
    assert!(
        output.contains("inner &amp; &lt;escaped&gt;</tspan>"),
        "{output}"
    );
    // Position, then font properties, then paint.
    let order = [
        "x=\"",
        "y=\"",
        "dx=\"",
        "dy=\"",
        "font-family=\"",
        "font-size=\"",
        "font-weight=\"",
        "font-style=\"",
        "text-anchor=\"",
        "fill=\"",
    ];
    let mut tags = 0;
    for part in output.split("<tspan").skip(1) {
        let tag = part.split('>').next().expect("tag ends");
        tags += 1;
        let mut last = 0;
        for name in order {
            if let Some(found) = tag.find(&format!(" {name}")) {
                assert!(found >= last, "`{name}` out of order in {tag}");
                last = found;
            }
        }
    }
    assert!(tags >= 6, "{tags} tspans");
}

#[test]
fn canonical_bytes_and_drawings_survive_round_trips() {
    for &name in common::CONVERTIBLE {
        let original = drawing(name);
        let output = to_svg_string(&original);
        assert_eq!(serialize(&vim_to_svg(&original)), output, "{name}");
        let parsed = SvgDocument::parse(&output).expect("canonical SVG parses");
        assert_eq!(serialize(&parsed), output, "{name}");
        let (round_trip, _) = svg_to_vim(&parsed).expect("canonical SVG converts");
        assert_eq!(round_trip, original, "{name}");
    }
}
