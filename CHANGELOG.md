# Changelog

All notable changes to this workspace are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crates follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) from 1.0.0 on. All
crates and the npm package share one version.

## [1.0.0]

First stable release. The public API of the crates listed in the README's
stability section is covered by semver from this version.

### Added

- **`vectory-svg`**: the SVG model, the full SVG 1.1 and SVG 2 path-data grammar,
  the transform grammar and algebra, and a canonical, idempotent serializer.
  Unknown namespaced attributes and their namespace bindings survive a
  parse/serialize cycle. `text` and `tspan` are typed and keep their mixed
  content as ordered text runs. `hsl()`, `hsla()` and `hwb()` colors parse.
- **`vectory-vim`**: the Vector Image Model, with baked transforms, resolved
  style inheritance, `use` inlining, percentage and unit resolution, and a
  loss ledger reporting everything a conversion drops. A text model and SVG
  text import. A color-space model with CSS Color 4 parsing; non-sRGB colors
  are carried through the transformers (`Paint::Css`, `CssColor`,
  `ColorSpace`, `parse_css_color`). Optional `serde` support.
- **`vectory`**: the SVG to VIM and VIM to SVG transformers, capability
  declarations for both models (including text semantics and non-sRGB color),
  and reporting of the differences between them. Round-trip guarantees are
  tested against every valid fixture.
- **`claricle-svg`**: the published face of the SVG engine over `vectory-svg`
  and the VIM.
- **`vectory-wasm`**: browser and Node bindings, published to npm as one
  package with web and Node builds.
- Measured SVG coverage counters, emitted as JSON.
- Conformance to the shared vectory-testsuite corpus: the oracle manifest gates
  every fixture.
- Corpus-seeded fuzz targets with a weekly workflow.
- A performance regression gate and a memory regression gate (peak heap and
  allocation counts per fixture), both enforced in CI.
- A per-release OS and architecture qualification report.
- A release workflow that publishes the crates to crates.io and the package to
  npm on a `v*` tag, with a dry-run mode. The dry run also opens each packaged
  crate and checks its crates.io metadata and README.
- crates.io-ready manifests, a package dry-run in CI, and an MSRV job for
  Rust 1.82.
- A panic-free lint gate for library crates: `unwrap`, `expect`, `panic` and
  `unreachable` are denied.

### Changed

- Relicensed under BSD 3-Clause.
- Repository URLs point at the eikogram organization.
- The CI matrix covers five platform and architecture targets.

### Fixed

- Rotation determinants are compared with a tolerance, because 1 ulp differs
  across platforms.
- Preserve non-rendering rectangles during path conversion.
- `CssColor::to_srgb` always returns finite values, including for very large
  `color()`, HSL and HWB components.
