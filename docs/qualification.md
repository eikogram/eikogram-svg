# Qualification report

Each release is qualified on five platforms. The `qualify` workflow
(`.github/workflows/qualify.yml`) is called once by the `release` workflow
(`.github/workflows/release.yml`) on every `v*` tag, and can be run by hand
(`workflow_dispatch`). On each platform it runs:

1. `cargo test --workspace` (the pass, fail and ignored counts come from the
   `test result:` lines of that log),
2. the receipts example (`cargo run -p vectory-vim --example receipts`),
3. the memory gate (`cargo run --release -p vectory --example memory -- --check`),
4. the perf gate (`cargo bench -p vectory --bench pipeline`), and
5. the Node package build and smoke test.

Each platform writes `qualification-<target>.json`. The `merge` job combines
them into `qualification.json` and uploads it as a workflow artifact. On a tag,
the `github-release` job of `release.yml` attaches `qualification*.json` to the
GitHub release. It runs with `if: always()`, so the report is attached even when
a platform failed (the crates and npm jobs are then skipped), and a failure is
visible.

The perf gate only judges a run when the runner label recorded in
`benches/baseline.json` (`runner`) equals the label of the runner (`os`). At the
time of writing the committed baseline comes from a local Mac
(`macos-arm64-local`), which is not a CI label, so no platform is enforced.
Where that happens `perf_ok` means "the benchmark ran" and `perf_enforced` is
`false`. Read `perf_ok` as a threshold result only when `perf_enforced` is `true`.

## `qualification.json`

| Field | Type | Meaning |
| --- | --- | --- |
| `ref` | string | Tag (or branch) the run was started from, for example `v0.2.0`. |
| `commit` | string | Full SHA that was qualified. |
| `targets` | array | One record per platform, sorted by `target`. |
| `totals.passed` | integer | Sum of `passed` over all targets. |
| `totals.failed` | integer | Sum of `failed` over all targets. |
| `totals.targets` | integer | Number of records in `targets`. |
| `missing_targets` | array of strings | Expected targets (the five ids below) that have no record, for example because a runner was cancelled. |
| `ok` | boolean | `true` only when `missing_targets` is empty and every target's `ok` is `true`. |

## Target record (`qualification-<target>.json`)

| Field | Type | Meaning |
| --- | --- | --- |
| `target` | string | Platform id: `linux-x64`, `linux-arm64`, `macos-arm64`, `macos-x64` or `windows-x64`. Unique in a report. |
| `os` | string | GitHub runner label used, for example `ubuntu-24.04-arm`. |
| `toolchain` | string | Output of `rustc --version`, or `unknown`. |
| `rust_host` | string | Host triple from `rustc -vV`, or `unknown`. Written by the script but not checked on merge. |
| `passed` | integer | Tests that passed, summed over every test binary. |
| `failed` | integer | Tests that failed. |
| `ignored` | integer | Tests that were ignored. |
| `receipt_sha256` | string | SHA-256 of the receipts file from this platform; empty when the receipts step failed. |
| `ref` | string | As above. All records in one report must agree. |
| `commit` | string | As above. All records in one report must agree. |
| `tests_ok` | boolean | The test command succeeded, `failed` is 0 and `passed` is above 0. |
| `receipts_ok` | boolean | The receipts example succeeded and produced a digest. |
| `memory_ok` | boolean | The memory gate found every fixture within its threshold. |
| `perf_ok` | boolean | The perf gate step succeeded (see the note above). |
| `perf_enforced` | boolean | The baseline's runner label equals `os`, so `perf_ok` is a threshold result. Does not affect `ok`. |
| `node_smoke_ok` | boolean | The Node package built and the smoke test passed. |
| `ok` | boolean | `tests_ok`, `receipts_ok`, `memory_ok`, `perf_ok` and `node_smoke_ok` are all `true`. |

`scripts/merge-qualification.py merge` rejects a record with a missing or
mistyped required field (every field above except `rust_host`), duplicate
targets, records with different `ref` or `commit`, and an empty list. A report
with fewer than the five expected targets is written with `ok: false`.
