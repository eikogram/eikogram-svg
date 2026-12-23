use serde_json::{json, Value};
use vectory_vim::capability::{Capabilities, Capability, Support};
use vectory_vim::ledger::{CapabilityEffect, CapabilityEntry};

#[test]
fn vim_and_svg_capabilities_and_directional_ledgers_have_expected_json(
) -> Result<(), serde_json::Error> {
    let vim = Capabilities::vim();
    let svg = Capabilities::svg();

    assert_eq!(
        serde_json::from_str::<Value>(&vim.to_json().to_string())?,
        json!({
            "transparency": "full",
            "shadings.linear": "partial",
            "shadings.radial": "partial",
            "shadings.mesh": "partial",
            "clipping": "none",
            "text_semantics": "partial",
            "color_spaces.srgb": "full",
            "color_spaces.non_srgb": "full"
        })
    );
    assert_eq!(
        serde_json::from_str::<Value>(&svg.to_json().to_string())?,
        json!({
            "transparency": "partial",
            "shadings.linear": "partial",
            "shadings.radial": "partial",
            "shadings.mesh": "partial",
            "clipping": "partial",
            "text_semantics": "partial",
            "color_spaces.srgb": "partial",
            "color_spaces.non_srgb": "partial"
        })
    );

    assert_eq!(
        serde_json::from_str::<Value>(&CapabilityEntry::ledger_json(&vim.diff(&svg)).to_string())?,
        json!([
            {"feature": "transparency", "effect": "approximated"},
            {"feature": "shadings.linear", "effect": "kept"},
            {"feature": "shadings.radial", "effect": "kept"},
            {"feature": "shadings.mesh", "effect": "kept"},
            {"feature": "clipping", "effect": "kept"},
            {"feature": "text_semantics", "effect": "kept"},
            {"feature": "color_spaces.srgb", "effect": "approximated"},
            {"feature": "color_spaces.non_srgb", "effect": "approximated"}
        ])
    );
    assert_eq!(
        serde_json::from_str::<Value>(&CapabilityEntry::ledger_json(&svg.diff(&vim)).to_string())?,
        json!([
            {"feature": "transparency", "effect": "kept"},
            {"feature": "shadings.linear", "effect": "kept"},
            {"feature": "shadings.radial", "effect": "kept"},
            {"feature": "shadings.mesh", "effect": "kept"},
            {"feature": "clipping", "effect": "dropped"},
            {"feature": "text_semantics", "effect": "kept"},
            {"feature": "color_spaces.srgb", "effect": "kept"},
            {"feature": "color_spaces.non_srgb", "effect": "kept"}
        ])
    );
    Ok(())
}

#[test]
fn text_semantics_is_partial_for_the_vim() {
    use vectory_vim::capability::{attribute_support, element_support};

    let vim = Capabilities::vim();
    assert_eq!(vim.support(Capability::TextSemantics), Support::Partial);
    // SVG text survives the trip into the VIM, so it is no longer dropped.
    let entries = Capabilities::svg().diff(&vim);
    let kept = CapabilityEntry {
        feature: Capability::TextSemantics,
        effect: CapabilityEffect::Kept,
    };
    assert!(entries.contains(&kept));

    assert_eq!(element_support("text"), Support::Partial);
    assert_eq!(element_support("tspan"), Support::Partial);
    assert_eq!(element_support("textPath"), Support::None);
    for element in ["text", "tspan"] {
        for attribute in [
            "x",
            "y",
            "dx",
            "dy",
            "font-family",
            "font-size",
            "font-weight",
            "font-style",
            "text-anchor",
            "fill",
        ] {
            assert_eq!(
                attribute_support(element, attribute),
                Support::Full,
                "{element}@{attribute}"
            );
        }
        for attribute in ["rotate", "lengthAdjust", "textLength"] {
            assert_eq!(
                attribute_support(element, attribute),
                Support::None,
                "{element}@{attribute}"
            );
        }
    }
    assert_eq!(attribute_support("text", "transform"), Support::Full);
    assert_eq!(attribute_support("tspan", "transform"), Support::None);
    for element in ["svg", "g", "use", "symbol"] {
        for attribute in [
            "font-family",
            "font-size",
            "font-weight",
            "font-style",
            "text-anchor",
        ] {
            assert_eq!(
                attribute_support(element, attribute),
                Support::Full,
                "{element}@{attribute}"
            );
        }
    }
    assert_eq!(attribute_support("rect", "font-family"), Support::None);
}

#[test]
fn diff_handles_every_source_and_target_level() {
    use CapabilityEffect::{Approximated, Dropped, Kept};
    use Support::{Full, None, Partial};

    let feature = Capability::Transparency;
    let levels = [Full, Partial, None];
    let expected = [
        [Kept, Approximated, Dropped],
        [Kept, Kept, Dropped],
        [Kept, Kept, Kept],
    ];
    for (source_level, effects) in levels.into_iter().zip(expected) {
        let source = Capabilities::new([(feature, source_level)]);
        for (target_level, effect) in levels.into_iter().zip(effects) {
            let target = if target_level == None {
                Capabilities::new([])
            } else {
                Capabilities::new([(feature, target_level)])
            };
            assert!(source
                .diff(&target)
                .contains(&CapabilityEntry { feature, effect }));
        }
    }
}
