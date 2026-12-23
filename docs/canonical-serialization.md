# Canonical SVG from VIM

Use `vectory::vim_to_svg(&drawing)` for an SVG document and
`vectory::to_svg_string(&drawing)` for UTF-8 XML. The latter builds the same
document and writes it with `vectory_svg::serialize::serialize`. A Ruby writer
can use the following rules and the checked-in example to match those bytes.

## Element and attribute order

Preserve child order and attribute insertion order. A parsed SVG retains its
source attribute order. For a drawing, the converter supplies that order.

1. Write the root namespace declarations, then `width`, `height` and, when
   present, `viewBox`. Emit `title` and `desc` metadata in drawing order before
   the shapes.
2. Resolve shape transforms into geometry. Emit geometry attributes first.
   Paths use `d`, rectangles use `x y width height` followed by `rx ry` when
   both radii are positive, circles use `cx cy r`, ellipses use `cx cy rx ry`,
   lines use `x1 y1 x2 y2`, and polylines and polygons use `points`.
   Groups contain their children in drawing order.
3. Emit only style differences from the parent, starting with the default
   style at the root. Use this order for properties that are present:
   `fill`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`,
   `opacity`, `fill-opacity`, `stroke-opacity`, `fill-rule`. Emit colors as
   lowercase `#rrggbb`, appending two alpha digits for non-opaque colors.

## Text

A text shape is a `text` element whose children are one `tspan` per run, in
run order. Every run is a `tspan`, even when there is only one, so that each
keeps its own position. Characters are the `tspan`'s content, written
immediately after its opening tag and escaped as described under XML bytes.
A run with no characters closes with `/>`.

The `text` element carries, in this order: `transform`, then the style
differences from its parent as above. A `transform` is written only when it is
not the identity, and then always as a single `matrix(a,b,c,d,e,f)`. A pure
translation is never written: it is folded into the runs' positions.

Each `tspan` carries, in this order:

1. `x` and `y`, only when the run has an absolute position.
2. `dx` and `dy`, only when not zero.
3. The font properties that differ from the initial values, in the order
   `font-family`, `font-size`, `font-weight`, `font-style`, `text-anchor`.
   The initial values are no family, `16`, `400`, `normal` and `start`.
   `font-weight` is always numeric (`bold` becomes `700`).
4. The style differences from the `text` element, in the order given above.

White space in content is collapsed to single spaces and leading and trailing
space is dropped before emission, so the output never depends on how the
source was indented.

## Values

Use the shortest decimal that reads back to the same binary64 value, expanded
without exponent notation. Write both zeros and non-finite values as `0`.
For example, `1e3` becomes `1000` and `.50` becomes `0.5`. Append length units
directly. These rules apply to typed values. Raw attribute text stays intact
apart from XML escaping.

Separate absolute path commands and their arguments with single spaces
(`M 0 0 L 10 5 Z`). Arc flags are `0` or `1`. Separate the four `viewBox`
numbers with spaces. Separate points with spaces and join each pair with a
comma (`0,1 2,3`). When writing an SVG document with transform operations,
separate operations with spaces and arguments with commas
(`translate(10,20) scale(2)`). Angles are in degrees without a suffix.
Omit a zero second translation and a repeated second scale factor.

## XML bytes

Start with `<?xml version="1.0" encoding="UTF-8"?>` and LF, without a BOM.
Indent two spaces per level. Use one space before each double-quoted
attribute and no spaces around `=`. Close an empty element with `/>`.
Write text immediately after the opening tag, before any children. A
text-only element closes inline. Start children on the next line and align
the closing tag with the opening tag. End every element with LF, including
the root.

Declare `xmlns="http://www.w3.org/2000/svg"` on the root. Follow it with
`xmlns:xlink="http://www.w3.org/1999/xlink"` only if any attribute uses
`xlink:`. Write foreign namespace bindings on the element that uses them,
before ordinary attributes.

Escape `&`, `<` and `>` as `&amp;`, `&lt;` and `&gt;`. Write carriage returns
as `&#13;`. In attributes also escape double quotes as `&quot;`, line feeds
as `&#10;` and tabs as `&#9;`.

## Checking compatibility

The [presentation golden](../crates/vectory/tests/fixtures/canonical/presentation.svg)
comes from passing the [source fixture](../crates/vectory-svg/tests/fixtures/presentation.svg)
through `svg_to_vim` and `to_svg_string`. Compare the full bytes including
the final LF. Regenerate from the repository root with

```sh
env UPDATE_CANONICAL_SVG=1 cargo test -p vectory --test vim_to_svg canonical_presentation -- --exact
```

The [text golden](../crates/vectory/tests/fixtures/canonical/text.svg) comes
from the [text source](../crates/vectory/tests/fixtures/text.svg) the same way
and covers every rule under Text: escaping, font properties, inherited and
overridden paint, `dx`/`dy`, a group's style, a rotation and a translation.
Regenerate it with

```sh
env UPDATE_CANONICAL_SVG=1 cargo test -p vectory --test vim_to_svg canonical_text -- --exact
```

For example, the text source's last two elements

```xml
<text x="100" y="100" transform="rotate(30 100 100)">rotated</text>
<text transform="translate(5,5)" x="1" y="2">shifted</text>
```

are written as

```xml
<text transform="matrix(0.8660254037844387,0.49999999999999994,-0.49999999999999994,0.8660254037844387,63.397459621556116,-36.60254037844388)"><tspan x="100" y="100">rotated</tspan></text>
<text><tspan x="6" y="7">shifted</tspan></text>
```

Run `cargo test -p vectory --test vim_to_svg` to check the goldens and verify
that reparsing and serializing every convertible fixture's output, and the text
fixture's, preserves the bytes and converting it back preserves the drawing.
