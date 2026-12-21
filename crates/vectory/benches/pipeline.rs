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
//! baseline by more than the baseline's `threshold` (a fraction: `0.25` is 25%)
//! and the baseline was measured on the same runner type (`PERF_RUNNER`). The
//! decision itself lives in `gate.rs`. `--corpus DIR` measures another fixture
//! directory; CI uses it to time the base commit over the head's corpus.

mod gate;

use std::fmt::Write as _;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use gate::{Baseline, Measurement, Verdict, DEFAULT_THRESHOLD, STAGES};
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

/// Rounds of interleaved samples; the median ratio over them is the result.
const ROUNDS: usize = 31;

/// How long one sample should run, so that timer resolution does not matter.
const SAMPLE_TARGET: Duration = Duration::from_millis(5);

struct Options {
    baseline: PathBuf,
    save: bool,
    out: Option<PathBuf>,
    runner: String,
    corpus: PathBuf,
    reference: Option<String>,
}

struct Corpus {
    texts: Vec<String>,
    documents: Vec<SvgDocument>,
    drawings: Vec<Drawing>,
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
    gate::same_checkout(
        env!("CARGO_MANIFEST_DIR"),
        std::env::var("CARGO_MANIFEST_DIR").ok().as_deref(),
    )?;
    let options = options()?;
    let corpus = load(&options.corpus)?;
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
    let existing = read_baseline(&options.baseline);
    let threshold = existing
        .as_ref()
        .map_or(DEFAULT_THRESHOLD, |baseline| baseline.threshold);
    // A fresh `--reference` wins; otherwise the existing file's is kept.
    let reference = options.reference.clone().or_else(|| {
        existing
            .as_ref()
            .ok()
            .and_then(|baseline| baseline.reference.clone())
    });
    let json = gate::to_json(
        &measurements,
        &options.runner,
        threshold,
        reference.as_deref(),
    );
    if let Some(out) = &options.out {
        write(out, &json)?;
    }
    if options.save {
        write(&options.baseline, &json)?;
        println!("baseline written to {}", options.baseline.display());
        return Ok(ExitCode::SUCCESS);
    }
    let (verdict, lines) = gate::judge(&measurements, &existing?, &options.runner);
    for line in lines {
        println!("{line}");
    }
    Ok(match verdict {
        Verdict::Regressed => ExitCode::FAILURE,
        Verdict::Pass | Verdict::NotEnforced => ExitCode::SUCCESS,
    })
}

fn read_baseline(path: &Path) -> Result<Baseline, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read the baseline {}: {e}", path.display()))?;
    gate::parse_baseline(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        baseline: rooted(BASELINE),
        save: false,
        out: None,
        runner: std::env::var("PERF_RUNNER").unwrap_or_else(|_| "local".to_owned()),
        corpus: PathBuf::from(CORPUS),
        reference: None,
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
            "--corpus" => options.corpus = rooted(&value(&mut args, &arg)?),
            "--reference" => options.reference = Some(value(&mut args, &arg)?),
            other => {
                return Err(format!(
                    "unknown argument `{other}`; expected --save-baseline, \
                     --baseline FILE, --out FILE, --runner NAME, --corpus DIR \
                     or --reference COMMIT"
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
