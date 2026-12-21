//! Tests the v1 coverage schema against the SVG fixture corpus.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use vectory_svg::coverage::{
    counters, directory_counters, PARTIAL_ELEMENTS, SHAPE_ELEMENTS, TYPED_ELEMENTS,
};
use vectory_svg::{SvgDocument, SvgElementName, SvgNode};

#[test]
fn fixture_counters_match_the_golden() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/coverage.json")).expect("valid golden JSON");
    assert_eq!(
        directory_counters(&fixtures).expect("read fixtures"),
        expected
    );
}

#[test]
fn the_golden_counts_fixture_text_as_supported() {
    let golden: Value =
        serde_json::from_str(include_str!("fixtures/coverage.json")).expect("valid golden JSON");
    let unsupported = golden["files"]
        .as_array()
        .and_then(|files| {
            files
                .iter()
                .find(|file| file["path"] == "unsupported.svg")
        })
        .expect("unsupported.svg is in the golden");
    let elements = &unsupported["counts"]["elements"];
    assert_eq!(elements["supported"]["text"], 1);
    assert!(elements["unknown"].get("text").is_none());
}

#[test]
fn typed_elements_have_exactly_one_status() {
    let mut root = SvgNode::new(SvgElementName::Svg);
    for name in TYPED_ELEMENTS.iter().copied().filter(|name| *name != "svg") {
        let variant = SvgElementName::from_name(name);
        assert!(variant.is_typed(), "{name}");
        root.push_child(SvgNode::new(variant));
    }

    let measured = counters(&SvgDocument::new(root));
    let elements = &measured["elements"];
    let supported = elements["supported"].as_object().expect("supported counts");
    let partial = elements["partly_supported"]
        .as_object()
        .expect("partly supported counts");
    let unknown = elements["unknown"].as_object().expect("unknown counts");
    assert!(unknown.is_empty());
    assert_eq!(
        partial.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        PARTIAL_ELEMENTS.iter().copied().collect()
    );

    let mut classified = BTreeSet::new();
    for name in SHAPE_ELEMENTS {
        assert_eq!(supported[*name], 1);
        assert!(classified.insert(*name));
    }
    for (name, count) in supported
        .iter()
        .filter(|(name, _)| !SHAPE_ELEMENTS.contains(&name.as_str()))
    {
        assert_eq!(*count, 1);
        assert!(classified.insert(name.as_str()));
    }
    for name in PARTIAL_ELEMENTS {
        assert_eq!(partial[*name], 1);
        assert!(classified.insert(*name));
    }
    assert_eq!(classified, TYPED_ELEMENTS.iter().copied().collect());
}

#[test]
fn foreign_elements_use_existing_local_name_classification() {
    for xml in [
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:o="urn:other"><o:rect x="1"/><o:title/></svg>"#,
        r#"<svg><rect xmlns="urn:other" x="1"/><title xmlns="urn:other"/></svg>"#,
    ] {
        let document = SvgDocument::parse(xml).expect("valid SVG with foreign elements");
        let serialized = document.to_string();
        let reparsed = SvgDocument::parse(&serialized).expect("serialized foreign elements");
        assert_eq!(counters(&reparsed), counters(&document));
        assert_eq!(reparsed.to_string(), serialized);
        assert_eq!(
            counters(&document),
            serde_json::json!({
                "attributes": {
                    "partly_supported": {}, "supported": { "x": 1 }, "unknown": {},
                },
                "elements": {
                    "partly_supported": { "title": 1 },
                    "supported": { "svg": 1, "rect": 1 }, "unknown": {},
                },
            })
        );
    }
}

#[test]
fn foreign_geometry_and_svg_descendants_use_existing_typed_model() {
    let document = SvgDocument::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:o="urn:other" xmlns:s="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><o:path d="M0 0" transform="translate(1)" x="2" xlink:href="#item"><s:rect x="1"/><s:title/></o:path></svg>"##,
    )
    .expect("foreign attributes use existing geometry parsing");
    let serialized = document.to_string();
    let reparsed = SvgDocument::parse(&serialized).expect("serialized mixed namespaces");
    assert_eq!(counters(&reparsed), counters(&document));
    assert_eq!(reparsed.to_string(), serialized);
    assert_eq!(
        counters(&document),
        serde_json::json!({
            "attributes": {
                "partly_supported": { "xlink:href": 1 },
                "supported": { "d": 1, "transform": 1, "x": 2 }, "unknown": {},
            },
            "elements": {
                "partly_supported": { "title": 1 },
                "supported": { "svg": 1, "rect": 1, "path": 1 }, "unknown": {},
            },
        })
    );
}

#[test]
fn element_support_depends_only_on_the_name() {
    let document = SvgDocument::parse(
        r#"<svg><svg viewBox="0 0 8 8"><text x="1" data-test="a"/></svg><title id="t">Name</title></svg>"#,
    )
    .expect("valid SVG");
    let measured = counters(&document);
    assert_eq!(
        measured,
        serde_json::json!({
            "attributes": {
                "partly_supported": { "id": 1 },
                "supported": { "viewBox": 1, "x": 1 },
                "unknown": { "data-test": 1 },
            },
            "elements": {
                "partly_supported": { "title": 1 },
                "supported": { "svg": 2, "text": 1 },
                "unknown": {},
            },
        })
    );
}

#[test]
fn text_and_tspan_are_counted_as_typed_elements() {
    let document = SvgDocument::parse(
        r#"<svg><text x="1 2" y="3">a <tspan dy="1">b</tspan><tspan rotate="5">c</tspan></text></svg>"#,
    )
    .expect("valid SVG");
    assert_eq!(
        counters(&document),
        serde_json::json!({
            "attributes": {
                "partly_supported": {},
                "supported": { "dy": 1, "x": 1, "y": 1 },
                "unknown": { "rotate": 1 },
            },
            "elements": {
                "partly_supported": {},
                "supported": { "svg": 1, "text": 1, "tspan": 2 },
                "unknown": {},
            },
        })
    );
    let report = vectory_svg::coverage::report(&document);
    assert_eq!(report.element_count, 4);
    assert_eq!(report.typed_element_count, 4);
    assert!(report.untyped_elements.is_empty());
    assert!(TYPED_ELEMENTS.contains(&"text"));
    assert!(TYPED_ELEMENTS.contains(&"tspan"));
}

#[test]
fn coverage_preserves_existing_namespace_parsing_and_serialization() {
    let document = SvgDocument::parse(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:o="urn:other"><o:rect x="1"><title/></o:rect></svg>"#,
    ).expect("valid mixed namespaces");
    assert_eq!(document.root.children[0].name, SvgElementName::Rect);
    assert_eq!(document.root.children[0].attributes.len(), 1);
    assert!(document.root.children[0].children[0].attributes.is_empty());
    assert_eq!(
        document.to_string(),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<svg xmlns=\"http://www.w3.org/2000/svg\">\n",
            "  <rect x=\"1\">\n",
            "    <title/>\n",
            "  </rect>\n",
            "</svg>\n",
        )
    );
}

#[test]
fn coverage_does_not_make_foreign_geometry_opaque() {
    for attribute in [
        r#"d="foreign data""#,
        r#"transform="foreign transform""#,
        r#"x="foreign length""#,
    ] {
        let xml = format!(r#"<svg xmlns:o="urn:other"><o:path {attribute}/></svg>"#);
        assert!(SvgDocument::parse(&xml).is_err(), "{attribute}");
    }
}
