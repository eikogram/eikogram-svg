# Changelog

## Unreleased

Initial release preparation (workspace version 0.1.0). Real publishing runs
only from a `v*` tag.

- `vectory-svg`: typed SVG model, XML parsing and canonical serialization, path
  and transform grammars, namespace preservation, and coverage counters.
- `vectory-vim`: Vector Image Model, SVG conversion, capability declarations,
  explicit loss ledger, and optional serde support.
- `vectory`: SVG-to-VIM path normalization and canonical VIM-to-SVG entry points.
- `claricle-svg`: the published face of the SVG engine; re-exports the
  `vectory-svg` model at its root and the `vectory-vim` model under `vim`.
- `vectory-wasm`: browser and Node bindings with web and Node npm package builds.
- Panic-free library lint gate and corpus-based qualification tests.
- Crates.io metadata and a release workflow. A manual run with `publish=false`
  (the default) qualifies every target, runs `cargo publish --dry-run` for the
  four Rust packages in one call (`vectory-svg`, `vectory-vim`, `vectory`,
  `claricle-svg`, in dependency order), checks each packaged crate's metadata
  and README, and runs `npm publish --dry-run` for the `vectory-wasm` package.
  Nothing is uploaded in a dry run. A `v*` tag that matches the workspace
  version runs the same steps and then publishes. The WASM crate is built for
  npm; it is not part of the crates.io package selection.
