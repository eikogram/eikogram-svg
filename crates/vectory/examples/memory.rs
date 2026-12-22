//! Peak heap and allocation count of the document pipeline, per fixture, and
//! the memory regression gate built on them.
//!
//! For every `.svg` fixture the pipeline runs once (parse, convert to a VIM
//! drawing, convert back, serialize) under a counting global allocator. The
//! input text is read before counting starts, so only the library's own heap
//! use is measured. Both figures are deterministic for a given library and
//! toolchain, so no calibration is needed and the baseline does not depend on
//! the runner.
//!
//! ```text
//! cargo run --release -p vectory --example memory                        # print JSON
//! cargo run --release -p vectory --example memory -- --check             # compare with benches/memory-baseline.json
//! cargo run --release -p vectory --example memory -- --check --baseline FILE
//! cargo run --release -p vectory --example memory -- --save-baseline     # rewrite the baseline
//! cargo run --release -p vectory --example memory -- --corpus DIR --out FILE
//! ```
//!
//! A check fails, with exit status 1, when a fixture's peak bytes or allocation
//! count exceeds the baseline's by more than the baseline's `threshold` (a
//! fraction: `0.10` is 10%). Fixtures missing from either side are reported
//! but do not fail the check.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use vectory::svg::serialize::serialize;
use vectory::svg::SvgDocument;
use vectory::vim::{from_svg, to_svg};

/// The committed fixture corpus.
const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vectory-svg/tests/fixtures");

/// The workspace root, against which relative paths on the command line resolve.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The committed baseline, relative to the workspace root.
const BASELINE: &str = "benches/memory-baseline.json";

/// The regression threshold written into a fresh baseline.
const DEFAULT_THRESHOLD: f64 = 0.10;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

/// The system allocator, with live bytes, their peak and the allocation count
/// recorded on the way.
struct Counting;

impl Counting {
    fn grow(bytes: usize) {
        let now = CURRENT.fetch_add(bytes, Ordering::Relaxed) + bytes;
        PEAK.fetch_max(now, Ordering::Relaxed);
    }
}

// SAFETY: every call is forwarded unchanged to `System`; the counters are
// atomics and never touch the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            Self::grow(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            Self::grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
            Self::grow(new_size);
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// One fixture's result.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Usage {
    name: String,
    peak_bytes: usize,
    allocations: usize,
}

struct Options {
    corpus: PathBuf,
    baseline: PathBuf,
    out: Option<PathBuf>,
    check: bool,
    save: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("memory: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let options = options()?;
    let usages = measure_corpus(&options.corpus)?;
    let existing = std::fs::read_to_string(&options.baseline)
        .map_err(|e| format!("cannot read {}: {e}", options.baseline.display()))
        .and_then(|text| parse_baseline(&text));
    let threshold = existing.as_ref().map_or(DEFAULT_THRESHOLD, |b| b.0);
    let json = to_json(&usages, threshold);
    if let Some(out) = &options.out {
        write(out, &json)?;
    }
    if options.save {
        write(&options.baseline, &json)?;
        println!("baseline written to {}", options.baseline.display());
        return Ok(ExitCode::SUCCESS);
    }
    print!("{json}");
    if !options.check {
        return Ok(ExitCode::SUCCESS);
    }
    let (threshold, baseline) = existing?;
    let (regressed, lines) = compare(&usages, &baseline, threshold);
    for line in lines {
        eprintln!("{line}");
    }
    Ok(if regressed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        corpus: PathBuf::from(CORPUS),
        baseline: rooted(BASELINE),
        out: None,
        check: false,
        save: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--check" => options.check = true,
            "--save-baseline" => options.save = true,
            "--baseline" => options.baseline = rooted(&value()?),
            "--out" => options.out = Some(rooted(&value()?)),
            "--corpus" => options.corpus = rooted(&value()?),
            other => {
                return Err(format!(
                    "unknown argument `{other}`; expected --check, --save-baseline, \
                     --baseline FILE, --out FILE or --corpus DIR"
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

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Measures every `.svg` fixture of `dir`, in file name order.
fn measure_corpus(dir: &Path) -> Result<Vec<Usage>, String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "svg"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no .svg fixtures in {}", dir.display()));
    }
    let mut usages = Vec::new();
    for path in &paths {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        usages.push(measure(name, &text));
    }
    Ok(usages)
}

/// Runs the pipeline once over `text` and reports the heap it used. Peak is
/// counted above the live bytes at the start; the result is dropped inside the
/// measured region so that nothing outlives it.
fn measure(name: String, text: &str) -> Usage {
    let start = CURRENT.load(Ordering::Relaxed);
    PEAK.store(start, Ordering::Relaxed);
    let allocations_before = ALLOCATIONS.load(Ordering::Relaxed);
    pipeline(text);
    Usage {
        name,
        peak_bytes: PEAK.load(Ordering::Relaxed).saturating_sub(start),
        allocations: ALLOCATIONS.load(Ordering::Relaxed) - allocations_before,
    }
}

/// parse, convert to VIM, convert back, serialize. A fixture that is rejected
/// stops where the library rejects it.
fn pipeline(text: &str) {
    let Ok(document) = SvgDocument::parse(text) else {
        return;
    };
    let Ok((drawing, _losses)) = from_svg(&document) else {
        return;
    };
    let back = to_svg(&drawing);
    let _ = std::hint::black_box(serialize(&back));
}

/// The JSON written and read here: one fixture per line, so the baseline can
/// be read back without a JSON parser.
fn to_json(usages: &[Usage], threshold: f64) -> String {
    let mut json = String::new();
    let _ = writeln!(json, "{{");
    let _ = writeln!(json, "  \"threshold\": {threshold},");
    let _ = writeln!(
        json,
        "  \"unit\": \"bytes and allocation calls of one parse, from_svg, to_svg, serialize pass\","
    );
    let _ = writeln!(json, "  \"fixtures\": {{");
    for (i, u) in usages.iter().enumerate() {
        let comma = if i + 1 < usages.len() { "," } else { "" };
        let _ = writeln!(
            json,
            "    \"{}\": {{\"peak_bytes\": {}, \"allocations\": {}}}{comma}",
            u.name, u.peak_bytes, u.allocations
        );
    }
    let _ = writeln!(json, "  }}");
    let _ = writeln!(json, "}}");
    json
}

/// Reads the format [`to_json`] writes.
fn parse_baseline(text: &str) -> Result<(f64, Vec<Usage>), String> {
    let mut threshold = None;
    let mut usages = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"threshold\":") {
            threshold = rest.trim().trim_end_matches(',').parse::<f64>().ok();
        } else if line.contains("\"peak_bytes\"") {
            let name = line
                .strip_prefix('"')
                .and_then(|l| l.split('"').next())
                .ok_or_else(|| format!("unreadable fixture line: {line}"))?;
            let peak_bytes = number_after(line, "peak_bytes")
                .ok_or_else(|| format!("no peak_bytes for {name}"))?;
            let allocations = number_after(line, "allocations")
                .ok_or_else(|| format!("no allocations for {name}"))?;
            usages.push(Usage {
                name: name.to_owned(),
                peak_bytes,
                allocations,
            });
        }
    }
    let threshold = threshold.ok_or_else(|| "no numeric \"threshold\"".to_owned())?;
    if usages.is_empty() {
        return Err("no fixtures in the baseline".to_owned());
    }
    Ok((threshold, usages))
}

fn number_after(line: &str, key: &str) -> Option<usize> {
    let rest = line.split(&format!("\"{key}\":")).nth(1)?;
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The largest figure still allowed for a baseline figure.
fn limit(baseline: usize, threshold: f64) -> usize {
    (baseline as f64 * (1.0 + threshold)).floor() as usize
}

/// Compares a measurement with a baseline. Returns whether anything regressed,
/// and the lines to report.
fn compare(measured: &[Usage], baseline: &[Usage], threshold: f64) -> (bool, Vec<String>) {
    let mut regressed = false;
    let mut lines = Vec::new();
    for m in measured {
        let Some(b) = baseline.iter().find(|b| b.name == m.name) else {
            lines.push(format!("note: {} is not in the baseline", m.name));
            continue;
        };
        for (what, now, was) in [
            ("peak_bytes", m.peak_bytes, b.peak_bytes),
            ("allocations", m.allocations, b.allocations),
        ] {
            if now > limit(was, threshold) {
                regressed = true;
                lines.push(format!(
                    "REGRESSION: {} {what} is {now}, baseline {was} (limit {})",
                    m.name,
                    limit(was, threshold)
                ));
            }
        }
    }
    for b in baseline {
        if !measured.iter().any(|m| m.name == b.name) {
            lines.push(format!(
                "note: {} is in the baseline but not measured",
                b.name
            ));
        }
    }
    lines.push(if regressed {
        format!("memory gate: FAILED (threshold {:.0}%)", threshold * 100.0)
    } else {
        format!("memory gate: passed (threshold {:.0}%)", threshold * 100.0)
    });
    (regressed, lines)
}
