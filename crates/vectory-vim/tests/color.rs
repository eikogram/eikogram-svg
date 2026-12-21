//! Tests of CSS color parsing.

use vectory_vim::color::{named_color, named_colors, parse_color, NAMED_COLORS};
use vectory_vim::Color;

fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color::rgb(red, green, blue)
}

#[test]
fn the_named_color_table_is_complete_and_sorted() {
    assert_eq!(NAMED_COLORS.len(), 148);
    assert_eq!(named_colors().len(), 148);
    for pair in NAMED_COLORS.windows(2) {
        assert!(
            pair[0].0 < pair[1].0,
            "`{} ` should precede `{}`",
            pair[0].0,
            pair[1].0
        );
    }
}

#[test]
fn every_named_color_resolves_and_serializes_back() {
    for (name, color) in named_colors() {
        assert_eq!(named_color(name), Some(*color), "`{name}`");
        assert_eq!(parse_color(name), Some(*color), "`{name}`");
        // Case-insensitive, as CSS keywords are.
        assert_eq!(parse_color(&name.to_uppercase()), Some(*color), "`{name}`");
        // Every entry is opaque and round-trips through its hex form.
        assert!(color.is_opaque(), "`{name}` should be opaque");
        assert_eq!(parse_color(&color.to_hex()), Some(*color), "`{name}`");
    }
}

#[test]
fn the_named_colors_are_spotted_against_the_specification() {
    let cases = [
        ("black", rgb(0, 0, 0)),
        ("white", rgb(255, 255, 255)),
        ("red", rgb(255, 0, 0)),
        ("lime", rgb(0, 255, 0)),
        ("blue", rgb(0, 0, 255)),
        ("gray", rgb(128, 128, 128)),
        ("grey", rgb(128, 128, 128)),
        ("aqua", rgb(0, 255, 255)),
        ("cyan", rgb(0, 255, 255)),
        ("fuchsia", rgb(255, 0, 255)),
        ("magenta", rgb(255, 0, 255)),
        ("rebeccapurple", rgb(0x66, 0x33, 0x99)),
        ("cornflowerblue", rgb(0x64, 0x95, 0xed)),
        ("lightgoldenrodyellow", rgb(0xfa, 0xfa, 0xd2)),
        ("navajowhite", rgb(0xff, 0xde, 0xad)),
        ("yellowgreen", rgb(0x9a, 0xcd, 0x32)),
        ("darkslategrey", rgb(0x2f, 0x4f, 0x4f)),
        ("dimgrey", rgb(0x69, 0x69, 0x69)),
    ];
    for (name, expected) in cases {
        assert_eq!(named_color(name), Some(expected), "`{name}`");
    }
}

#[test]
fn hex_forms_parse() {
    assert_eq!(parse_color("#000"), Some(rgb(0, 0, 0)));
    assert_eq!(parse_color("#fff"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("#0f0"), Some(rgb(0, 255, 0)));
    assert_eq!(parse_color("#abc"), Some(rgb(0xaa, 0xbb, 0xcc)));
    assert_eq!(parse_color("#333333"), Some(rgb(0x33, 0x33, 0x33)));
    assert_eq!(parse_color("#ABCdef"), Some(rgb(0xab, 0xcd, 0xef)));
    // Four and eight digit forms carry an alpha.
    assert_eq!(parse_color("#0000"), Some(Color::rgba(0, 0, 0, 0)));
    assert_eq!(parse_color("#fffc"), Some(Color::rgba(255, 255, 255, 0xcc)));
    assert_eq!(
        parse_color("#11223344"),
        Some(Color::rgba(0x11, 0x22, 0x33, 0x44))
    );
    // Whitespace around the value is tolerated.
    assert_eq!(parse_color("  #fff\n"), Some(rgb(255, 255, 255)));
}

#[test]
fn functional_notations_parse() {
    assert_eq!(parse_color("rgb(0, 0, 0)"), Some(rgb(0, 0, 0)));
    assert_eq!(parse_color("rgb(255,255,255)"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("RGB( 1 , 2 , 3 )"), Some(rgb(1, 2, 3)));
    assert_eq!(parse_color("rgb(100%, 0%, 50%)"), Some(rgb(255, 0, 128)));
    assert_eq!(
        parse_color("rgba(0, 0, 0, 0.5)"),
        Some(Color::rgba(0, 0, 0, 128))
    );
    assert_eq!(parse_color("rgba(255,0,0,1)"), Some(rgb(255, 0, 0)));
    assert_eq!(
        parse_color("rgba(255,0,0,0)"),
        Some(Color::rgba(255, 0, 0, 0))
    );
    assert_eq!(
        parse_color("rgba(0,0,255,50%)"),
        Some(Color::rgba(0, 0, 255, 128))
    );
    // The space-separated syntax, with a slash before the alpha.
    assert_eq!(parse_color("rgb(0 0 0)"), Some(rgb(0, 0, 0)));
    assert_eq!(
        parse_color("rgb(10 20 30 / 50%)"),
        Some(Color::rgba(10, 20, 30, 128))
    );
    assert_eq!(
        parse_color("rgb(10 20 30/0.5)"),
        Some(Color::rgba(10, 20, 30, 128))
    );
}

#[test]
fn hsl_parses_in_both_syntaxes() {
    assert_eq!(parse_color("hsl(0, 100%, 50%)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("hsl(120, 100%, 50%)"), Some(rgb(0, 255, 0)));
    assert_eq!(parse_color("hsl(240 100% 50%)"), Some(rgb(0, 0, 255)));
    assert_eq!(parse_color("HSL(60 100% 25%)"), Some(rgb(128, 128, 0)));
    assert_eq!(parse_color("hsl(210, 50%, 50%)"), Some(rgb(64, 128, 191)));
    assert_eq!(parse_color("hsl(0 0% 100%)"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("hsl(0 0% 0%)"), Some(rgb(0, 0, 0)));
    assert_eq!(parse_color("hsl(200 0% 50%)"), Some(rgb(128, 128, 128)));
    // The modern syntax reads plain numbers as percentages.
    assert_eq!(parse_color("hsl(120 100 50)"), Some(rgb(0, 255, 0)));
    // Alpha, in both syntaxes and both forms.
    assert_eq!(
        parse_color("hsla(120, 100%, 50%, 0.5)"),
        Some(Color::rgba(0, 255, 0, 128))
    );
    assert_eq!(
        parse_color("hsl(120 100% 50% / 50%)"),
        Some(Color::rgba(0, 255, 0, 128))
    );
    assert_eq!(
        parse_color("hsl(120 100% 50%/0)"),
        Some(Color::rgba(0, 255, 0, 0))
    );
}

#[test]
fn hue_units_and_wrapping() {
    let green = Some(rgb(0, 255, 0));
    assert_eq!(parse_color("hsl(120deg 100% 50%)"), green);
    assert_eq!(parse_color("hsl(133.3333grad 100% 50%)"), green);
    assert_eq!(parse_color("hsl(0.3333333turn 100% 50%)"), green);
    assert_eq!(parse_color("hsl(2.0943951rad 100% 50%)"), green);
    assert_eq!(parse_color("hsl(480 100% 50%)"), green);
    assert_eq!(parse_color("hsl(-240 100% 50%)"), green);
    assert_eq!(parse_color("hsl(360 100% 50%)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("hsl(none 100% 50%)"), Some(rgb(255, 0, 0)));
}

#[test]
fn hsl_components_are_clamped() {
    assert_eq!(parse_color("hsl(0, 150%, 50%)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("hsl(0, -20%, 50%)"), Some(rgb(128, 128, 128)));
    assert_eq!(parse_color("hsl(0, 100%, 150%)"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("hsl(0, 100%, -10%)"), Some(rgb(0, 0, 0)));
    assert_eq!(parse_color("hsla(0, 100%, 50%, 2)"), Some(rgb(255, 0, 0)));
}

#[test]
fn hwb_parses_and_converts() {
    assert_eq!(parse_color("hwb(0 0% 0%)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("hwb(120 0% 0%)"), Some(rgb(0, 255, 0)));
    assert_eq!(parse_color("hwb(240deg 0% 0%)"), Some(rgb(0, 0, 255)));
    assert_eq!(parse_color("HWB(120 20% 20%)"), Some(rgb(51, 204, 51)));
    assert_eq!(parse_color("hwb(0 100% 0%)"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("hwb(0 0% 100%)"), Some(rgb(0, 0, 0)));
    assert_eq!(
        parse_color("hwb(180 0% 0% / .5)"),
        Some(Color::rgba(0, 255, 255, 128))
    );
    assert_eq!(
        parse_color("hwb(0 0% 0%/50%)"),
        Some(Color::rgba(255, 0, 0, 128))
    );
}

#[test]
fn hwb_grays_are_normalized() {
    // When whiteness and blackness sum to 100% or more, the result is a gray.
    assert_eq!(parse_color("hwb(0 50% 50%)"), Some(rgb(128, 128, 128)));
    assert_eq!(parse_color("hwb(0 100% 100%)"), Some(rgb(128, 128, 128)));
    assert_eq!(parse_color("hwb(90 75% 75%)"), Some(rgb(128, 128, 128)));
    assert_eq!(parse_color("hwb(0 80% 20%)"), Some(rgb(204, 204, 204)));
    // Out-of-range amounts are clamped first, then normalized: 100 / 150.
    assert_eq!(parse_color("hwb(0 150% 50%)"), Some(rgb(170, 170, 170)));
}

#[test]
fn out_of_gamut_components_are_clamped() {
    assert_eq!(parse_color("rgb(300, -20, 0)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("rgb(120%, 0%, 0%)"), Some(rgb(255, 0, 0)));
    assert_eq!(parse_color("rgba(0,0,0,2)"), Some(rgb(0, 0, 0)));
}

#[test]
fn the_transparent_keyword_is_not_a_named_color() {
    assert_eq!(named_color("transparent"), None);
    assert_eq!(parse_color("transparent"), Some(Color::TRANSPARENT));
    assert_eq!(Color::TRANSPARENT.alpha, 0);
    assert_eq!(Color::TRANSPARENT.to_hex(), "#00000000");
}

#[test]
fn colors_serialize_as_short_hex_when_opaque() {
    assert_eq!(rgb(255, 0, 0).to_hex(), "#ff0000");
    assert_eq!(Color::rgba(255, 0, 0, 128).to_hex(), "#ff000080");
    assert_eq!(Color::TRANSPARENT.to_hex(), "#00000000");
    assert_eq!(rgb(255, 0, 0).to_string(), "#ff0000");
    assert_eq!(rgb(255, 0, 0).with_alpha(1).to_hex(), "#ff000001");
    assert!(rgb(1, 2, 3).is_opaque());
    assert!(!Color::TRANSPARENT.is_opaque());
    assert_eq!(rgb(0, 0, 0).to_unit(), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(rgb(255, 255, 255).to_unit(), [1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn unsupported_color_functions_are_rejected() {
    for text in [
        "",
        "   ",
        "#",
        "#12",
        "#12345",
        "#1234567",
        "#123456789",
        "#gggggg",
        "rgb(0,0)",
        "rgb(0,0,0,0,0)",
        "rgb(0 0)",
        "rgb()",
        "rgba(0,0,0,)",
        "hsl(0, 100%)",
        "hsl(0, 100, 50)",
        "hsl(0 100% 50% 1)",
        "hsl(0deg 100% 50% / )",
        "hsl(abc 100% 50%)",
        "hsl(0, 100%, 50%",
        "hwb(0, 0%, 0%)",
        "hwb(0 0%)",
        "hwba(0 0% 0%)",
        "color(display-p3 1 0 0)",
        "var(--brand)",
        "not-a-color",
        "rgb(0,0,0",
    ] {
        assert!(
            parse_color(text).is_none(),
            "`{text}` should not parse, but gave {:?}",
            parse_color(text)
        );
    }
}
