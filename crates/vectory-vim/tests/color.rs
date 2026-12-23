//! Tests of CSS color parsing.

use vectory_vim::color::{
    named_color, named_colors, parse_color, parse_css_color, ColorSpace, CssColor, NAMED_COLORS,
};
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

#[test]
fn css_color_4_forms_parse_in_their_space_and_reemit_canonically() {
    let cases = [
        ("hsl(120 100% 25%)", ColorSpace::Hsl, "hsl(120 100% 25%)"),
        ("hsl(120deg 100% 25%)", ColorSpace::Hsl, "hsl(120 100% 25%)"),
        (
            "hsla(120, 100%, 25%, 0.5)",
            ColorSpace::Hsl,
            "hsl(120 100% 25% / 0.5)",
        ),
        (
            "hsl(0.5turn 40 60 / 50%)",
            ColorSpace::Hsl,
            "hsl(180 40% 60% / 0.5)",
        ),
        ("hsl(0 57% 29%)", ColorSpace::Hsl, "hsl(0 57% 29%)"),
        ("hwb(30 29% 58%)", ColorSpace::Hwb, "hwb(30 29% 58%)"),
        ("lab(57% 37% -29%)", ColorSpace::Lab, "lab(57 46.25 -36.25)"),
        ("lch(29% 33% 10)", ColorSpace::Lch, "lch(29 49.5 10)"),
        ("lab(5E1 0 0)", ColorSpace::Lab, "lab(50 0 0)"),
        (
            "color(srgb 1E-1 0 0)",
            ColorSpace::Srgb,
            "color(srgb 0.1 0 0)",
        ),
        ("hwb(30 20% 10%)", ColorSpace::Hwb, "hwb(30 20% 10%)"),
        (
            "hwb(30 20% 10% / 0.25)",
            ColorSpace::Hwb,
            "hwb(30 20% 10% / 0.25)",
        ),
        (
            "lab(52.5 40 -20.25)",
            ColorSpace::Lab,
            "lab(52.5 40 -20.25)",
        ),
        (
            "LAB(52.5 40 -20.25)",
            ColorSpace::Lab,
            "lab(52.5 40 -20.25)",
        ),
        ("lab(50% 100% -50%)", ColorSpace::Lab, "lab(50 125 -62.5)"),
        ("lch(50% 50% 0.5turn)", ColorSpace::Lch, "lch(50 75 180)"),
        (
            "lch(62.25 40.5 300 / 0.75)",
            ColorSpace::Lch,
            "lch(62.25 40.5 300 / 0.75)",
        ),
        (
            "oklab(0.628 0.2249 0.1258)",
            ColorSpace::Oklab,
            "oklab(0.628 0.2249 0.1258)",
        ),
        ("oklab(50% 100% 0%)", ColorSpace::Oklab, "oklab(0.5 0.4 0)"),
        (
            "oklch(60% 25% 90deg)",
            ColorSpace::Oklch,
            "oklch(0.6 0.1 90)",
        ),
        (
            "oklch(0.7 0.15 250)",
            ColorSpace::Oklch,
            "oklch(0.7 0.15 250)",
        ),
        (
            "color(srgb 0.25 0.5 0.75)",
            ColorSpace::Srgb,
            "color(srgb 0.25 0.5 0.75)",
        ),
        (
            "color(srgb-linear 0.2 0.4 0.6)",
            ColorSpace::SrgbLinear,
            "color(srgb-linear 0.2 0.4 0.6)",
        ),
        (
            "color(display-p3 1 0.5 0)",
            ColorSpace::DisplayP3,
            "color(display-p3 1 0.5 0)",
        ),
        (
            "color(display-p3 100% 50% 0% / 50%)",
            ColorSpace::DisplayP3,
            "color(display-p3 1 0.5 0 / 0.5)",
        ),
        (
            "color(display-p3 1.25 -0.5 0)",
            ColorSpace::DisplayP3,
            "color(display-p3 1.25 -0.5 0)",
        ),
        (
            "color(a98-rgb 0.4 0.7 0.2)",
            ColorSpace::A98Rgb,
            "color(a98-rgb 0.4 0.7 0.2)",
        ),
        (
            "color(prophoto-rgb 0.5 0.4 0.3)",
            ColorSpace::ProphotoRgb,
            "color(prophoto-rgb 0.5 0.4 0.3)",
        ),
        (
            "color(rec2020 50% 25% 0%)",
            ColorSpace::Rec2020,
            "color(rec2020 0.5 0.25 0)",
        ),
        (
            "color(xyz-d50 0.3 0.4 0.2)",
            ColorSpace::XyzD50,
            "color(xyz-d50 0.3 0.4 0.2)",
        ),
        (
            "color(xyz-d65 0.3 0.4 0.2)",
            ColorSpace::XyzD65,
            "color(xyz-d65 0.3 0.4 0.2)",
        ),
        (
            "color(xyz 0.3 0.4 0.2)",
            ColorSpace::Xyz,
            "color(xyz 0.3 0.4 0.2)",
        ),
    ];
    for (text, space, canonical) in cases {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(color.space, space, "`{text}`");
        assert_eq!(color.to_css(), canonical, "`{text}`");
        assert_eq!(color.to_string(), canonical, "`{text}`");
        // The canonical text is a fixed point: it reads back to the same color.
        assert_eq!(parse_css_color(canonical), Some(color), "`{canonical}`");
    }
}

#[test]
fn percentages_reemit_as_a_stable_fixed_point() {
    // Every whole percentage of every reference, and of the alpha, writes text
    // that reads back to the same color and writes the same text again.
    for percent in 0..=100 {
        for template in [
            "hsl(0 P% P% / P%)",
            "hwb(0 P% P%)",
            "lab(P% P% -P%)",
            "lch(P% P% 0)",
            "oklab(P% P% -P%)",
            "oklch(P% P% 0)",
            "color(rec2020 P% P% P%)",
        ] {
            let text = template.replace('P', &percent.to_string());
            let color = parse_css_color(&text).unwrap_or_else(|| panic!("`{text}` should parse"));
            let canonical = color.to_css();
            assert_eq!(parse_css_color(&canonical), Some(color), "`{text}`");
            assert_eq!(
                parse_css_color(&canonical).map(|again| again.to_css()),
                Some(canonical.clone()),
                "`{text}`"
            );
        }
        // Percentages of 100 are written as the whole number itself.
        let hsl = format!("hsl(0 {percent}% {percent}%)");
        assert_eq!(
            parse_css_color(&hsl).map(|color| color.to_css()),
            Some(hsl.clone())
        );
    }
}

#[test]
fn non_whole_percentages_of_100_reemit_exactly() {
    // Saturation, lightness, whiteness, blackness and lab/lch lightness are
    // percentages of 100: the number written is the number stored, with or
    // without the `%`.
    let cases = [
        ("hsl(0 59.3065518 50)", "hsl(0 59.3065518% 50%)"),
        ("hsl(0 59.3065518% 50%)", "hsl(0 59.3065518% 50%)"),
        (
            "hsl(0 90.85955031% 12.3456789012345%)",
            "hsl(0 90.85955031% 12.3456789012345%)",
        ),
        ("hsla(0, 90.85955031%, 33.3%)", "hsl(0 90.85955031% 33.3%)"),
        (
            "hwb(0 29.0000001% 58.123456789%)",
            "hwb(0 29.0000001% 58.123456789%)",
        ),
        (
            "hwb(0 29.0000001 58.123456789)",
            "hwb(0 29.0000001% 58.123456789%)",
        ),
        ("lab(59.3065518% 0 0)", "lab(59.3065518 0 0)"),
        ("lch(90.85955031% 10 20)", "lch(90.85955031 10 20)"),
    ];
    for (text, canonical) in cases {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(color.to_css(), canonical, "`{text}`");
        assert_eq!(parse_css_color(canonical), Some(color), "`{canonical}`");
    }
    // A sweep of values with many decimals, written both ways.
    let mut value: f64 = 0.123456789;
    for _ in 0..2000 {
        value = (value * 7.3 + 0.7316) % 100.0;
        for text in [
            format!("hsl(0 {value} {value})"),
            format!("hsl(0 {value}% {value}%)"),
            format!("hwb(0 {value}% {value})"),
            format!("lab({value}% 0 0)"),
            format!("lch({value} 0 0)"),
        ] {
            let color = parse_css_color(&text).unwrap_or_else(|| panic!("`{text}` should parse"));
            let canonical = color.to_css();
            assert_eq!(
                parse_css_color(&canonical),
                Some(color),
                "`{text}` -> `{canonical}`"
            );
            assert!(
                canonical.contains(&value.to_string()),
                "`{text}` -> `{canonical}`"
            );
        }
    }
}

#[test]
fn values_that_overflow_when_scaled_are_rejected() {
    // Each of these is finite as written, and infinite once scaled to its
    // reference or to degrees; an infinite component has no canonical text.
    for text in [
        "lab(50 1e307% 0)",
        "lab(50 0 -1e307%)",
        "lch(50 1e307% 0)",
        "oklch(0.5 0.1 1e307turn)",
        "hsl(1e307turn 50% 50%)",
        "hwb(1.7e308rad 0% 0%)",
    ] {
        assert!(
            parse_css_color(text).is_none(),
            "`{text}` should not parse, but gave {:?}",
            parse_css_color(text)
        );
    }
    // The largest values that stay finite still parse, and their text reads
    // back.
    for text in [
        "lab(50 1e305% 0)",
        "oklch(0.5 0.1 1e305turn)",
        "hsl(1e308 50% 50%)",
    ] {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert!(
            color.components.iter().all(|value| value.is_finite()),
            "`{text}`"
        );
        assert_eq!(parse_css_color(&color.to_css()), Some(color), "`{text}`");
    }
}

#[test]
fn hsl_and_hwb_keep_their_space_and_agree_with_parse_color() {
    for (text, space) in [
        ("hsl(0, 100%, 50%)", ColorSpace::Hsl),
        ("hsl(240 100% 50%)", ColorSpace::Hsl),
        ("HSL(60 100% 25%)", ColorSpace::Hsl),
        ("hsl(210, 50%, 50%)", ColorSpace::Hsl),
        ("hsl(120 100 50)", ColorSpace::Hsl),
        ("hsla(120, 100%, 50%, 0.5)", ColorSpace::Hsl),
        ("hsl(-240 100% 50%)", ColorSpace::Hsl),
        ("hsl(0, 150%, 50%)", ColorSpace::Hsl),
        ("hwb(120 0% 0%)", ColorSpace::Hwb),
        ("HWB(120 20% 20%)", ColorSpace::Hwb),
        ("hwb(180 0% 0% / .5)", ColorSpace::Hwb),
        ("hwb(0 150% 50%)", ColorSpace::Hwb),
    ] {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(color.space, space, "`{text}`");
        assert_eq!(Some(color.to_color()), parse_color(text), "`{text}`");
    }
    // The comma syntax takes only percentages, in both parsers.
    assert_eq!(parse_color("hsl(0, 100, 50)"), None);
    assert_eq!(parse_css_color("hsl(0, 100, 50)"), None);
    // A `none` hue is read by `parse_color` only, so it arrives as sRGB.
    assert_eq!(
        parse_css_color("hsl(none 100% 50%)"),
        Some(CssColor::from(rgb(255, 0, 0)))
    );
}

#[test]
fn hsl_and_hwb_with_a_none_component_take_parse_colors_answer() {
    for text in [
        "hsl(none 100% 50%)",
        "hsl(0 none 50%)",
        "HSLA(none 100% 50%)",
        "hwb(none 0% 0%)",
        "hwb(0 none none)",
    ] {
        let expected = parse_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(
            parse_css_color(text),
            Some(CssColor::from(expected)),
            "`{text}`"
        );
    }
    assert_eq!(
        parse_css_color("hwb(none 0% 0%)"),
        Some(CssColor::from(rgb(255, 0, 0)))
    );
    assert_eq!(
        parse_css_color("hsl(0 none 50%)"),
        Some(CssColor::from(rgb(128, 128, 128)))
    );
}

#[test]
fn very_large_components_convert_to_finite_srgb() {
    for text in [
        "lab(50 1e308 0)",
        "lab(50 1e103 0)",
        "lab(50 1e305% 0)",
        "lab(50 0 -1e308)",
        "oklab(0.5 1e103 0)",
        "oklab(0.5 -1e308 1e308)",
        "lch(50 1e110 0)",
        "lch(50 1e308 120)",
        "oklch(0.5 1e308 240)",
        "color(prophoto-rgb 1e308 0 0)",
        "color(rec2020 1e200 1e200 0)",
        "color(a98-rgb 0 0 1e308)",
        "color(display-p3 1e308 0 0)",
        "color(xyz-d50 1e308 -1e308 0)",
        "color(xyz-d65 1e308 1e308 1e308)",
    ] {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        let srgb = color.to_srgb();
        assert!(
            srgb.iter().all(|value| value.is_finite()),
            "`{text}` gave {srgb:?}"
        );
    }
    // Every very large color along one direction clamps to the same sRGB.
    for group in [
        ["lab(50 1e103 0)", "lab(50 1e200 0)", "lab(50 1e308 0)"],
        [
            "oklab(0.5 1e103 0)",
            "oklab(0.5 1e200 0)",
            "oklab(0.5 1e308 0)",
        ],
        ["lch(50 1e110 0)", "lch(50 1e200 0)", "lch(50 1e308 0)"],
    ] {
        let colors = group.map(|text| parse_css_color(text).unwrap().to_color());
        assert!(
            colors.iter().all(|color| *color == colors[0]),
            "{group:?} gave {colors:?}"
        );
    }
    assert_eq!(
        parse_css_color("lab(50 1e308 0)").unwrap().to_color(),
        rgb(255, 0, 255)
    );
}

#[test]
fn huge_srgb_components_clamp_instead_of_turning_black() {
    for (text, expected) in [
        ("color(srgb 2 0 0)", rgb(255, 0, 0)),
        ("color(srgb 1e305 0 0)", rgb(255, 0, 0)),
        ("color(srgb 1e306 0 0)", rgb(255, 0, 0)),
        ("color(srgb 1e308 0 0)", rgb(255, 0, 0)),
        ("color(srgb 1e307 1e307 1e307)", rgb(255, 255, 255)),
        ("color(srgb-linear 1e308 1e308 1e308)", rgb(255, 255, 255)),
        ("color(srgb -1e308 0 0)", rgb(0, 0, 0)),
    ] {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(color.to_color(), expected, "`{text}`");
    }
}

#[test]
fn constructed_colors_with_huge_components_convert_to_finite_srgb() {
    for color in [
        CssColor::new(ColorSpace::Lab, [1e300, 0.0, 0.0], 1.0),
        CssColor::new(ColorSpace::Lab, [-1e300, 1e300, -1e300], 1.0),
        CssColor::new(ColorSpace::Lch, [1e300, 1e300, 30.0], 1.0),
        CssColor::new(ColorSpace::Oklab, [1e120, 0.0, 0.0], 1.0),
        CssColor::new(ColorSpace::Oklch, [1e120, 0.0, 0.0], 1.0),
        CssColor::new(ColorSpace::Oklch, [1e308, 1e308, 90.0], 1.0),
        CssColor::new(ColorSpace::Hsl, [0.0, 1e308, 1e308], 1.0),
        CssColor::new(ColorSpace::Hsl, [1e308, 1e308, -1e308], 1.0),
        CssColor::new(ColorSpace::Hwb, [0.0, 1e308, 1e308], 1.0),
        CssColor::new(ColorSpace::Srgb, [1e308, -1e308, 1e308], 1.0),
    ] {
        let srgb = color.to_srgb();
        assert!(
            srgb.iter().all(|value| value.is_finite()),
            "{color:?} gave {srgb:?}"
        );
    }
    // A huge lightness is far brighter than white, not black.
    assert_eq!(
        CssColor::new(ColorSpace::Oklab, [1e120, 0.0, 0.0], 1.0).to_color(),
        rgb(255, 255, 255)
    );
    assert_eq!(
        CssColor::new(ColorSpace::Lab, [1e300, 0.0, 0.0], 1.0).to_color(),
        rgb(255, 255, 255)
    );
}

#[test]
fn components_and_alpha_are_kept_in_the_source_space() {
    assert_eq!(
        parse_css_color("lch(50 75 0.5turn / 0.5)"),
        Some(CssColor::new(ColorSpace::Lch, [50.0, 75.0, 180.0], 0.5))
    );
    assert_eq!(
        parse_css_color("color(display-p3 1 0 0)"),
        Some(CssColor::new(ColorSpace::DisplayP3, [1.0, 0.0, 0.0], 1.0))
    );
    assert_eq!(ColorSpace::DisplayP3.predefined_name(), Some("display-p3"));
    assert_eq!(ColorSpace::XyzD65.predefined_name(), Some("xyz-d65"));
    assert_eq!(ColorSpace::Xyz.predefined_name(), Some("xyz"));
    assert_eq!(ColorSpace::Oklch.predefined_name(), None);
    // Every angle unit is read into degrees.
    for (text, degrees) in [
        ("oklch(0.5 0.1 90)", 90.0),
        ("oklch(0.5 0.1 90deg)", 90.0),
        ("oklch(0.5 0.1 100grad)", 90.0),
        ("oklch(0.5 0.1 1rad)", 180.0 / std::f64::consts::PI),
        ("oklch(0.5 0.1 0.25turn)", 90.0),
        ("oklch(0.5 0.1 -90)", -90.0),
    ] {
        let hue = parse_css_color(text).map(|color| color.components[2]);
        assert!(
            hue.is_some_and(|hue| (hue - degrees).abs() < 1e-9),
            "`{text}` gave {hue:?}"
        );
    }
}

#[test]
fn lightness_chroma_and_alpha_are_clamped_at_parse_time() {
    let cases = [
        ("lab(-10 0 0)", [0.0, 0.0, 0.0], 1.0),
        ("lab(150 0 0)", [100.0, 0.0, 0.0], 1.0),
        ("lch(50 -5 10)", [50.0, 0.0, 10.0], 1.0),
        ("oklab(1.5 0 0)", [1.0, 0.0, 0.0], 1.0),
        ("oklch(-1 0.1 10 / 2)", [0.0, 0.1, 10.0], 1.0),
        ("hsl(0 150% -5%)", [0.0, 100.0, 0.0], 1.0),
        ("hwb(0 120% 0% / -1)", [0.0, 100.0, 0.0], 0.0),
    ];
    for (text, components, alpha) in cases {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(color.components, components, "`{text}`");
        assert_eq!(color.alpha, alpha, "`{text}`");
    }
    assert_eq!(
        parse_css_color("hwb(0 120% 0% / -1)").map(|color| color.to_css()),
        Some("hwb(0 100% 0% / 0)".to_owned())
    );
}

#[test]
fn the_legacy_srgb_forms_are_unchanged() {
    for text in [
        "red",
        "transparent",
        "#abc",
        "#11223344",
        "rgb(1, 2, 3)",
        "rgba(0,0,255,50%)",
        "rgb(10 20 30 / 50%)",
    ] {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        let legacy = parse_color(text);
        assert_eq!(color.space, ColorSpace::Rgb, "`{text}`");
        assert_eq!(Some(color.to_color()), legacy, "`{text}`");
        assert_eq!(Some(color.to_css()), legacy.map(Color::to_hex), "`{text}`");
        assert_eq!(Some(color), legacy.map(CssColor::from), "`{text}`");
    }
    for (name, color) in named_colors() {
        assert_eq!(
            parse_css_color(name).map(|parsed| parsed.to_color()),
            Some(*color),
            "`{name}`"
        );
    }
    assert_eq!(
        CssColor::from(Color::rgba(255, 0, 0, 0)).to_srgb(),
        [1.0, 0.0, 0.0, 0.0]
    );
}

/// Converts a one-rectangle SVG with the given fill and stroke to the VIM and
/// back, returning the drawing's fill and the canonical SVG text.
fn through_to_svg(fill: &str, stroke: &str) -> (Option<vectory_vim::Paint>, String) {
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="1" height="1" fill="{fill}" stroke="{stroke}"/></svg>"#
    );
    let document = vectory_svg::SvgDocument::parse(&source)
        .unwrap_or_else(|error| panic!("`{fill}` document should parse: {error:?}"));
    let (drawing, losses) = vectory_vim::from_svg(&document)
        .unwrap_or_else(|error| panic!("`{fill}` document should convert: {error:?}"));
    assert!(losses.is_empty(), "`{fill}`: {losses:?}");
    let fill = drawing
        .shapes
        .first()
        .and_then(|shape| shape.style.fill.clone());
    (fill, vectory_vim::to_svg(&drawing).to_string())
}

#[test]
fn every_color_space_round_trips_byte_identically_through_to_svg() {
    let cases = [
        ("color(srgb 0.25 0.5 0.75)", ColorSpace::Srgb),
        ("color(display-p3 1 0.5 0)", ColorSpace::DisplayP3),
        ("color(a98-rgb 0.4 0.7 0.2 / 0.5)", ColorSpace::A98Rgb),
        ("color(prophoto-rgb 0.5 0.4 0.3)", ColorSpace::ProphotoRgb),
        ("color(rec2020 1.25 -0.5 0)", ColorSpace::Rec2020),
        ("color(xyz 0.3 0.4 0.2)", ColorSpace::Xyz),
        ("color(xyz-d50 0.3 0.4 0.2)", ColorSpace::XyzD50),
        ("color(xyz-d65 0.3 0.4 0.2 / 0.25)", ColorSpace::XyzD65),
        ("lab(52.5 40 -20.25)", ColorSpace::Lab),
        ("lch(62.25 40.5 300 / 0.75)", ColorSpace::Lch),
        ("oklab(0.628 0.2249 0.1258)", ColorSpace::Oklab),
        ("oklch(0.7 0.15 250)", ColorSpace::Oklch),
    ];
    for (text, space) in cases {
        let parsed = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_eq!(parsed.space, space, "`{text}`");
        let (fill, svg) = through_to_svg(text, text);
        // The drawing holds the components as written, with no conversion.
        assert_eq!(
            fill,
            Some(vectory_vim::Paint::Css(Box::new(parsed))),
            "`{text}`"
        );
        assert!(
            svg.contains(&format!(r#"fill="{text}""#)),
            "`{text}`: {svg}"
        );
        assert!(
            svg.contains(&format!(r#"stroke="{text}""#)),
            "`{text}`: {svg}"
        );
        // Reading the output back writes the same bytes again.
        let again = vectory_svg::SvgDocument::parse(&svg)
            .ok()
            .and_then(|document| vectory_vim::from_svg(&document).ok())
            .map(|(drawing, _)| vectory_vim::to_svg(&drawing).to_string());
        assert_eq!(again.as_deref(), Some(svg.as_str()), "`{text}`");
    }
}

#[test]
fn srgb_paints_still_emit_as_hex() {
    for (text, hex) in [
        ("red", "#ff0000"),
        ("#0f0", "#00ff00"),
        ("rgb(0, 0, 255)", "#0000ff"),
        ("rgba(0, 0, 255, 0.5)", "#0000ff80"),
        ("hsl(120 100% 25%)", "#008000"),
    ] {
        let (fill, svg) = through_to_svg(text, text);
        assert!(
            matches!(fill, Some(vectory_vim::Paint::Color(_))),
            "`{text}`: {fill:?}"
        );
        assert!(svg.contains(&format!(r#"fill="{hex}""#)), "`{text}`: {svg}");
    }
}

#[test]
fn malformed_css_color_4_input_is_rejected() {
    for text in [
        "hsl(120 100%)",
        "hsl(120, 100% 50%)",
        "hwb(120, 0%, 0%)",
        "lab(50 20)",
        "lab(50 20 30 40)",
        "lab(none 20 30)",
        "lab(nan 0 0)",
        "lab(inf 0 0)",
        "lab(1e999 0 0)",
        "lab (50 0 0)",
        "lab(50 0 0",
        "lab(50 0 0))",
        "lch(50 20 30foo)",
        "oklch(0.5 0.1 90 /)",
        "oklch(0.5 0.1 90 / 0.5 / 0.5)",
        "oklch(0.5 0.1 / 0.5 90)",
        "color(unknown 1 0 0)",
        "color(srgb 1 0)",
        "color(srgb 1 0 0 0)",
        "color(1 0 0)",
        "color(srgb 1% 0 0deg)",
        "var(--brand)",
        "device-cmyk(0 0 0 1)",
    ] {
        assert!(
            parse_css_color(text).is_none(),
            "`{text}` should not parse, but gave {:?}",
            parse_css_color(text)
        );
    }
}

/// The CSS Color 4 conversions from sRGB into each space, built from the
/// inverse matrices the specification's sample code publishes, so the forward
/// conversion under test is checked against independent reference data. The
/// matrix entries are copied digit for digit from the reference.
#[allow(clippy::excessive_precision)]
mod reference {
    use vectory_vim::color::ColorSpace;

    type Matrix = [[f64; 3]; 3];

    fn multiply(matrix: &Matrix, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let rows = *matrix;
        rows.map(|[a, b, c]| a * x + b * y + c * z)
    }

    fn signed(value: f64, curve: impl Fn(f64) -> f64) -> f64 {
        curve(value.abs()).copysign(value)
    }

    fn srgb_to_linear(value: f64) -> f64 {
        signed(value, |m| {
            if m <= 0.04045 {
                m / 12.92
            } else {
                ((m + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    fn srgb_from_linear(value: f64) -> f64 {
        signed(value, |m| {
            if m > 0.0031308 {
                1.055 * m.powf(1.0 / 2.4) - 0.055
            } else {
                12.92 * m
            }
        })
    }

    const SRGB_TO_XYZ: Matrix = [
        [0.41239079926595934, 0.357584339383878, 0.1804807884018343],
        [0.21263900587151027, 0.715168678767756, 0.07219231536073371],
        [0.01933081871559182, 0.11919477979462598, 0.9505321522496607],
    ];
    const D65_TO_D50: Matrix = [
        [
            1.0479297925449969,
            0.022946870601609652,
            -0.05019226628920524,
        ],
        [
            0.02962780877005599,
            0.9904344267538799,
            -0.017073799063418826,
        ],
        [
            -0.009243040646204504,
            0.015055191490298152,
            0.7518742814281371,
        ],
    ];
    const XYZ_TO_P3: Matrix = [
        [2.493496911941425, -0.9313836179191239, -0.40271078445071684],
        [
            -0.8294889695615747,
            1.7626640603183463,
            0.023624685841943577,
        ],
        [
            0.03584583024378447,
            -0.07617238926804182,
            0.9568845240076872,
        ],
    ];
    const XYZ_TO_A98: Matrix = [
        [
            2.0415879038107465,
            -0.5650069742788596,
            -0.34473135077832956,
        ],
        [-0.9692436362808795, 1.8759675015077202, 0.04155505740717557],
        [
            0.013444280632031142,
            -0.11836239223101838,
            1.0151749943912054,
        ],
    ];
    const XYZ_D50_TO_PROPHOTO: Matrix = [
        [
            1.3457868816471583,
            -0.25557208737979464,
            -0.05110186497554526,
        ],
        [-0.5446307051249019, 1.5082477428451468, 0.02052744743642139],
        [0.0, 0.0, 1.2119675456389452],
    ];
    const XYZ_TO_REC2020: Matrix = [
        [1.716651187971268, -0.355670783776392, -0.25336628137366],
        [-0.666684351832489, 1.616481236634939, 0.0157685458139111],
        [0.017639857445311, -0.042770613257809, 0.942103121235474],
    ];
    const XYZ_TO_LMS: Matrix = [
        [0.819022437996703, 0.3619062600528904, -0.1288737815209879],
        [0.0329836539323885, 0.9292868615863434, 0.0361446663506424],
        [0.0481771893596242, 0.2642395317527308, 0.6335478284694309],
    ];
    const LMS_TO_OKLAB: Matrix = [
        [0.210454268309314, 0.7936177747023054, -0.0040720430116193],
        [1.9779985324311684, -2.42859224204858, 0.450593709617411],
        [0.0259040424655478, 0.7827717124575296, -0.8086757549230774],
    ];

    fn xyz_d65(srgb: [f64; 3]) -> [f64; 3] {
        multiply(&SRGB_TO_XYZ, srgb.map(srgb_to_linear))
    }

    fn xyz_d50(srgb: [f64; 3]) -> [f64; 3] {
        multiply(&D65_TO_D50, xyz_d65(srgb))
    }

    fn lab(srgb: [f64; 3]) -> [f64; 3] {
        let white = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];
        let epsilon = 216.0 / 24389.0;
        let kappa = 24389.0 / 27.0;
        let xyz = xyz_d50(srgb);
        let f = [0, 1, 2].map(|i| {
            let value = xyz[i] / white[i];
            if value > epsilon {
                value.cbrt()
            } else {
                (kappa * value + 16.0) / 116.0
            }
        });
        [
            116.0 * f[1] - 16.0,
            500.0 * (f[0] - f[1]),
            200.0 * (f[1] - f[2]),
        ]
    }

    fn oklab(srgb: [f64; 3]) -> [f64; 3] {
        multiply(
            &LMS_TO_OKLAB,
            multiply(&XYZ_TO_LMS, xyz_d65(srgb)).map(f64::cbrt),
        )
    }

    fn polar([lightness, a, b]: [f64; 3]) -> [f64; 3] {
        [
            lightness,
            a.hypot(b),
            b.atan2(a).to_degrees().rem_euclid(360.0),
        ]
    }

    /// The components of an sRGB color in `space`.
    pub fn from_srgb(space: ColorSpace, srgb: [f64; 3]) -> [f64; 3] {
        match space {
            ColorSpace::Srgb => srgb,
            ColorSpace::SrgbLinear => srgb.map(srgb_to_linear),
            ColorSpace::Lab => lab(srgb),
            ColorSpace::Lch => polar(lab(srgb)),
            ColorSpace::Oklab => oklab(srgb),
            ColorSpace::Oklch => polar(oklab(srgb)),
            ColorSpace::DisplayP3 => multiply(&XYZ_TO_P3, xyz_d65(srgb)).map(srgb_from_linear),
            ColorSpace::A98Rgb => {
                multiply(&XYZ_TO_A98, xyz_d65(srgb)).map(|v| signed(v, |m| m.powf(256.0 / 563.0)))
            }
            ColorSpace::ProphotoRgb => multiply(&XYZ_D50_TO_PROPHOTO, xyz_d50(srgb)).map(|v| {
                signed(v, |m| {
                    if m >= 1.0 / 512.0 {
                        m.powf(1.0 / 1.8)
                    } else {
                        16.0 * m
                    }
                })
            }),
            ColorSpace::Rec2020 => {
                multiply(&XYZ_TO_REC2020, xyz_d65(srgb)).map(|v| signed(v, |m| m.powf(1.0 / 2.4)))
            }
            ColorSpace::XyzD50 => xyz_d50(srgb),
            ColorSpace::XyzD65 | ColorSpace::Xyz => xyz_d65(srgb),
            ColorSpace::Rgb | ColorSpace::Hsl | ColorSpace::Hwb => {
                unreachable!("{space:?} is not a reference space")
            }
        }
    }
}

fn assert_close(actual: [f64; 4], expected: [f64; 4], context: &str) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() <= 1e-6,
            "{context}: {actual:?} is not within 1e-6 of {expected:?}"
        );
    }
}

#[test]
fn every_space_converts_to_srgb_within_1e_6_of_the_reference() {
    let spaces = [
        ColorSpace::Srgb,
        ColorSpace::SrgbLinear,
        ColorSpace::Lab,
        ColorSpace::Lch,
        ColorSpace::Oklab,
        ColorSpace::Oklch,
        ColorSpace::DisplayP3,
        ColorSpace::A98Rgb,
        ColorSpace::ProphotoRgb,
        ColorSpace::Rec2020,
        ColorSpace::XyzD50,
        ColorSpace::XyzD65,
        ColorSpace::Xyz,
    ];
    // Ordinary colors, a primary, near-black (the linear segments of the
    // transfer functions), and white.
    let targets = [
        [0.8, 0.3, 0.1],
        [0.2, 0.6, 0.4],
        [1.0, 0.0, 0.0],
        [0.01, 0.02, 0.005],
        [1.0, 1.0, 1.0],
    ];
    for space in spaces {
        for [red, green, blue] in targets {
            let components = reference::from_srgb(space, [red, green, blue]);
            let color = CssColor::new(space, components, 0.5);
            let context = color.to_css();
            assert_close(color.to_srgb(), [red, green, blue, 0.5], &context);
            // The canonical text reads back to the same color. Lightness a
            // rounding error above its maximum is clamped, so compare values.
            let reparsed =
                parse_css_color(&context).unwrap_or_else(|| panic!("`{context}` should parse"));
            assert_eq!(reparsed.space, space, "{context}");
            assert_close(reparsed.to_srgb(), [red, green, blue, 0.5], &context);
        }
    }
}

#[test]
fn fixed_points_convert_to_their_reference_values() {
    let cases = [
        // HSL and HWB, worked by hand from the CSS Color 4 algorithms.
        ("hsl(120 100% 25%)", [0.0, 0.5, 0.0, 1.0]),
        ("hsl(210 40% 60% / 0.5)", [0.44, 0.6, 0.76, 0.5]),
        ("hsl(-150 40% 60%)", [0.44, 0.6, 0.76, 1.0]),
        ("hsl(570 40% 60%)", [0.44, 0.6, 0.76, 1.0]),
        ("hsla(0, 0%, 50%, 1)", [0.5, 0.5, 0.5, 1.0]),
        ("hwb(30 20% 10%)", [0.9, 0.55, 0.2, 1.0]),
        ("hwb(0 60% 60%)", [0.5, 0.5, 0.5, 1.0]),
        ("hwb(240 0% 0%)", [0.0, 0.0, 1.0, 1.0]),
        // The reference whites and black.
        ("lab(100 0 0)", [1.0, 1.0, 1.0, 1.0]),
        ("lch(0 0 0)", [0.0, 0.0, 0.0, 1.0]),
        ("oklab(1 0 0)", [1.0, 1.0, 1.0, 1.0]),
        ("oklch(0 0 0)", [0.0, 0.0, 0.0, 1.0]),
        // sRGB red is the first column of the sRGB to XYZ matrix.
        (
            "color(xyz-d65 0.41239079926595934 0.21263900587151027 0.01933081871559182)",
            [1.0, 0.0, 0.0, 1.0],
        ),
        (
            "color(srgb-linear 0.21404114048223255 1 0)",
            [0.5, 1.0, 0.0, 1.0],
        ),
        ("color(display-p3 1 1 1)", [1.0, 1.0, 1.0, 1.0]),
        ("color(rec2020 0 0 0)", [0.0, 0.0, 0.0, 1.0]),
    ];
    for (text, expected) in cases {
        let color = parse_css_color(text).unwrap_or_else(|| panic!("`{text}` should parse"));
        assert_close(color.to_srgb(), expected, text);
    }
    // A wide-gamut red falls outside sRGB, and the 8-bit form clamps it.
    let p3_red = parse_css_color("color(display-p3 1 0 0)").map(|color| color.to_srgb());
    assert!(
        p3_red.is_some_and(|[red, green, blue, _]| red > 1.0 && green < 0.0 && blue < 0.0),
        "{p3_red:?}"
    );
    assert_eq!(
        parse_css_color("color(display-p3 1 0 0)").map(|color| color.to_color()),
        Some(rgb(255, 0, 0))
    );
    assert_eq!(
        parse_css_color("hsl(120 100% 25% / 0.5)").map(|color| color.to_color()),
        Some(Color::rgba(0, 128, 0, 128))
    );
}
