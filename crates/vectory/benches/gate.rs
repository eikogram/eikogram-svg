//! The decision half of the performance gate: the baseline file format and the
//! comparison of a measurement with a baseline. It does no timing, so the tests
//! in `tests/perf_gate.rs` include it directly.

use std::fmt::Write as _;

/// The stages, in the order they are measured and reported.
pub const STAGES: [&str; 4] = ["parse", "serialize", "from_svg", "to_svg"];

/// The regression threshold written into a fresh baseline.
pub const DEFAULT_THRESHOLD: f64 = 0.25;

/// One stage's result: the median ratio to the calibration workload, and the
/// median absolute time of one corpus pass (for information only).
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub stage: &'static str,
    pub ratio: f64,
    pub nanos_per_pass: f64,
}

/// A baseline file: the runner type it was measured on, the allowed slowdown
/// as a fraction, and one ratio per stage. `reference` is the commit the
/// figures were measured from; CI measures that commit on its own runner, so
/// the drift check is enforced whatever machine wrote the figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Baseline {
    pub threshold: f64,
    pub runner: String,
    pub reference: Option<String>,
    pub ratios: Vec<(&'static str, f64)>,
}

/// Checks that the bench binary was built from the checkout Cargo is running it
/// for. `compiled` is the package directory baked in at build time; `running`
/// is the `CARGO_MANIFEST_DIR` Cargo sets when it runs the bench (absent when
/// the binary is run by hand). A binary reused from another checkout would time
/// that checkout's library and read its files, so it is refused.
///
/// # Errors
///
/// Names both directories when they differ.
pub fn same_checkout(compiled: &str, running: Option<&str>) -> Result<(), String> {
    match running {
        Some(running) if running != compiled => Err(format!(
            "this bench binary was built from {compiled}, but Cargo is running it for \
             {running}; build each checkout in its own target directory"
        )),
        _ => Ok(()),
    }
}

/// What a comparison concludes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Same runner type, every stage within the threshold.
    Pass,
    /// Same runner type, at least one stage slower than the threshold allows.
    Regressed,
    /// The baseline comes from another runner type, so it is reported only.
    NotEnforced,
}

/// Reads the baseline format [`to_json`] writes. It is a flat JSON object, so
/// each key is looked up by name rather than through a JSON parser.
///
/// # Errors
///
/// Names the first missing or non-numeric key.
pub fn parse_baseline(text: &str) -> Result<Baseline, String> {
    let threshold =
        number_after(text, "threshold").ok_or_else(|| "no numeric \"threshold\"".to_owned())?;
    let runner = string_after(text, "runner").unwrap_or_default();
    let mut ratios = Vec::new();
    for stage in STAGES {
        let ratio = number_after(text, stage).ok_or_else(|| format!("no numeric \"{stage}\""))?;
        ratios.push((stage, ratio));
    }
    Ok(Baseline {
        threshold,
        runner,
        reference: string_after(text, "reference"),
        ratios,
    })
}

/// The text after `"key":`, with leading whitespace removed.
fn value_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    let start = text.find(&quoted)? + quoted.len();
    text.get(start..)?
        .trim_start()
        .strip_prefix(':')
        .map(str::trim_start)
}

fn number_after(text: &str, key: &str) -> Option<f64> {
    let rest = value_after(text, key)?;
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .unwrap_or(rest.len());
    rest.get(..end)?.parse().ok()
}

fn string_after(text: &str, key: &str) -> Option<String> {
    let rest = value_after(text, key)?.strip_prefix('"')?;
    rest.find('"')
        .and_then(|end| rest.get(..end))
        .map(str::to_owned)
}

/// Writes a measurement in the baseline format.
pub fn to_json(
    measurements: &[Measurement],
    runner: &str,
    threshold: f64,
    reference: Option<&str>,
) -> String {
    let mut json = String::from("{\n");
    let _ = writeln!(json, "  \"runner\": \"{runner}\",");
    if let Some(reference) = reference {
        let _ = writeln!(json, "  \"reference\": \"{reference}\",");
    }
    let _ = writeln!(json, "  \"threshold\": {threshold},");
    json.push_str("  \"unit\": \"median ratio of one corpus pass to the calibration workload\",\n");
    let ratios: Vec<String> = measurements
        .iter()
        .map(|m| format!("    \"{}\": {:.6}", m.stage, m.ratio))
        .collect();
    let _ = writeln!(json, "  \"ratios\": {{\n{}\n  }},", ratios.join(",\n"));
    let nanos: Vec<String> = measurements
        .iter()
        .map(|m| format!("    \"{}_ns\": {:.0}", m.stage, m.nanos_per_pass))
        .collect();
    let _ = writeln!(
        json,
        "  \"nanos_per_pass\": {{\n{}\n  }}",
        nanos.join(",\n")
    );
    json.push_str("}\n");
    json
}

/// Compares a measurement taken on `runner` with a baseline, returning the
/// verdict and one report line per stage plus a summary line.
pub fn judge(
    measurements: &[Measurement],
    baseline: &Baseline,
    runner: &str,
) -> (Verdict, Vec<String>) {
    let mut lines = vec![format!(
        "baseline from runner `{}`, this run on `{runner}`, threshold {:.0}%",
        baseline.runner,
        baseline.threshold * 100.0
    )];
    let mut regressed = false;
    for (stage, expected) in &baseline.ratios {
        let Some(m) = measurements.iter().find(|m| m.stage == *stage) else {
            continue;
        };
        let change = m.ratio / expected - 1.0;
        let verdict = if change > baseline.threshold {
            regressed = true;
            "REGRESSED"
        } else if change < -baseline.threshold {
            "faster: consider refreshing the baseline"
        } else {
            "ok"
        };
        lines.push(format!(
            "{stage:<10} {:>+8.1}%  ({:.4} against {:.4})  {verdict}",
            change * 100.0,
            m.ratio,
            expected
        ));
    }
    let verdict = if baseline.runner != runner {
        // Ratios still shift between processor families, so only a baseline
        // taken on the same runner type is held to the threshold.
        lines.push(format!(
            "warning: the baseline was measured on `{}`, not `{runner}`; \
             the comparison is reported but not enforced",
            baseline.runner
        ));
        Verdict::NotEnforced
    } else if regressed {
        lines.push("performance regression past the threshold".to_owned());
        Verdict::Regressed
    } else {
        Verdict::Pass
    };
    (verdict, lines)
}
