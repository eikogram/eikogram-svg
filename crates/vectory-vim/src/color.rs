//! CSS color parsing for paint values.
//!
//! The accepted forms are the ones SVG documents use: the 148 CSS named colors,
//! the `transparent` keyword, the `#RGB`, `#RGBA`, `#RRGGBB`, and `#RRGGBBAA`
//! hex forms, and the `rgb()` and `rgba()` functional notations in both their
//! comma-separated and space-separated syntaxes, and the `hsl()`, `hsla()` and
//! `hwb()` notations, which are converted to sRGB. Hues take `deg`, `grad`,
//! `rad` and `turn` units.
//!
//! Out-of-gamut components are clamped, as CSS requires, rather than rejected.
//! Anything else — `color()`, `lab()`, `var()` — parses to `None` from
//! [`parse_color`], so the caller can report it as a loss.
//!
//! # CSS Color 4
//!
//! [`parse_css_color`] reads the CSS Color 4 forms as well: `hsl()`, `hwb()`,
//! `lab()`, `lch()`, `oklab()`, `oklch()`, and `color()` with every predefined
//! color space. The result is a [`CssColor`], which keeps the components and
//! the alpha in the space the source wrote them in, so nothing is lost by
//! reading it, where [`parse_color`] rounds `hsl()` and `hwb()` to 8-bit sRGB.
//! [`CssColor::to_srgb`] converts with the CSS Color 4 reference algorithms,
//! and [`CssColor::to_css`] writes the canonical text back in the source space.

use std::f64::consts::PI;
use std::fmt;

/// An 8-bit sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Color {
    /// Red component.
    pub red: u8,
    /// Green component.
    pub green: u8,
    /// Blue component.
    pub blue: u8,
    /// Alpha component, `255` for an opaque color.
    pub alpha: u8,
}

impl Color {
    /// Black, the initial value of `fill`.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// White.
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Fully transparent black, the value of the `transparent` keyword.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// An opaque color.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 255,
        }
    }

    /// A color with an explicit alpha.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Returns the color with a different alpha.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self {
            red: self.red,
            green: self.green,
            blue: self.blue,
            alpha,
        }
    }

    /// Returns `true` when the color is fully opaque.
    pub const fn is_opaque(self) -> bool {
        self.alpha == 255
    }

    /// The components divided by `255`, in red, green, blue, alpha order.
    pub fn to_unit(self) -> [f64; 4] {
        [
            f64::from(self.red) / 255.0,
            f64::from(self.green) / 255.0,
            f64::from(self.blue) / 255.0,
            f64::from(self.alpha) / 255.0,
        ]
    }

    /// The color as lowercase hex, `#rrggbb` when opaque and `#rrggbbaa`
    /// otherwise.
    pub fn to_hex(self) -> String {
        if self.is_opaque() {
            format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
        } else {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                self.red, self.green, self.blue, self.alpha
            )
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// The 148 CSS named colors, in ASCII order.
///
/// `transparent` is not one of them: CSS defines it as a separate keyword with
/// its own computed value, and it is handled by [`parse_color`] instead.
pub const NAMED_COLORS: [(&str, Color); 148] = [
    ("aliceblue", Color::rgb(0xf0, 0xf8, 0xff)),
    ("antiquewhite", Color::rgb(0xfa, 0xeb, 0xd7)),
    ("aqua", Color::rgb(0x00, 0xff, 0xff)),
    ("aquamarine", Color::rgb(0x7f, 0xff, 0xd4)),
    ("azure", Color::rgb(0xf0, 0xff, 0xff)),
    ("beige", Color::rgb(0xf5, 0xf5, 0xdc)),
    ("bisque", Color::rgb(0xff, 0xe4, 0xc4)),
    ("black", Color::rgb(0x00, 0x00, 0x00)),
    ("blanchedalmond", Color::rgb(0xff, 0xeb, 0xcd)),
    ("blue", Color::rgb(0x00, 0x00, 0xff)),
    ("blueviolet", Color::rgb(0x8a, 0x2b, 0xe2)),
    ("brown", Color::rgb(0xa5, 0x2a, 0x2a)),
    ("burlywood", Color::rgb(0xde, 0xb8, 0x87)),
    ("cadetblue", Color::rgb(0x5f, 0x9e, 0xa0)),
    ("chartreuse", Color::rgb(0x7f, 0xff, 0x00)),
    ("chocolate", Color::rgb(0xd2, 0x69, 0x1e)),
    ("coral", Color::rgb(0xff, 0x7f, 0x50)),
    ("cornflowerblue", Color::rgb(0x64, 0x95, 0xed)),
    ("cornsilk", Color::rgb(0xff, 0xf8, 0xdc)),
    ("crimson", Color::rgb(0xdc, 0x14, 0x3c)),
    ("cyan", Color::rgb(0x00, 0xff, 0xff)),
    ("darkblue", Color::rgb(0x00, 0x00, 0x8b)),
    ("darkcyan", Color::rgb(0x00, 0x8b, 0x8b)),
    ("darkgoldenrod", Color::rgb(0xb8, 0x86, 0x0b)),
    ("darkgray", Color::rgb(0xa9, 0xa9, 0xa9)),
    ("darkgreen", Color::rgb(0x00, 0x64, 0x00)),
    ("darkgrey", Color::rgb(0xa9, 0xa9, 0xa9)),
    ("darkkhaki", Color::rgb(0xbd, 0xb7, 0x6b)),
    ("darkmagenta", Color::rgb(0x8b, 0x00, 0x8b)),
    ("darkolivegreen", Color::rgb(0x55, 0x6b, 0x2f)),
    ("darkorange", Color::rgb(0xff, 0x8c, 0x00)),
    ("darkorchid", Color::rgb(0x99, 0x32, 0xcc)),
    ("darkred", Color::rgb(0x8b, 0x00, 0x00)),
    ("darksalmon", Color::rgb(0xe9, 0x96, 0x7a)),
    ("darkseagreen", Color::rgb(0x8f, 0xbc, 0x8f)),
    ("darkslateblue", Color::rgb(0x48, 0x3d, 0x8b)),
    ("darkslategray", Color::rgb(0x2f, 0x4f, 0x4f)),
    ("darkslategrey", Color::rgb(0x2f, 0x4f, 0x4f)),
    ("darkturquoise", Color::rgb(0x00, 0xce, 0xd1)),
    ("darkviolet", Color::rgb(0x94, 0x00, 0xd3)),
    ("deeppink", Color::rgb(0xff, 0x14, 0x93)),
    ("deepskyblue", Color::rgb(0x00, 0xbf, 0xff)),
    ("dimgray", Color::rgb(0x69, 0x69, 0x69)),
    ("dimgrey", Color::rgb(0x69, 0x69, 0x69)),
    ("dodgerblue", Color::rgb(0x1e, 0x90, 0xff)),
    ("firebrick", Color::rgb(0xb2, 0x22, 0x22)),
    ("floralwhite", Color::rgb(0xff, 0xfa, 0xf0)),
    ("forestgreen", Color::rgb(0x22, 0x8b, 0x22)),
    ("fuchsia", Color::rgb(0xff, 0x00, 0xff)),
    ("gainsboro", Color::rgb(0xdc, 0xdc, 0xdc)),
    ("ghostwhite", Color::rgb(0xf8, 0xf8, 0xff)),
    ("gold", Color::rgb(0xff, 0xd7, 0x00)),
    ("goldenrod", Color::rgb(0xda, 0xa5, 0x20)),
    ("gray", Color::rgb(0x80, 0x80, 0x80)),
    ("green", Color::rgb(0x00, 0x80, 0x00)),
    ("greenyellow", Color::rgb(0xad, 0xff, 0x2f)),
    ("grey", Color::rgb(0x80, 0x80, 0x80)),
    ("honeydew", Color::rgb(0xf0, 0xff, 0xf0)),
    ("hotpink", Color::rgb(0xff, 0x69, 0xb4)),
    ("indianred", Color::rgb(0xcd, 0x5c, 0x5c)),
    ("indigo", Color::rgb(0x4b, 0x00, 0x82)),
    ("ivory", Color::rgb(0xff, 0xff, 0xf0)),
    ("khaki", Color::rgb(0xf0, 0xe6, 0x8c)),
    ("lavender", Color::rgb(0xe6, 0xe6, 0xfa)),
    ("lavenderblush", Color::rgb(0xff, 0xf0, 0xf5)),
    ("lawngreen", Color::rgb(0x7c, 0xfc, 0x00)),
    ("lemonchiffon", Color::rgb(0xff, 0xfa, 0xcd)),
    ("lightblue", Color::rgb(0xad, 0xd8, 0xe6)),
    ("lightcoral", Color::rgb(0xf0, 0x80, 0x80)),
    ("lightcyan", Color::rgb(0xe0, 0xff, 0xff)),
    ("lightgoldenrodyellow", Color::rgb(0xfa, 0xfa, 0xd2)),
    ("lightgray", Color::rgb(0xd3, 0xd3, 0xd3)),
    ("lightgreen", Color::rgb(0x90, 0xee, 0x90)),
    ("lightgrey", Color::rgb(0xd3, 0xd3, 0xd3)),
    ("lightpink", Color::rgb(0xff, 0xb6, 0xc1)),
    ("lightsalmon", Color::rgb(0xff, 0xa0, 0x7a)),
    ("lightseagreen", Color::rgb(0x20, 0xb2, 0xaa)),
    ("lightskyblue", Color::rgb(0x87, 0xce, 0xfa)),
    ("lightslategray", Color::rgb(0x77, 0x88, 0x99)),
    ("lightslategrey", Color::rgb(0x77, 0x88, 0x99)),
    ("lightsteelblue", Color::rgb(0xb0, 0xc4, 0xde)),
    ("lightyellow", Color::rgb(0xff, 0xff, 0xe0)),
    ("lime", Color::rgb(0x00, 0xff, 0x00)),
    ("limegreen", Color::rgb(0x32, 0xcd, 0x32)),
    ("linen", Color::rgb(0xfa, 0xf0, 0xe6)),
    ("magenta", Color::rgb(0xff, 0x00, 0xff)),
    ("maroon", Color::rgb(0x80, 0x00, 0x00)),
    ("mediumaquamarine", Color::rgb(0x66, 0xcd, 0xaa)),
    ("mediumblue", Color::rgb(0x00, 0x00, 0xcd)),
    ("mediumorchid", Color::rgb(0xba, 0x55, 0xd3)),
    ("mediumpurple", Color::rgb(0x93, 0x70, 0xdb)),
    ("mediumseagreen", Color::rgb(0x3c, 0xb3, 0x71)),
    ("mediumslateblue", Color::rgb(0x7b, 0x68, 0xee)),
    ("mediumspringgreen", Color::rgb(0x00, 0xfa, 0x9a)),
    ("mediumturquoise", Color::rgb(0x48, 0xd1, 0xcc)),
    ("mediumvioletred", Color::rgb(0xc7, 0x15, 0x85)),
    ("midnightblue", Color::rgb(0x19, 0x19, 0x70)),
    ("mintcream", Color::rgb(0xf5, 0xff, 0xfa)),
    ("mistyrose", Color::rgb(0xff, 0xe4, 0xe1)),
    ("moccasin", Color::rgb(0xff, 0xe4, 0xb5)),
    ("navajowhite", Color::rgb(0xff, 0xde, 0xad)),
    ("navy", Color::rgb(0x00, 0x00, 0x80)),
    ("oldlace", Color::rgb(0xfd, 0xf5, 0xe6)),
    ("olive", Color::rgb(0x80, 0x80, 0x00)),
    ("olivedrab", Color::rgb(0x6b, 0x8e, 0x23)),
    ("orange", Color::rgb(0xff, 0xa5, 0x00)),
    ("orangered", Color::rgb(0xff, 0x45, 0x00)),
    ("orchid", Color::rgb(0xda, 0x70, 0xd6)),
    ("palegoldenrod", Color::rgb(0xee, 0xe8, 0xaa)),
    ("palegreen", Color::rgb(0x98, 0xfb, 0x98)),
    ("paleturquoise", Color::rgb(0xaf, 0xee, 0xee)),
    ("palevioletred", Color::rgb(0xdb, 0x70, 0x93)),
    ("papayawhip", Color::rgb(0xff, 0xef, 0xd5)),
    ("peachpuff", Color::rgb(0xff, 0xda, 0xb9)),
    ("peru", Color::rgb(0xcd, 0x85, 0x3f)),
    ("pink", Color::rgb(0xff, 0xc0, 0xcb)),
    ("plum", Color::rgb(0xdd, 0xa0, 0xdd)),
    ("powderblue", Color::rgb(0xb0, 0xe0, 0xe6)),
    ("purple", Color::rgb(0x80, 0x00, 0x80)),
    ("rebeccapurple", Color::rgb(0x66, 0x33, 0x99)),
    ("red", Color::rgb(0xff, 0x00, 0x00)),
    ("rosybrown", Color::rgb(0xbc, 0x8f, 0x8f)),
    ("royalblue", Color::rgb(0x41, 0x69, 0xe1)),
    ("saddlebrown", Color::rgb(0x8b, 0x45, 0x13)),
    ("salmon", Color::rgb(0xfa, 0x80, 0x72)),
    ("sandybrown", Color::rgb(0xf4, 0xa4, 0x60)),
    ("seagreen", Color::rgb(0x2e, 0x8b, 0x57)),
    ("seashell", Color::rgb(0xff, 0xf5, 0xee)),
    ("sienna", Color::rgb(0xa0, 0x52, 0x2d)),
    ("silver", Color::rgb(0xc0, 0xc0, 0xc0)),
    ("skyblue", Color::rgb(0x87, 0xce, 0xeb)),
    ("slateblue", Color::rgb(0x6a, 0x5a, 0xcd)),
    ("slategray", Color::rgb(0x70, 0x80, 0x90)),
    ("slategrey", Color::rgb(0x70, 0x80, 0x90)),
    ("snow", Color::rgb(0xff, 0xfa, 0xfa)),
    ("springgreen", Color::rgb(0x00, 0xff, 0x7f)),
    ("steelblue", Color::rgb(0x46, 0x82, 0xb4)),
    ("tan", Color::rgb(0xd2, 0xb4, 0x8c)),
    ("teal", Color::rgb(0x00, 0x80, 0x80)),
    ("thistle", Color::rgb(0xd8, 0xbf, 0xd8)),
    ("tomato", Color::rgb(0xff, 0x63, 0x47)),
    ("turquoise", Color::rgb(0x40, 0xe0, 0xd0)),
    ("violet", Color::rgb(0xee, 0x82, 0xee)),
    ("wheat", Color::rgb(0xf5, 0xde, 0xb3)),
    ("white", Color::rgb(0xff, 0xff, 0xff)),
    ("whitesmoke", Color::rgb(0xf5, 0xf5, 0xf5)),
    ("yellow", Color::rgb(0xff, 0xff, 0x00)),
    ("yellowgreen", Color::rgb(0x9a, 0xcd, 0x32)),
];

/// The named color table, in ASCII order.
pub fn named_colors() -> &'static [(&'static str, Color)] {
    &NAMED_COLORS
}

/// Looks a named color up, ASCII case-insensitively.
pub fn named_color(name: &str) -> Option<Color> {
    let lower = name.to_ascii_lowercase();
    NAMED_COLORS
        .binary_search_by(|(candidate, _)| (*candidate).cmp(lower.as_str()))
        .ok()
        .and_then(|index| NAMED_COLORS.get(index))
        .map(|&(_, color)| color)
}

/// Parses a CSS color.
///
/// Returns `None` for anything this crate does not understand, including
/// `color()`, `lab()`, `var()`, and malformed input.
pub fn parse_color(text: &str) -> Option<Color> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "transparent" {
        return Some(Color::TRANSPARENT);
    }
    if let Some(hex) = lower.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Some(body) = lower.strip_prefix("rgb(") {
        return parse_functional(body);
    }
    if let Some(body) = lower.strip_prefix("rgba(") {
        return parse_functional(body);
    }
    if let Some(body) = lower
        .strip_prefix("hsl(")
        .or_else(|| lower.strip_prefix("hsla("))
    {
        return parse_hsl(body);
    }
    if let Some(body) = lower.strip_prefix("hwb(") {
        return parse_hwb(body);
    }
    named_color(trimmed)
}

/// Splits the body of a color function, without its closing parenthesis, into
/// its three components and its optional alpha.
///
/// Both syntaxes are understood: `a, b, c` and `a, b, c, alpha` with commas,
/// and `a b c` and `a b c / alpha` with spaces. The second element of the
/// result is `true` when the comma syntax was used.
fn split_components(body: &str) -> Option<([&str; 3], Option<&str>, bool)> {
    let inner = body.strip_suffix(')')?.trim();
    if inner.contains(',') {
        let parts = inner.split(',').map(str::trim).collect::<Vec<&str>>();
        return match *parts.as_slice() {
            [first, second, third] => Some(([first, second, third], None, true)),
            [first, second, third, alpha] => Some(([first, second, third], Some(alpha), true)),
            _ => None,
        };
    }
    // A slash may be glued to either neighbour or stand on its own.
    let mut tokens = inner
        .split_whitespace()
        .flat_map(|word| word.split_inclusive('/'))
        .flat_map(|piece| match piece.strip_suffix('/') {
            Some(before) => [before, "/"],
            None => [piece, ""],
        })
        .filter(|piece| !piece.is_empty());
    let first = tokens.next()?;
    let second = tokens.next()?;
    let third = tokens.next()?;
    let alpha = match tokens.next() {
        None => None,
        Some("/") => Some(tokens.next()?),
        Some(_) => return None,
    };
    if tokens.next().is_some() {
        return None;
    }
    Some(([first, second, third], alpha, false))
}

/// Parses the body of an `hsl()` or `hsla()` function.
fn parse_hsl(body: &str) -> Option<Color> {
    let ([hue, saturation, lightness], alpha, legacy) = split_components(body)?;
    let hue = parse_hue(hue)?;
    // The comma syntax only takes percentages; the space syntax also takes
    // plain numbers, read as percentages.
    let saturation = parse_percentage(saturation, !legacy)?.clamp(0.0, 1.0);
    let lightness = parse_percentage(lightness, !legacy)?.clamp(0.0, 1.0);
    let alpha = match alpha {
        Some(alpha) => parse_alpha(alpha)?,
        None => 255,
    };
    let chroma = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f64| {
        let k = (offset + hue / 30.0) % 12.0;
        lightness - chroma * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Some(Color::rgba(
        unit_to_byte(channel(0.0)),
        unit_to_byte(channel(8.0)),
        unit_to_byte(channel(4.0)),
        alpha,
    ))
}

/// Parses the body of an `hwb()` function, which has no comma syntax.
fn parse_hwb(body: &str) -> Option<Color> {
    let ([hue, whiteness, blackness], alpha, legacy) = split_components(body)?;
    if legacy {
        return None;
    }
    let hue = parse_hue(hue)?;
    let whiteness = parse_percentage(whiteness, true)?.clamp(0.0, 1.0);
    let blackness = parse_percentage(blackness, true)?.clamp(0.0, 1.0);
    let alpha = match alpha {
        Some(alpha) => parse_alpha(alpha)?,
        None => 255,
    };
    let total = whiteness + blackness;
    if total >= 1.0 {
        // The color is a gray, and the two amounts are normalized to sum to 1.
        let gray = unit_to_byte(whiteness / total);
        return Some(Color::rgba(gray, gray, gray, alpha));
    }
    let scale = 1.0 - whiteness - blackness;
    let channel = |offset: f64| {
        let k = (offset + hue / 30.0) % 12.0;
        let pure = 0.5 - 0.5 * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        pure * scale + whiteness
    };
    Some(Color::rgba(
        unit_to_byte(channel(0.0)),
        unit_to_byte(channel(8.0)),
        unit_to_byte(channel(4.0)),
        alpha,
    ))
}

/// Parses a hue into degrees in `0..360`.
///
/// A bare number is degrees; `deg`, `grad`, `rad` and `turn` are accepted, and
/// so is the `none` keyword, which is zero.
fn parse_hue(text: &str) -> Option<f64> {
    if text == "none" {
        return Some(0.0);
    }
    let (number, per_turn) = if let Some(number) = text.strip_suffix("deg") {
        (number, 360.0)
    } else if let Some(number) = text.strip_suffix("grad") {
        (number, 400.0)
    } else if let Some(number) = text.strip_suffix("rad") {
        (number, std::f64::consts::TAU)
    } else if let Some(number) = text.strip_suffix("turn") {
        (number, 1.0)
    } else {
        (text, 360.0)
    };
    let value = number.trim().parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    let degrees = (value / per_turn * 360.0).rem_euclid(360.0);
    Some(if degrees.is_finite() { degrees } else { 0.0 })
}

/// Parses a percentage into `0.0..=1.0` scale (unclamped), or, when
/// `allow_number` is set, a plain number read as a percentage. `none` is zero
/// when numbers are allowed.
fn parse_percentage(text: &str, allow_number: bool) -> Option<f64> {
    let value = match text.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f64>().ok()?,
        None if allow_number && text == "none" => 0.0,
        None if allow_number => text.parse::<f64>().ok()?,
        None => return None,
    };
    value.is_finite().then_some(value / 100.0)
}

/// Converts a `0.0..=1.0` component into a byte, clamping out-of-range input.
fn unit_to_byte(value: f64) -> u8 {
    scale_to_byte(value * 255.0)
}

/// Parses the body of a `#` hex color.
///
/// The short forms `#RGB` and `#RGBA` repeat each nibble, so `#0f0` is
/// `#00ff00`; the long forms take two nibbles per component.
fn parse_hex(hex: &str) -> Option<Color> {
    let nibbles = hex
        .chars()
        .map(|character| character.to_digit(16).map(|value| value as u8))
        .collect::<Option<Vec<u8>>>()?;
    let components: Vec<u8> = match nibbles.len() {
        3 | 4 => nibbles.iter().map(|nibble| nibble * 16 + nibble).collect(),
        6 | 8 => nibbles
            .chunks_exact(2)
            .filter_map(|pair| match pair {
                [high, low] => Some(high * 16 + low),
                _ => None,
            })
            .collect(),
        _ => return None,
    };
    Some(Color::rgba(
        *components.first()?,
        *components.get(1)?,
        *components.get(2)?,
        *components.get(3).unwrap_or(&255),
    ))
}

/// Parses the body of an `rgb()` or `rgba()` function, without its closing
/// parenthesis.
fn parse_functional(body: &str) -> Option<Color> {
    let inner = body.strip_suffix(')')?.trim();
    if inner.contains(',') {
        let parts = inner.split(',').map(str::trim).collect::<Vec<&str>>();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let alpha = match parts.get(3) {
            Some(alpha) => parse_alpha(alpha)?,
            None => 255,
        };
        return Some(Color::rgba(
            parse_channel(parts.first()?)?,
            parse_channel(parts.get(1)?)?,
            parse_channel(parts.get(2)?)?,
            alpha,
        ));
    }
    let mut channels = Vec::new();
    let mut alpha = None;
    let mut in_alpha = false;
    for token in inner.split_whitespace() {
        // A slash separates the channels from the alpha, and may be glued to
        // either neighbour or stand on its own.
        let (channel_text, alpha_text) = match token.split_once('/') {
            Some((before, after)) => (before, Some(after)),
            None => (token, None),
        };
        if !channel_text.is_empty() {
            if in_alpha {
                alpha = Some(parse_alpha(channel_text)?);
            } else {
                channels.push(parse_channel(channel_text)?);
            }
        }
        if let Some(alpha_text) = alpha_text {
            in_alpha = true;
            if !alpha_text.is_empty() {
                alpha = Some(parse_alpha(alpha_text)?);
            }
        }
    }
    let &[red, green, blue] = channels.as_slice() else {
        return None;
    };
    Some(Color::rgba(red, green, blue, alpha.unwrap_or(255)))
}

/// Parses one color channel, a number in `0..=255` or a percentage.
fn parse_channel(text: &str) -> Option<u8> {
    let value = if let Some(percent) = text.strip_suffix('%') {
        percent.trim().parse::<f64>().ok()? / 100.0 * 255.0
    } else {
        text.parse::<f64>().ok()?
    };
    Some(scale_to_byte(value))
}

/// Parses an alpha component, a number in `0..=1` or a percentage.
fn parse_alpha(text: &str) -> Option<u8> {
    let value = if let Some(percent) = text.strip_suffix('%') {
        percent.trim().parse::<f64>().ok()? / 100.0
    } else {
        text.parse::<f64>().ok()?
    };
    if !value.is_finite() {
        return None;
    }
    Some(scale_to_byte(value.clamp(0.0, 1.0) * 255.0))
}

/// Rounds a channel value into `0..=255`, clamping out-of-gamut input.
fn scale_to_byte(value: f64) -> u8 {
    if !value.is_finite() {
        return 0;
    }
    value.round().clamp(0.0, 255.0) as u8
}

/// The color space a [`CssColor`] holds its components in.
///
/// The component ranges follow CSS Color 4; the comment on each variant names
/// them in the order they are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ColorSpace {
    /// The legacy sRGB forms: named colors, hex, `rgb()` and `rgba()`. Red,
    /// green and blue in `0..=255`.
    Rgb,
    /// `hsl()`: hue in degrees, saturation and lightness in `0..=100`.
    Hsl,
    /// `hwb()`: hue in degrees, whiteness and blackness in `0..=100`.
    Hwb,
    /// `lab()`: CIE Lab against D50. Lightness in `0..=100`, then a and b.
    Lab,
    /// `lch()`: CIE LCh against D50. Lightness, chroma, hue in degrees.
    Lch,
    /// `oklab()`: lightness in `0..=1`, then a and b.
    Oklab,
    /// `oklch()`: lightness in `0..=1`, chroma, hue in degrees.
    Oklch,
    /// `color(srgb …)`: red, green and blue in `0..=1`.
    Srgb,
    /// `color(srgb-linear …)`: linear-light sRGB in `0..=1`.
    SrgbLinear,
    /// `color(display-p3 …)`: red, green and blue in `0..=1`.
    DisplayP3,
    /// `color(a98-rgb …)`: red, green and blue in `0..=1`.
    A98Rgb,
    /// `color(prophoto-rgb …)`: red, green and blue in `0..=1`.
    ProphotoRgb,
    /// `color(rec2020 …)`: red, green and blue in `0..=1`.
    Rec2020,
    /// `color(xyz-d50 …)`: CIE XYZ against D50.
    XyzD50,
    /// `color(xyz-d65 …)`: CIE XYZ against D65.
    XyzD65,
    /// `color(xyz …)`: CIE XYZ against D65, the same color as [`Self::XyzD65`],
    /// kept apart so it is written back under the name the source used.
    Xyz,
}

/// The `color()` spaces with the name each one is written with.
const PREDEFINED_SPACES: [(&str, ColorSpace); 9] = [
    ("srgb", ColorSpace::Srgb),
    ("srgb-linear", ColorSpace::SrgbLinear),
    ("display-p3", ColorSpace::DisplayP3),
    ("a98-rgb", ColorSpace::A98Rgb),
    ("prophoto-rgb", ColorSpace::ProphotoRgb),
    ("rec2020", ColorSpace::Rec2020),
    ("xyz-d50", ColorSpace::XyzD50),
    ("xyz-d65", ColorSpace::XyzD65),
    ("xyz", ColorSpace::Xyz),
];

impl ColorSpace {
    /// The name of a `color()` space, or `None` for the spaces that have a
    /// function of their own.
    pub fn predefined_name(self) -> Option<&'static str> {
        PREDEFINED_SPACES
            .iter()
            .find(|(_, space)| *space == self)
            .map(|(name, _)| *name)
    }
}

/// A CSS color in the color space its source used.
///
/// Components are stored in the ranges [`ColorSpace`] documents; hues are in
/// degrees, whatever angle unit the source wrote. Alpha is in `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CssColor {
    /// The space the components are in.
    pub space: ColorSpace,
    /// The three components, in the space's order.
    pub components: [f64; 3],
    /// Alpha, `1` for an opaque color.
    pub alpha: f64,
}

impl From<Color> for CssColor {
    fn from(color: Color) -> Self {
        Self {
            space: ColorSpace::Rgb,
            components: [
                f64::from(color.red),
                f64::from(color.green),
                f64::from(color.blue),
            ],
            alpha: f64::from(color.alpha) / 255.0,
        }
    }
}

impl CssColor {
    /// A color with explicit components and alpha.
    pub const fn new(space: ColorSpace, components: [f64; 3], alpha: f64) -> Self {
        Self {
            space,
            components,
            alpha,
        }
    }

    /// The color as gamma-encoded sRGB, in red, green, blue, alpha order.
    ///
    /// The conversion follows the CSS Color 4 sample code. Colors outside the
    /// sRGB gamut give components outside `0..=1`; nothing is clamped or gamut
    /// mapped. For finite components the result is always finite: components
    /// so large that the conversion would overflow are first scaled down
    /// together to a magnitude of `1e100`, which keeps their direction, so
    /// every larger color along it converts to the same sRGB. A hue is never
    /// scaled; in `hsl` and `hwb` the two percentages are scaled together.
    pub fn to_srgb(&self) -> [f64; 4] {
        let components = self.components;
        let [hue, second, third] = components;
        let bounded = bound(components);
        let [red, green, blue] = match self.space {
            ColorSpace::Rgb => components.map(|value| value / 255.0),
            ColorSpace::Srgb => components,
            ColorSpace::Hsl => {
                let [saturation, lightness] = bound([second, third]);
                hsl_to_srgb(hue, saturation / 100.0, lightness / 100.0)
            }
            ColorSpace::Hwb => {
                let [whiteness, blackness] = bound([second, third]);
                hwb_to_srgb(hue, whiteness / 100.0, blackness / 100.0)
            }
            ColorSpace::Lab => xyz_d50_to_srgb(lab_to_xyz_d50(bounded)),
            ColorSpace::Lch => {
                xyz_d50_to_srgb(lab_to_xyz_d50(bound(polar_to_cartesian(components))))
            }
            ColorSpace::Oklab => xyz_d65_to_srgb(oklab_to_xyz_d65(bounded)),
            ColorSpace::Oklch => {
                xyz_d65_to_srgb(oklab_to_xyz_d65(bound(polar_to_cartesian(components))))
            }
            ColorSpace::SrgbLinear => components.map(srgb_encode),
            ColorSpace::DisplayP3 => linear_to_srgb(&P3_TO_XYZ, bounded.map(srgb_decode)),
            ColorSpace::A98Rgb => linear_to_srgb(&A98_TO_XYZ, bounded.map(a98_decode)),
            ColorSpace::ProphotoRgb => {
                xyz_d50_to_srgb(multiply(&PROPHOTO_TO_XYZ, bounded.map(prophoto_decode)))
            }
            ColorSpace::Rec2020 => linear_to_srgb(&REC2020_TO_XYZ, bounded.map(rec2020_decode)),
            ColorSpace::XyzD50 => xyz_d50_to_srgb(bounded),
            ColorSpace::XyzD65 | ColorSpace::Xyz => xyz_d65_to_srgb(bounded),
        };
        [red, green, blue, self.alpha]
    }

    /// The color as an 8-bit sRGB [`Color`], clamping out-of-gamut components.
    pub fn to_color(&self) -> Color {
        // Clamping before scaling keeps a huge component from overflowing to
        // infinity, which `scale_to_byte` would read as zero.
        let [red, green, blue, alpha] = self
            .to_srgb()
            .map(|value| scale_to_byte(value.clamp(0.0, 1.0) * 255.0));
        Color::rgba(red, green, blue, alpha)
    }

    /// The canonical CSS text of the color, in its own space.
    ///
    /// Numbers are written in their shortest exact form, so the text parses
    /// back to the same color. Percentages the source used are written as the
    /// numbers they stand for, hues in degrees without a unit, and the alpha
    /// only when the color is not opaque. The legacy sRGB forms are written as
    /// hex, as [`Color::to_hex`] does.
    pub fn to_css(&self) -> String {
        let [first, second, third] = self.components.map(format_number);
        let body = match self.space {
            ColorSpace::Rgb => return self.to_color().to_hex(),
            ColorSpace::Hsl => format!("hsl({first} {second}% {third}%"),
            ColorSpace::Hwb => format!("hwb({first} {second}% {third}%"),
            ColorSpace::Lab => format!("lab({first} {second} {third}"),
            ColorSpace::Lch => format!("lch({first} {second} {third}"),
            ColorSpace::Oklab => format!("oklab({first} {second} {third}"),
            ColorSpace::Oklch => format!("oklch({first} {second} {third}"),
            predefined => format!(
                "color({} {first} {second} {third}",
                predefined.predefined_name().unwrap_or("srgb")
            ),
        };
        if self.alpha < 1.0 {
            format!("{body} / {})", format_number(self.alpha))
        } else {
            format!("{body})")
        }
    }
}

impl fmt::Display for CssColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_css())
    }
}

/// Parses a CSS color, including the CSS Color 4 forms.
///
/// `hsl()` and `hsla()` (both syntaxes), `hwb()`, `lab()`, `lch()`, `oklab()`,
/// `oklch()`, and `color()` with the predefined spaces parse in the space they
/// name, and only by the rules here: input they reject is rejected, even when
/// [`parse_color`] would read it. The one exception is an `hsl()`, `hsla()` or
/// `hwb()` with a `none` component, which only [`parse_color`] reads: it
/// parses to [`parse_color`]'s color, in [`ColorSpace::Rgb`]. Every other form
/// [`parse_color`] accepts (hex, named colors, `transparent`, `rgb()` and
/// `rgba()`) parses to the same color, in [`ColorSpace::Rgb`] too.
///
/// Lightness is clamped to its range and chroma to zero and above, as CSS
/// requires at parse time; `hsl()` and `hwb()` percentages are clamped to
/// `0..=100`. The `none` keyword in the other functions, `var()`, relative
/// colors and malformed input return `None`, and so does a percentage or angle
/// whose value overflows once scaled.
pub fn parse_css_color(text: &str) -> Option<CssColor> {
    match parse_css_color_4(text) {
        Some(answer) => answer,
        None => parse_color(text).map(CssColor::from),
    }
}

/// Parses the CSS Color 4 functions that keep their source space.
///
/// The outer `None` means the text is not one of those functions; the inner
/// one means it is, and is malformed.
fn parse_css_color_4(text: &str) -> Option<Option<CssColor>> {
    const FUNCTIONS: [&str; 8] = [
        "hsl", "hsla", "hwb", "lab", "oklab", "lch", "oklch", "color",
    ];
    let lower = text.trim().to_ascii_lowercase();
    let (name, rest) = lower.split_once('(')?;
    if !FUNCTIONS.contains(&name) {
        return None;
    }
    let Some(inner) = rest.strip_suffix(')').map(str::trim) else {
        return Some(None);
    };
    let has_none = inner
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '/'))
        .any(|token| token == "none");
    Some(match name {
        // `parse_color` reads `none` in these as zero; the color it gives,
        // in sRGB, is the answer.
        "hsl" | "hsla" | "hwb" if has_none => parse_color(text).map(CssColor::from),
        "hsl" | "hsla" => parse_hue_function(ColorSpace::Hsl, inner),
        "hwb" => parse_hue_function(ColorSpace::Hwb, inner),
        "lab" => parse_lab_function(ColorSpace::Lab, inner, 100.0, 125.0),
        "oklab" => parse_lab_function(ColorSpace::Oklab, inner, 1.0, 0.4),
        "lch" => parse_lch_function(ColorSpace::Lch, inner, 100.0, 150.0),
        "oklch" => parse_lch_function(ColorSpace::Oklch, inner, 1.0, 0.4),
        _ => parse_color_function(inner),
    })
}

/// The components and optional alpha of a function body.
struct Arguments<'a> {
    components: Vec<&'a str>,
    alpha: Option<f64>,
}

/// Splits a space-separated function body into its components and the alpha
/// after the slash.
fn split_modern(inner: &str) -> Option<Arguments<'_>> {
    let mut components = Vec::new();
    let mut alpha_text = None;
    let mut in_alpha = false;
    for token in inner.split_whitespace() {
        let (before, after) = match token.split_once('/') {
            Some((before, after)) => (before, Some(after)),
            None => (token, None),
        };
        for (text, is_alpha) in [(before, in_alpha), (after.unwrap_or(""), true)] {
            if text.is_empty() {
                continue;
            }
            if is_alpha {
                if alpha_text.replace(text).is_some() {
                    return None;
                }
            } else {
                components.push(text);
            }
        }
        if after.is_some() {
            if in_alpha {
                return None;
            }
            in_alpha = true;
        }
    }
    let alpha = match alpha_text {
        Some(text) => Some(parse_unit_alpha(text)?),
        None if in_alpha => return None,
        None => None,
    };
    Some(Arguments { components, alpha })
}

/// Parses the body of `hsl()`, `hsla()` or `hwb()`.
fn parse_hue_function(space: ColorSpace, inner: &str) -> Option<CssColor> {
    let arguments = if space == ColorSpace::Hsl && inner.contains(',') {
        let mut parts = inner.split(',').map(str::trim).collect::<Vec<&str>>();
        let alpha = match parts.len() {
            3 => None,
            4 => Some(parse_unit_alpha(parts.pop()?)?),
            _ => return None,
        };
        Arguments {
            components: parts,
            alpha,
        }
    } else {
        split_modern(inner)?
    };
    let &[hue, second, third] = arguments.components.as_slice() else {
        return None;
    };
    // The comma syntax only takes percentages, as `parse_color` requires.
    let legacy = inner.contains(',');
    if legacy && !(second.ends_with('%') && third.ends_with('%')) {
        return None;
    }
    let percentage = |text: &str| Some(parse_scaled(text, 100.0)?.clamp(0.0, 100.0));
    Some(CssColor::new(
        space,
        [parse_angle(hue)?, percentage(second)?, percentage(third)?],
        arguments.alpha.unwrap_or(1.0),
    ))
}

/// Parses the body of `lab()` or `oklab()`, given what `100%` stands for in
/// the lightness and in the a and b axes.
fn parse_lab_function(
    space: ColorSpace,
    inner: &str,
    lightness_max: f64,
    axis_reference: f64,
) -> Option<CssColor> {
    let arguments = split_modern(inner)?;
    let &[lightness, a, b] = arguments.components.as_slice() else {
        return None;
    };
    Some(CssColor::new(
        space,
        [
            parse_scaled(lightness, lightness_max)?.clamp(0.0, lightness_max),
            parse_scaled(a, axis_reference)?,
            parse_scaled(b, axis_reference)?,
        ],
        arguments.alpha.unwrap_or(1.0),
    ))
}

/// Parses the body of `lch()` or `oklch()`, given what `100%` stands for in
/// the lightness and in the chroma.
fn parse_lch_function(
    space: ColorSpace,
    inner: &str,
    lightness_max: f64,
    chroma_reference: f64,
) -> Option<CssColor> {
    let arguments = split_modern(inner)?;
    let &[lightness, chroma, hue] = arguments.components.as_slice() else {
        return None;
    };
    Some(CssColor::new(
        space,
        [
            parse_scaled(lightness, lightness_max)?.clamp(0.0, lightness_max),
            parse_scaled(chroma, chroma_reference)?.max(0.0),
            parse_angle(hue)?,
        ],
        arguments.alpha.unwrap_or(1.0),
    ))
}

/// Parses the body of `color()`: a predefined space name, then three
/// components where `100%` stands for `1`.
fn parse_color_function(inner: &str) -> Option<CssColor> {
    let arguments = split_modern(inner)?;
    let &[name, red, green, blue] = arguments.components.as_slice() else {
        return None;
    };
    let space = PREDEFINED_SPACES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, space)| *space)?;
    Some(CssColor::new(
        space,
        [
            parse_scaled(red, 1.0)?,
            parse_scaled(green, 1.0)?,
            parse_scaled(blue, 1.0)?,
        ],
        arguments.alpha.unwrap_or(1.0),
    ))
}

/// Parses a finite number.
fn parse_number(text: &str) -> Option<f64> {
    // Rust also reads `inf` and `nan`, which CSS does not.
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// Parses a number, or a percentage of `reference`, rejecting a percentage
/// whose scaled value overflows.
fn parse_scaled(text: &str, reference: f64) -> Option<f64> {
    let Some(percent) = text.strip_suffix('%') else {
        return parse_number(text);
    };
    let value = parse_number(percent)?;
    let scaled = if reference == 100.0 {
        // A percentage of 100 is the number itself; scaling it by 100 and back
        // would not be the identity, and `to_css` writes these with a `%`.
        value
    } else {
        // Multiplying before dividing keeps whole percentages exact: 57% of
        // 125 is 71.25.
        value * reference / 100.0
    };
    Some(scaled).filter(|scaled| scaled.is_finite())
}

/// Parses an alpha, a number or a percentage, clamped into `0..=1`.
fn parse_unit_alpha(text: &str) -> Option<f64> {
    Some(parse_scaled(text, 1.0)?.clamp(0.0, 1.0))
}

/// Parses a hue, a number of degrees or an angle, into degrees as written,
/// without wrapping it into `0..360` as `parse_hue` does.
fn parse_angle(text: &str) -> Option<f64> {
    const UNITS: [(&str, f64); 4] = [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / PI),
        ("turn", 360.0),
    ];
    for (unit, degrees) in UNITS {
        if let Some(number) = text.strip_suffix(unit) {
            // `grad` also ends in `rad`; the number before `rad` must be one.
            if let Some(value) = parse_number(number) {
                // A huge angle overflows to infinity, which has no hue.
                return Some(value * degrees).filter(|hue| hue.is_finite());
            }
        }
    }
    parse_number(text)
}

/// Writes a number in its shortest exact form, with no negative zero.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

// The conversions below follow the CSS Color 4 sample code
// (https://drafts.csswg.org/css-color-4/#color-conversion-code), with the
// matrices it publishes.

/// A row-major 3×3 matrix.
type Matrix = [[f64; 3]; 3];

/// Multiplies a column vector by a matrix.
fn multiply(matrix: &Matrix, vector: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = vector;
    let rows = *matrix;
    rows.map(|[a, b, c]| a * x + b * y + c * z)
}

/// The D50 reference white, from its four-digit chromaticity.
const D50: [f64; 3] = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];

// The matrix entries are copied digit for digit from the reference, so they
// can be compared with it; several carry more digits than an f64 keeps.

/// Bradford chromatic adaptation from D50 to D65.
#[allow(clippy::excessive_precision)]
const D50_TO_D65: Matrix = [
    [0.955473421488075, -0.02309845494876471, 0.06325924320057072],
    [
        -0.0283697093338637,
        1.0099953980813041,
        0.021041441191917323,
    ],
    [
        0.012314014864481998,
        -0.020507649298898964,
        1.330365926242124,
    ],
];

/// CIE XYZ (D65) to linear-light sRGB.
#[allow(clippy::excessive_precision)]
const XYZ_TO_LINEAR_SRGB: Matrix = [
    [3.2409699419045226, -1.537383177570094, -0.4986107602930034],
    [-0.9692436362808796, 1.8759675015077202, 0.04155505740717559],
    [
        0.05563007969699366,
        -0.20397695888897652,
        1.0569715142428786,
    ],
];

/// Linear-light Display P3 to CIE XYZ (D65).
#[allow(clippy::excessive_precision)]
const P3_TO_XYZ: Matrix = [
    [0.4865709486482162, 0.26566769316909306, 0.1982172852343625],
    [0.2289745640697488, 0.6917385218365064, 0.079286914093745],
    [0.0, 0.04511338185890264, 1.043944368900976],
];

/// Linear-light A98 RGB to CIE XYZ (D65).
#[allow(clippy::excessive_precision)]
const A98_TO_XYZ: Matrix = [
    [0.5766690429101305, 0.1855582379065463, 0.1882286462349947],
    [0.29734497525053605, 0.6273635662554661, 0.07529145849399788],
    [0.02703136138641234, 0.07068885253582723, 0.9913375368376388],
];

/// Linear-light ProPhoto RGB to CIE XYZ (D50).
#[allow(clippy::excessive_precision)]
const PROPHOTO_TO_XYZ: Matrix = [
    [0.7977666449006423, 0.13518129740053308, 0.0313477341283922],
    [0.2880748288194013, 0.711835234241873, 0.00008993693872564],
    [0.0, 0.0, 0.8251046025104602],
];

/// Linear-light Rec. 2020 to CIE XYZ (D65).
#[allow(clippy::excessive_precision)]
const REC2020_TO_XYZ: Matrix = [
    [0.6369580483012914, 0.14461690358620832, 0.1688809751641721],
    [0.2627002120112671, 0.6779980715188708, 0.05930171646986196],
    [0.0, 0.028072693049087428, 1.060985057710791],
];

/// Oklab to non-linear LMS.
#[allow(clippy::excessive_precision)]
const OKLAB_TO_LMS: Matrix = [
    [1.0, 0.3963377773761749, 0.2158037573099136],
    [1.0, -0.1055613458156586, -0.0638541728258133],
    [1.0, -0.0894841775298119, -1.2914855480194092],
];

/// Linear LMS to CIE XYZ (D65).
#[allow(clippy::excessive_precision)]
const LMS_TO_XYZ: Matrix = [
    [1.2268798758459243, -0.5578149944602171, 0.2813910456659647],
    [-0.0405757452148008, 1.112286803280317, -0.0717110580655164],
    [-0.0763729366746601, -0.4214933324022432, 1.5869240198367816],
];

/// CIE XYZ (D65) to gamma-encoded sRGB.
fn xyz_d65_to_srgb(xyz: [f64; 3]) -> [f64; 3] {
    multiply(&XYZ_TO_LINEAR_SRGB, xyz).map(srgb_encode)
}

/// Linear-light RGB in a D65 space to gamma-encoded sRGB, through the space's
/// matrix to CIE XYZ.
fn linear_to_srgb(to_xyz: &Matrix, linear: [f64; 3]) -> [f64; 3] {
    xyz_d65_to_srgb(multiply(to_xyz, linear))
}

/// CIE XYZ (D50) to gamma-encoded sRGB.
fn xyz_d50_to_srgb(xyz: [f64; 3]) -> [f64; 3] {
    xyz_d65_to_srgb(multiply(&D50_TO_D65, xyz))
}

/// Applies a transfer function to the magnitude, keeping the sign, so
/// extended-range components stay meaningful.
fn signed(value: f64, curve: impl Fn(f64) -> f64) -> f64 {
    curve(value.abs()).copysign(value)
}

/// The sRGB (and Display P3) transfer function, encoded to linear.
fn srgb_decode(value: f64) -> f64 {
    signed(value, |magnitude| {
        if magnitude <= 0.04045 {
            magnitude / 12.92
        } else {
            ((magnitude + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// The sRGB transfer function, linear to encoded.
fn srgb_encode(value: f64) -> f64 {
    signed(value, |magnitude| {
        if magnitude > 0.0031308 {
            1.055 * magnitude.powf(1.0 / 2.4) - 0.055
        } else {
            12.92 * magnitude
        }
    })
}

/// The A98 RGB transfer function, encoded to linear.
fn a98_decode(value: f64) -> f64 {
    signed(value, |magnitude| magnitude.powf(563.0 / 256.0))
}

/// The ProPhoto RGB transfer function, encoded to linear.
fn prophoto_decode(value: f64) -> f64 {
    signed(value, |magnitude| {
        if magnitude <= 16.0 / 512.0 {
            magnitude / 16.0
        } else {
            magnitude.powf(1.8)
        }
    })
}

/// The Rec. 2020 transfer function, encoded to linear: the BT.1886 reference
/// EOTF, a pure 2.4 gamma, as CSS Color 4 now defines it.
fn rec2020_decode(value: f64) -> f64 {
    signed(value, |magnitude| magnitude.powf(2.4))
}

/// CIE Lab to CIE XYZ, both against D50.
fn lab_to_xyz_d50(lab: [f64; 3]) -> [f64; 3] {
    const KAPPA: f64 = 24389.0 / 27.0;
    const EPSILON: f64 = 216.0 / 24389.0;
    let [lightness, a, b] = lab;
    let f1 = (lightness + 16.0) / 116.0;
    let f0 = a / 500.0 + f1;
    let f2 = f1 - b / 200.0;
    let from_f = |f: f64| {
        let cube = f.powi(3);
        if cube > EPSILON {
            cube
        } else {
            (116.0 * f - 16.0) / KAPPA
        }
    };
    let y = if lightness > KAPPA * EPSILON {
        f1.powi(3)
    } else {
        lightness / KAPPA
    };
    let [white_x, white_y, white_z] = D50;
    [from_f(f0) * white_x, y * white_y, from_f(f2) * white_z]
}

/// Oklab to CIE XYZ against D65.
fn oklab_to_xyz_d65(oklab: [f64; 3]) -> [f64; 3] {
    multiply(
        &LMS_TO_XYZ,
        multiply(&OKLAB_TO_LMS, oklab).map(|value| value.powi(3)),
    )
}

/// The largest component magnitude the conversions take: cubed, raised to a
/// transfer function's power and passed through the matrices, it stays finite.
const COMPONENT_LIMIT: f64 = 1e100;

/// Scales the values together so the largest magnitude is at most
/// [`COMPONENT_LIMIT`], keeping their ratios.
fn bound<const N: usize>(values: [f64; N]) -> [f64; N] {
    let largest = values
        .iter()
        .fold(0.0_f64, |largest, value| largest.max(value.abs()));
    if largest > COMPONENT_LIMIT {
        values.map(|value| value / largest * COMPONENT_LIMIT)
    } else {
        values
    }
}

/// A lightness, chroma, hue triple to lightness, a, b.
fn polar_to_cartesian(lch: [f64; 3]) -> [f64; 3] {
    let [lightness, chroma, hue] = lch;
    let radians = hue.to_radians();
    [lightness, chroma * radians.cos(), chroma * radians.sin()]
}

/// HSL to gamma-encoded sRGB, with saturation and lightness in `0..=1`.
fn hsl_to_srgb(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
    let hue = hue.rem_euclid(360.0);
    let amount = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|offset: f64| {
        let k = (offset + hue / 30.0).rem_euclid(12.0);
        lightness - amount * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

/// HWB to gamma-encoded sRGB, with whiteness and blackness in `0..=1`.
fn hwb_to_srgb(hue: f64, whiteness: f64, blackness: f64) -> [f64; 3] {
    let total = whiteness + blackness;
    if total >= 1.0 {
        let gray = whiteness / total;
        return [gray; 3];
    }
    hsl_to_srgb(hue, 1.0, 0.5).map(|value| value * (1.0 - total) + whiteness)
}
