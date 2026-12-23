//! The performance gate's decisions: when a measurement fails against a
//! baseline, and that the CI job compares against a baseline measured on its
//! own runner, so the gate is enforced there.

#[allow(dead_code)]
#[path = "../benches/gate.rs"]
mod gate;

use gate::{judge, parse_baseline, same_checkout, to_json, Baseline, Measurement, Verdict, STAGES};

/// The base, reference and head checkouts must each build their own bench
/// binary. A shared CARGO_TARGET_DIR let Cargo reuse the reference tree's
/// binary for the head, which then timed the reference library and looked
/// for its files under the reference tree (perf job failure on #28).
#[test]
fn the_ci_job_builds_each_checkout_in_its_own_target_dir() {
    let workflow = include_str!("../../../.github/workflows/perf.yml");
    assert!(
        !workflow.contains("CARGO_TARGET_DIR: ${{ github.workspace }}/target"),
        "a job-wide target dir is shared by every checkout"
    );
}

#[test]
fn a_bench_binary_built_from_another_checkout_is_refused() {
    let compiled = "/work/_temp/reference/crates/vectory";
    let running = "/work/repo/crates/vectory";
    let error = same_checkout(compiled, Some(running)).expect_err("another checkout");
    assert!(error.contains(compiled) && error.contains(running));
    assert_eq!(same_checkout(running, Some(running)), Ok(()));
    // Run outside Cargo, there is nothing to compare with.
    assert_eq!(same_checkout(running, None), Ok(()));
}

fn measurement(ratios: [f64; 4]) -> Vec<Measurement> {
    STAGES
        .into_iter()
        .zip(ratios)
        .map(|(stage, ratio)| Measurement {
            stage,
            ratio,
            nanos_per_pass: 1000.0,
        })
        .collect()
}

fn baseline(runner: &str) -> Baseline {
    Baseline {
        threshold: 0.25,
        runner: runner.to_owned(),
        reference: None,
        ratios: STAGES.into_iter().zip([0.28, 0.27, 0.13, 0.05]).collect(),
    }
}

#[test]
fn a_slowed_stage_on_the_baseline_runner_fails_the_gate() {
    // parse 50% slower, the rest unchanged.
    let slowed = measurement([0.42, 0.27, 0.13, 0.05]);
    let (verdict, lines) = judge(&slowed, &baseline("ubuntu-latest"), "ubuntu-latest");
    assert_eq!(verdict, Verdict::Regressed);
    assert!(lines
        .iter()
        .any(|l| l.starts_with("parse") && l.ends_with("REGRESSED")));
}

#[test]
fn a_slowdown_within_the_threshold_passes() {
    let noisy = measurement([0.33, 0.25, 0.15, 0.06]);
    let (verdict, _) = judge(&noisy, &baseline("ubuntu-latest"), "ubuntu-latest");
    assert_eq!(verdict, Verdict::Pass);
}

#[test]
fn a_baseline_from_another_runner_type_is_reported_but_not_enforced() {
    let slowed = measurement([0.42, 0.27, 0.13, 0.05]);
    let (verdict, lines) = judge(&slowed, &baseline("macos-arm64-local"), "ubuntu-latest");
    assert_eq!(verdict, Verdict::NotEnforced);
    assert!(lines.iter().any(|l| l.contains("REGRESSED")));
}

#[test]
fn a_written_measurement_reads_back_as_a_baseline() {
    let figures = measurement([0.285691, 0.276085, 0.132271, 0.053302]);
    let read = parse_baseline(&to_json(&figures, "ubuntu-latest", 0.3, None)).expect("baseline");
    assert_eq!(read.runner, "ubuntu-latest");
    assert_eq!(read.threshold, 0.3);
    let ratios: Vec<f64> = read.ratios.iter().map(|(_, r)| *r).collect();
    assert_eq!(ratios, vec![0.285691, 0.276085, 0.132271, 0.053302]);
}

#[test]
fn a_baseline_missing_a_stage_is_an_error() {
    let text = r#"{ "runner": "x", "threshold": 0.25, "ratios": { "parse": 1, "serialize": 1, "from_svg": 1 } }"#;
    assert_eq!(
        parse_baseline(text),
        Err("no numeric \"to_svg\"".to_owned())
    );
}

#[test]
fn the_committed_baseline_is_readable() {
    let text = include_str!("../../../benches/baseline.json");
    let read = parse_baseline(text).expect("benches/baseline.json");
    assert!(read.threshold > 0.0);
    assert!(read.ratios.iter().all(|(_, r)| *r > 0.0));
}

/// The committed baseline cannot be measured on the CI runner from a
/// developer machine, so the job also measures the base commit on its own
/// host and holds the head to that. Both runs carry the job's PERF_RUNNER, so
/// the comparison is the enforced kind.
#[test]
fn the_ci_job_enforces_against_a_base_measured_on_its_own_runner() {
    let workflow = include_str!("../../../.github/workflows/perf.yml");
    assert!(workflow.contains("PERF_RUNNER: ubuntu-latest"));
    assert!(workflow.contains("--save-baseline --baseline \"$GITHUB_WORKSPACE/perf-base.json\""));
    assert!(workflow.contains("--baseline perf-base.json"));
    let base = baseline("ubuntu-latest");
    let slowed = measurement([0.42, 0.27, 0.13, 0.05]);
    assert_eq!(judge(&slowed, &base, "ubuntu-latest").0, Verdict::Regressed);
}

/// The qualification job runs on every OS/arch, so it measures the reference
/// commit on its own runner too, and records the gate as enforced.
#[test]
fn the_qualify_job_measures_the_reference_commit_on_each_runner() {
    let workflow = include_str!("../../../.github/workflows/qualify.yml");
    assert!(workflow.contains("PERF_RUNNER: ${{ matrix.os }}"));
    assert!(workflow.contains("fetch-depth: 0"));
    assert!(
        workflow.contains("--save-baseline --baseline \"$GITHUB_WORKSPACE/perf-reference.json\"")
    );
    assert!(workflow.contains("--baseline perf-reference.json"));
    assert!(workflow.contains("[ -n \"$reference\" ] ||"));
}

/// The drift check against the committed baseline has to be enforced in CI,
/// not merely reported. Either the committed figures come from the CI runner
/// type, or the baseline names a reference commit that the job measures on
/// its own runner and holds the head to.
#[test]
fn the_committed_baseline_is_enforced_on_the_ci_runner() {
    let workflow = include_str!("../../../.github/workflows/perf.yml");
    let committed = parse_baseline(include_str!("../../../benches/baseline.json"))
        .expect("benches/baseline.json");
    if committed.runner == "ubuntu-latest" {
        return;
    }
    let reference = committed
        .reference
        .as_deref()
        .expect("a baseline from another runner type must name a reference commit");
    assert_eq!(reference.len(), 40, "the reference is a full commit hash");
    assert!(reference.chars().all(|c| c.is_ascii_hexdigit()));
    // The job reads the reference from the committed file, measures it on its
    // runner, and compares the head with that measurement.
    assert!(workflow.contains("benches/baseline.json"));
    assert!(
        workflow.contains("--save-baseline --baseline \"$GITHUB_WORKSPACE/perf-reference.json\"")
    );
    assert!(workflow.contains("--baseline perf-reference.json"));
}

#[test]
fn the_reference_commit_survives_a_baseline_round_trip() {
    let text = r#"{ "runner": "x", "reference": "9c3fd234ba341866f4801fec7f2c5536394769e5", "threshold": 0.25,
        "ratios": { "parse": 1, "serialize": 1, "from_svg": 1, "to_svg": 1 } }"#;
    let read = parse_baseline(text).expect("baseline");
    let reference = read.reference.clone();
    assert_eq!(
        reference.as_deref(),
        Some("9c3fd234ba341866f4801fec7f2c5536394769e5")
    );
    let figures = measurement([1.0, 1.0, 1.0, 1.0]);
    let written = to_json(&figures, "y", 0.25, reference.as_deref());
    assert_eq!(
        parse_baseline(&written).expect("rewritten").reference,
        reference
    );
}
