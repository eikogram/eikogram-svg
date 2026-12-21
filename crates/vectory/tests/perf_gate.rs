//! The performance gate's decisions: when a measurement fails against a
//! baseline, and that the CI job compares against a baseline measured on its
//! own runner, so the gate is enforced there.

#[allow(dead_code)]
#[path = "../benches/gate.rs"]
mod gate;

use gate::{judge, parse_baseline, to_json, Baseline, Measurement, Verdict, STAGES};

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
    let read = parse_baseline(&to_json(&figures, "ubuntu-latest", 0.3)).expect("baseline");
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
