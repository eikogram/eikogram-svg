# vectory-rs

The Rust engine carrying the SVG model, the eikogram Vector Image Model (VIM),
and the transformers between models. It is the native heart of the eikogram
conversion program, which holds that one model per format, with transformers
strictly between models, makes SVG one serialization among several rather than
the hub of the vector world.

## Crates

### `vectory-svg` — the SVG model

A typed document model, the path-data grammar, the transform grammar, and a
canonical serializer. Structure and geometry only: paint, CSS, and drawing
semantics belong to the VIM.

**Elements.** Seventeen names are typed — `svg`, `g`, `path`, `rect`, `circle`,
`ellipse`, `line`, `polyline`, `polygon`, `defs`, `use`, `symbol`, `style`,
`title`, `desc`, `text`, `tspan` — and every other element is kept as
`Other(name)`, so unknown content survives a parse/serialize cycle. `text` and
`tspan` keep their mixed content as ordered text runs between their child
elements.

Attributes in a foreign namespace, such as editor metadata from Inkscape or
Illustrator, keep their qualified names, values, and namespace bindings through
a parse/serialize cycle. The serializer declares each binding on the element
that needs it. If a foreign namespace uses the reserved `xlink` prefix, the
parser assigns it a different prefix while preserving the namespace URI.

**Geometry attributes** are typed when a document is read: `d`, `points`,
`viewBox`, `transform`, and the length-valued `x`, `y`, `dx`, `dy`, `width`,
`height`, `cx`, `cy`, `r`, `rx`, `ry`, `x1`, `y1`, `x2`, `y2`. `x`, `y`, `dx`,
and `dy` are single lengths on most elements and length lists on `text` and
`tspan`. A malformed value is a parse error naming the attribute and the byte
offset inside it.

**Path data.** The complete SVG 1.1 section 8.3 and SVG 2 section 9.5 grammar:

- all twenty command letters `M/m L/l H/h V/v C/c S/s Q/q T/t A/a Z/z`;
- implicit command repetition, including the rule that a `moveto` followed by
  further coordinate pairs repeats as a `lineto`;
- the compact arc-flag form of the specification's arc note, so `a1 1 0 011 1`
  reads the large-arc flag, the sweep flag, and the start of the end x as single
  characters;
- the exponent grammar, leading dots, trailing dots, and signs packed without
  separators (`M1.5e+1.5e-1`).

Relative commands are resolved to absolute coordinates while parsing. Errors
carry a kind and a byte offset. A `d` that does not begin with a `moveto` is
rejected, matching the specification's note that such data is an error.

**Transform lists.** `matrix`, `translate`, `scale`, `rotate` in its one- and
three-argument forms, `skewX`, and `skewY`, composed left to right into one
affine `Transform` with `multiply`, `apply`, `invert`, bounding-box mapping, and
`map_arc`. `invert` returns `None` for a singular transform; nothing panics.
Angles are accepted with the SVG 2 `deg`, `grad`, and `rad` suffixes and stored
in degrees.

**Serialization is canonical and idempotent.** Attribute order follows the
source, elements are indented two spaces, path data and transform lists are
written in a fixed form, and the root carries the namespace declarations the
document needs. Numbers use Rust's shortest round-trip decimal formatting
(`{}` on `f64`), which never uses exponent notation: a parsed `1e3` is written
as `1000`, and a value survives the trip exactly. Non-finite values and negative
zero are written as `0`, and line feeds, carriage returns, and tabs inside
attribute values are written as character references so that XML whitespace
normalization cannot change them. For any document `d`,
`serialize(parse(serialize(d)))` is byte-identical to `serialize(d)`.

### `vectory-vim` — the Vector Image Model and the transformers

A normalized, format-independent drawing: geometry with every transform already
applied, style with inheritance already resolved, lengths in user units, paint
parsed into values.

**Geometry** covers every shape `vectory-svg` types — `Path`, `Rect` with corner
radii, `Circle`, `Ellipse`, `Line`, `Polyline`, `Polygon` — plus `Group`, so a
document's structure survives. `use` references are resolved by inlining the
referenced element with its offset and inherited style; a circular or
over-deep reference chain is reported rather than followed.

**Transforms are baked, exactly.** An axis-aligned transform is folded into a
primitive's own coordinates, turning a circle into an ellipse only when the two
scales differ. Any other transform produces a path, because a rotated rectangle
is not a rectangle; the conversion is still exact, since an ellipse mapped by an
affine transform is an ellipse. `Transform::map_arc` recovers the new radii and
x-axis rotation from the singular value decomposition of the mapped ellipse, and
flips the sweep flag exactly when the transform reverses orientation. No Bézier
approximation is involved anywhere.

**Style.** `fill`, `stroke`, `stroke-width`, `stroke-linecap`,
`stroke-linejoin`, `fill-rule`, `opacity`, `fill-opacity`, and `stroke-opacity`
resolve into `Style`, with `inherit` taking the parent's value. Paint parses as
`none`, `currentColor`, a `url()` reference, or a color: all 148 CSS named
colors, `transparent`, the `#RGB`, `#RGBA`, `#RRGGBB`, and `#RRGGBBAA` forms,
and `rgb()`/`rgba()` in both the comma-separated and space-separated syntaxes.
Out-of-gamut components are clamped, as CSS requires. Emission writes only the
properties that differ from the parent, so an inherited value stays inherited.

**Lengths.** Percentages resolve against the viewport: `x`, `x1`, `x2`, `width`,
and a rect's `rx` against its width; `y`, `y1`, `y2`, `height`, and a rect's `ry`
against its height; radii and `stroke-width` against the viewport's normalized
diagonal `sqrt((width² + height²)/2)`. Absolute units resolve through the CSS
reference pixel of 96 dots per inch. `em` and `ex` have no fixed size in user
units: they fall back to the attribute's default and are reported as a loss.

**The loss ledger.** `from_svg` returns what it dropped, and the report is
exhaustive for the elements and attributes it walks. One entry per unsupported
element, one per attribute the model does not read (`id`, `class`, `style`,
`stroke-dasharray`, event handlers), one per unreadable style value, one per
paint server that survives only as a reference, one per unresolvable reference or
unit, and one per element that cannot draw. A drawing is therefore never silently
less than its source. Content the converter never reaches — the children of an
unsupported element — is covered by that element's entry.

## Round-trip guarantees

Two invariants hold for every document SVG can model, and both are tested
against every valid fixture:

1. `from_svg(to_svg(from_svg(d)))` equals `from_svg(d)` — the drawing is stable
   across a round trip.
2. The geometry of `to_svg(from_svg(d))` equals the geometry of `d` with its
   transforms applied, within `1e-9` user units. The comparison resolves the
   source document through a reference resolver that shares no code with the
   transformer.

A third holds inside `vectory-svg`: serialization is idempotent, so the same
document always produces the same bytes.

## Installing

From crates.io:

```sh
cargo add vectory          # the transformers between SVG and the VIM
cargo add vectory-svg      # the SVG model alone
cargo add vectory-vim      # the VIM alone (optional feature: serde)
cargo add claricle-svg     # the published face of the SVG engine
```

From npm, for the browser and Node:

```sh
npm install vectory-wasm
```

The Rust crates need Rust 1.88 or newer. `vectory-wasm` is published to npm
only, not to crates.io.

## Stability and semver

From 1.0.0 the crates and the npm package share one version and follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html), and every release is
recorded in [CHANGELOG.md](CHANGELOG.md).

- **Patch** releases fix bugs and change no public API.
- **Minor** releases add to the public API and are backward compatible. They may
  recognize more SVG elements, attributes, and colors, which can turn a former
  loss-ledger entry into a converted value.
- **Major** releases may remove or change public items.

The public API is every documented public item of `vectory`, `vectory-svg`,
`vectory-vim`, and `claricle-svg`, and the exports of the npm package. The
canonical serialization form and the round-trip guarantees above are part of
that promise. Raising the minimum supported Rust version is a minor change and
is noted in the changelog.

## Building

Install a stable Rust toolchain with the `rustfmt` and `clippy` components. From
the repository root, run:

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

The workspace depends on `roxmltree` and `thiserror` only, contains no `unsafe`,
and no library code path panics: `unwrap`, `expect`, `panic`, and `unreachable`
are denied at the crate root. Every public item is documented, and `missing_docs`
is denied.

## Benchmarks and the performance gate

`crates/vectory/benches/pipeline.rs` times four stages, each as one pass over
every fixture in `crates/vectory-svg/tests/fixtures`: `parse`, `serialize`,
`from_svg`, and `to_svg`. Each stage sample is taken between two samples of a
fixed calibration workload. The figure recorded is the median of stage time
divided by calibration time, so that a slower or busier machine does not look
like a regression. Absolute nanoseconds are printed for information only.

```sh
cargo bench -p vectory --bench pipeline                     # compare with benches/baseline.json
cargo bench -p vectory --bench pipeline -- --out FILE       # also write this run's figures
```

A comparison fails when any stage is slower than the baseline by more than the
baseline's `threshold` (`0.25`, so 25%). It is enforced only when the baseline's
`runner` matches the run's `PERF_RUNNER`. Ratios still shift between processor
families, so a baseline from another kind of machine is reported but does not
fail the run.

The `perf` workflow runs on `ubuntu-latest` for every push to `main` and every
pull request, and makes two comparisons:

1. **Against the base commit.** The base is the pull request's base, or the
   previous commit on `main`. The job measures it on the same host, with this
   branch's bench program and fixture corpus (`--corpus`), and then holds the
   head to that measurement. Both runs carry the job's runner name, so this
   comparison is always enforced. Because both sides share one host, the mix
   of processors behind `ubuntu-latest` cannot skew the result.
2. **Against the reference commit.** `benches/baseline.json` names a commit on
   `main` in its `reference` field. The job measures that commit the same way
   and holds the head to it. This catches drift across several changes that
   each stay under the threshold, and it is enforced on the CI runner whatever
   machine wrote the file's figures. If a baseline has no `reference`, the job
   compares with the file's own figures instead, which are enforced only when
   the file's `runner` is `ubuntu-latest`.

The figures in `benches/baseline.json` are the reference commit measured on the
machine named in `runner`. Local runs compare with them directly.

**Refreshing the baseline.** Refresh it after an intended performance change.
The refresh moves the reference to a commit on `main` that already has the
change. On a checkout of that commit, run:

```sh
cargo bench -p vectory --bench pipeline -- --save-baseline --reference "$(git rev-parse HEAD)"
```

Commit the rewritten `benches/baseline.json`. It records your machine as
`runner`, and CI measures the new reference on its own runner. Use a full commit
hash, and keep the reference on `main` so that squash merges do not remove it.
If a later change to the library API stops the bench from compiling against the
reference, move the reference forward. To change the threshold, edit
`threshold` in the same commit.

`--save-baseline` keeps the threshold and reference from the existing file
unless `--reference` gives a new one, and `--out FILE`
writes the same figures to a second file in either mode. Relative paths given to
`--baseline`, `--out`, and `--corpus` are resolved from the repository root.

## Memory gate

`crates/vectory/examples/memory.rs` runs the pipeline (parse, `from_svg`,
`to_svg`, serialize) once per fixture under a counting global allocator and
prints JSON with each fixture's peak heap bytes and allocation count. Both are
deterministic, so no calibration is needed.

```sh
cargo run --release -p vectory --example memory                    # print JSON
cargo run --release -p vectory --example memory -- --check         # compare with benches/memory-baseline.json
cargo run --release -p vectory --example memory -- --save-baseline # refresh the baseline
```

`--check` exits 1 when a fixture's peak bytes or allocation count is more than
the baseline's `threshold` (`0.10`, so 10%) above the baseline. The `memory` job
in the `perf` workflow runs it on every push to `main` and every pull request.
Refresh the baseline after an intended change, in the same commit.

## Fuzzing

The `fuzz/` directory is a separate crate, excluded from the workspace, with
libFuzzer targets for the document pipeline and for the path and transform
grammars. It needs a nightly toolchain:

```sh
cargo install cargo-fuzz
cd fuzz && cargo check        # from the repository root
cargo fuzz run parse_svg
cargo fuzz run parse_path
```

A weekly workflow runs both targets and uploads any crash artifact.

## Part of eikogram

The Ruby libraries of the program live in the eikogram organization, and the
program site is https://www.eikogram.org.
