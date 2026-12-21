//! Benchmarks of the document pipeline over the committed fixture corpus, and
//! the performance regression gate built on them.
//!
//! Four stages are measured, each as one pass over every fixture in
//! `crates/vectory-svg/tests/fixtures`:
//!
//! - `parse`: SVG text to an `SvgDocument` (malformed fixtures included, since
//!   rejecting input is work the parser does);
//! - `serialize`: an `SvgDocument` back to canonical SVG text;
//! - `from_svg`: an `SvgDocument` to a VIM `Drawing`;
//! - `to_svg`: a `Drawing` back to an `SvgDocument`.
//!
//! Absolute times differ between machines, and between runs of the same runner
//! type on a shared CI host. Every sample of a stage is therefore taken next to
//! a sample of a fixed calibration workload, and the figure that is recorded and
//! compared is the median of `stage time / calibration time` over the rounds.
//! The absolute medians are printed for information only.
//!
//! ```text
//! cargo bench -p vectory --bench pipeline                    # compare with the baseline
//! cargo bench -p vectory --bench pipeline -- --save-baseline # rewrite the baseline
//! cargo bench -p vectory --bench pipeline -- --out FILE      # also write the measurement
//! ```
//!
//! The comparison fails, with exit status 1, when any stage is slower than the
//! baseline by more than the baseline's `threshold` (a fraction: `0.25` is 25%).

use std::fmt::Write as _;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use vectory::svg::serialize::serialize;
use vectory::svg::SvgDocument;
use vectory::vim::{from_svg, to_svg, Drawing};

/// The committed fixture corpus.
const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vectory-svg/tests/fixtures");

/// The workspace root, against which relative paths on the command line resolve
/// (Cargo runs a bench from its package directory, not from the root).
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The committed baseline, relative to the workspace root.
const BASELINE: &str = "benches/baseline.json";

/// The stages, in the order they are measured and reported.
const STAGES: [&str; 4] = ["parse", "serialize", "from_svg", "to_svg"];

/// The regression threshold written into a fresh baseline.
const DEFAULT_THRESHOLD: f64 = 0.25;

/// Rounds of interleaved samples; the median ratio over them is the result.
const ROUNDS: usize = 31;

/// How long one sample should run, so that timer resolution does not matter.
const SAMPLE_TARGET: Duration = Duration::from_millis(5);

struct Options {
    baseline: PathBuf,
    save: bool,
    out: Option<PathBuf>,
    runner: String,
}

struct Corpus {
    texts: Vec<String>,
    documents: Vec<SvgDocument>,
    drawings: Vec<Drawing>,
}

struct Measurement {
    stage: &'static str,
    ratio: f64,
    nanos_per_pass: f64,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("pipeline bench: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let options = options()?;
    let corpus = load(Path::new(CORPUS))?;
    println!(
        "corpus: {} fixtures, {} parse, {} convert",
        corpus.texts.len(),
        corpus.documents.len(),
        corpus.drawings.len()
    );
    let measurements = measure(&corpus);
    for m in &measurements {
        println!(
            "{:<10} ratio {:>10.4}   {:>12.0} ns per pass",
            m.stage, m.ratio, m.nanos_per_pass
        );
    }
    if options.save {
        let threshold = read_baseline(&options.baseline)
            .map(|b| b.threshold)
            .unwrap_or(DEFAULT_THRESHOLD);
        let json = to_json(&measurements, &options.runner, threshold);
        if let Some(dir) = options.baseline.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        std::fs::write(&options.baseline, json)
            .map_err(|e| format!("cannot write {}: {e}", options.baseline.display()))?;
        println!("baseline written to {}", options.baseline.display());
        return Ok(ExitCode::SUCCESS);
    }
    let baseline = read_baseline(&options.baseline)?;
    if let Some(out) = &options.out {
        let json = to_json(&measurements, &options.runner, baseline.threshold);
        std::fs::write(out, json).map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    }
    Ok(compare(&measurements, &baseline, &options.runner))
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        baseline: rooted(BASELINE),
        save: false,
        out: None,
        runner: std::env::var("PERF_RUNNER").unwrap_or_else(|_| "local".to_owned()),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            // Cargo passes `--bench` to every bench target it runs.
            "--bench" => {}
            "--save-baseline" => options.save = true,
            "--baseline" => options.baseline = rooted(&value(&mut args, &arg)?),
            "--out" => options.out = Some(rooted(&value(&mut args, &arg)?)),
            "--runner" => options.runner = value(&mut args, &arg)?,
            other => {
                return Err(format!(
                    "unknown argument `{other}`; expected --save-baseline, \
                     --baseline FILE, --out FILE or --runner NAME"
                ))
            }
        }
    }
    Ok(options)
}

/// A command-line path, with a relative one taken from the workspace root.
fn rooted(path: &str) -> PathBuf {
    let path = PathBuf::from(path);
    if path.is_absolute() {
        path
    } else {
        Path::new(ROOT).join(path)
    }
}

fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("{flag} needs a value"))
}

/// Reads every `.svg` fixture, in file name order, and prepares the input of
/// each stage from the output of the one before it.
fn load(dir: &Path) -> Result<Corpus, String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "svg"))
        .collect();
    paths.sort();
    let mut texts = Vec::new();
    for path in &paths {
        texts.push(
            std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?,
        );
    }
    if texts.is_empty() {
        return Err(format!("no .svg fixtures in {}", dir.display()));
    }
    let documents: Vec<SvgDocument> = texts
        .iter()
        .filter_map(|text| SvgDocument::parse(text).ok())
        .collect();
    let drawings: Vec<Drawing> = documents
        .iter()
        .filter_map(|document| from_svg(document).ok().map(|(drawing, _)| drawing))
        .collect();
    Ok(Corpus {
        texts,
        documents,
        drawings,
    })
}

/// One pass of a stage over the corpus.
fn pass(stage: &str, corpus: &Corpus) {
    match stage {
        "parse" => {
            for text in &corpus.texts {
                let _ = black_box(SvgDocument::parse(black_box(text)));
            }
        }
        "serialize" => {
            for document in &corpus.documents {
                black_box(serialize(black_box(document)));
            }
        }
        "from_svg" => {
            for document in &corpus.documents {
                let _ = black_box(from_svg(black_box(document)));
            }
        }
        "to_svg" => {
            for drawing in &corpus.drawings {
                black_box(to_svg(black_box(drawing)));
            }
        }
        _ => {}
    }
}

/// A fixed workload of the same kind as the pipeline's: number formatting and
/// parsing, string building and small allocations. Its time is the unit the
/// stages are expressed in.
fn calibration() {
    let mut text = String::new();
    let mut total = 0.0_f64;
    for i in 0..400_u32 {
        let x = f64::from(i) * 1.375 - 17.0;
        text.clear();
        let _ = write!(text, "M{x} {} L{} {x}Z", x * 0.5, x + 3.25);
        for token in text.split(|c: char| c.is_ascii_alphabetic() || c == ' ') {
            if let Ok(value) = token.parse::<f64>() {
                total += value;
            }
        }
        let parts: Vec<&str> = black_box(&text).split(' ').collect();
        total += parts.len() as f64;
    }
    black_box(total);
}

/// How many repetitions of `work` fill one sample.
fn repetitions(work: &dyn Fn()) -> u32 {
    let mut count = 1_u32;
    loop {
        let start = Instant::now();
        for _ in 0..count {
            work();
        }
        if start.elapsed() >= SAMPLE_TARGET || count >= 1 << 24 {
            return count;
        }
        count = count.saturating_mul(2);
    }
}

/// Nanoseconds per repetition of `work`.
fn sample(work: &dyn Fn(), count: u32) -> f64 {
    let start = Instant::now();
    for _ in 0..count {
        work();
    }
    start.elapsed().as_nanos() as f64 / f64::from(count)
}

fn measure(corpus: &Corpus) -> Vec<Measurement> {
    let calibrate: &dyn Fn() = &calibration;
    // Warm caches and the allocator before anything is sized or timed.
    for _ in 0..3 {
        calibrate();
        for stage in STAGES {
            pass(stage, corpus);
        }
    }
    let calibration_count = repetitions(calibrate);
    let counts = STAGES.map(|stage| repetitions(&|| pass(stage, corpus)));
    let mut ratios = vec![Vec::with_capacity(ROUNDS); STAGES.len()];
    let mut nanos = vec![Vec::with_capacity(ROUNDS); STAGES.len()];
    for _ in 0..ROUNDS {
        for (index, (stage, count)) in STAGES.into_iter().zip(counts).enumerate() {
            let before = sample(calibrate, calibration_count);
            let time = sample(&|| pass(stage, corpus), count);
            let after = sample(calibrate, calibration_count);
            let unit = (before + after) / 2.0;
            if let (Some(r), Some(n)) = (ratios.get_mut(index), nanos.get_mut(index)) {
                r.push(time / unit);
                n.push(time);
            }
        }
    }
    STAGES
        .into_iter()
        .zip(ratios.iter_mut().zip(nanos.iter_mut()))
        .map(|(stage, (r, n))| Measurement {
            stage,
            ratio: median(r),
            nanos_per_pass: median(n),
        })
        .collect()
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

struct Baseline {
    threshold: f64,
    runner: String,
    ratios: Vec<(&'static str, f64)>,
}

/// Reads the baseline this bench writes. It is a flat JSON object, so the
/// reader looks each key up by name rather than carrying a JSON parser.
fn read_baseline(path: &Path) -> Result<Baseline, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read the baseline {}: {e}", path.display()))?;
    let threshold = number_after(&text, "threshold")
        .ok_or_else(|| format!("{} has no numeric \"threshold\"", path.display()))?;
    let runner = string_after(&text, "runner").unwrap_or_default();
    let mut ratios = Vec::new();
    for stage in STAGES {
        let ratio = number_after(&text, stage)
            .ok_or_else(|| format!("{} has no numeric \"{stage}\"", path.display()))?;
        ratios.push((stage, ratio));
    }
    Ok(Baseline {
        threshold,
        runner,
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

fn to_json(measurements: &[Measurement], runner: &str, threshold: f64) -> String {
    let mut json = String::from("{\n");
    let _ = writeln!(json, "  \"runner\": \"{runner}\",");
    let _ = writeln!(json, "  \"threshold\": {threshold},");
    json.push_str("  \"unit\": \"median ratio of one corpus pass to the calibration workload\",\n");
    json.push_str("  \"ratios\": {\n");
    for (index, m) in measurements.iter().enumerate() {
        let comma = if index + 1 < measurements.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(json, "    \"{}\": {:.6}{comma}", m.stage, m.ratio);
    }
    json.push_str("  },\n");
    json.push_str("  \"nanos_per_pass\": {\n");
    for (index, m) in measurements.iter().enumerate() {
        let comma = if index + 1 < measurements.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(
            json,
            "    \"{}_ns\": {:.0}{comma}",
            m.stage, m.nanos_per_pass
        );
    }
    json.push_str("  }\n}\n");
    json
}

fn compare(measurements: &[Measurement], baseline: &Baseline, runner: &str) -> ExitCode {
    println!(
        "baseline from runner `{}`, this run on `{runner}`, threshold {:.0}%",
        baseline.runner,
        baseline.threshold * 100.0
    );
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
        println!(
            "{stage:<10} {:>+8.1}%  ({:.4} against {:.4})  {verdict}",
            change * 100.0,
            m.ratio,
            expected
        );
    }
    if baseline.runner != runner {
        // Ratios still shift between processor families, so only a baseline
        // taken on the same runner type is held to the threshold.
        println!(
            "warning: the baseline was measured on `{}`, not `{runner}`; \
             the comparison is reported but not enforced. Refresh the baseline \
             on `{runner}` to enforce it.",
            baseline.runner
        );
        ExitCode::SUCCESS
    } else if regressed {
        println!("performance regression past the threshold");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
