//! Memory regression gate: peak bytes and allocation counts per corpus fixture.
//!
//! A counting global allocator measures the full pipeline (parse, SVG to VIM,
//! VIM to SVG, serialize) for each fixture and compares the figures with
//! `memory_baseline.json`. A figure may grow by at most `TOLERANCE_PERCENT`.
//!
//! After an intended change, regenerate the baseline with
//! `MEMORY_BLESS=1 cargo test -p vectory --test memory -- --nocapture` and
//! paste the printed JSON into `memory_baseline.json`.
//! `MEMORY_INFLATE=<fixture>` multiplies that fixture's measured allocations
//! by ten, to show that the gate fails.
//! Fixtures are measured with LF line endings on every platform.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;

use vectory::svg::SvgDocument;

/// Allowed growth over the baseline, in percent, for both figures.
const TOLERANCE_PERCENT: u64 = 10;

const BASELINE: &str = include_str!("memory_baseline.json");

const FIXTURES: &[(&str, &str)] = &[
    (
        "primitives",
        include_str!("../../vectory-svg/tests/fixtures/primitives.svg"),
    ),
    (
        "path-commands",
        include_str!("../../vectory-svg/tests/fixtures/path-commands.svg"),
    ),
    (
        "nested-transforms",
        include_str!("../../vectory-svg/tests/fixtures/nested-transforms.svg"),
    ),
    (
        "gradients-defs-use",
        include_str!("../../vectory-svg/tests/fixtures/gradients-defs-use.svg"),
    ),
    (
        "presentation",
        include_str!("../../vectory-svg/tests/fixtures/presentation.svg"),
    ),
    (
        "viewbox-percent",
        include_str!("../../vectory-svg/tests/fixtures/viewbox-percent.svg"),
    ),
    (
        "unsupported",
        include_str!("../../vectory-svg/tests/fixtures/unsupported.svg"),
    ),
    (
        "empty-path",
        include_str!("../../vectory-svg/tests/fixtures/empty-path.svg"),
    ),
];

thread_local! {
    static CURRENT: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Counts live bytes, the peak and the number of allocations on each thread.
struct Counting;

fn grow(bytes: usize) {
    // `try_with` so allocation during thread teardown does not panic.
    let _ = CURRENT.try_with(|current| {
        let now = current.get().saturating_add(bytes);
        current.set(now);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
}

fn shrink(bytes: usize) {
    let _ = CURRENT.try_with(|current| current.set(current.get().saturating_sub(bytes)));
}

fn count() {
    let _ = COUNT.try_with(|count| count.set(count.get() + 1));
}

// SAFETY: every call is forwarded unchanged to the system allocator; the
// bookkeeping only touches const-initialised thread-locals and never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            grow(layout.size());
            count();
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if !ptr.is_null() {
            grow(layout.size());
            count();
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        shrink(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new = System.realloc(ptr, layout, new_size);
        if !new.is_null() {
            shrink(layout.size());
            grow(new_size);
            count();
        }
        new
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Figures {
    peak_bytes: u64,
    allocations: u64,
}

/// Runs the whole pipeline once and returns the extra peak bytes and the
/// allocations it made on this thread.
fn measure(text: &str) -> Figures {
    let start = CURRENT.with(Cell::get);
    PEAK.with(|peak| peak.set(start));
    let before = COUNT.with(Cell::get);

    let document = SvgDocument::parse(text).expect("fixture parses");
    let (drawing, losses) = vectory::svg_to_vim(&document).expect("fixture converts");
    let output = vectory::to_svg_string(&drawing);
    std::hint::black_box((&losses, &output));
    drop((document, drawing, losses, output));

    Figures {
        peak_bytes: PEAK.with(Cell::get).saturating_sub(start) as u64,
        allocations: COUNT.with(Cell::get) - before,
    }
}

/// Parses the baseline: one `"name": { "peak_bytes": N, "allocations": M }`
/// entry per line.
fn parse_baseline(text: &str) -> BTreeMap<String, Figures> {
    let number = |line: &str, key: &str| -> u64 {
        let rest = line
            .split(&format!("\"{key}\":"))
            .nth(1)
            .unwrap_or_else(|| panic!("missing {key} in baseline line: {line}"));
        let digits: String = rest
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().expect("baseline number")
    };
    text.lines()
        .filter(|line| line.contains("\"peak_bytes\""))
        .map(|line| {
            let name = line.trim().trim_start_matches('"');
            let name = name.split('"').next().expect("baseline name").to_string();
            (
                name,
                Figures {
                    peak_bytes: number(line, "peak_bytes"),
                    allocations: number(line, "allocations"),
                },
            )
        })
        .collect()
}

fn within_tolerance(measured: u64, baseline: u64) -> bool {
    measured.saturating_mul(100) <= baseline.saturating_mul(100 + TOLERANCE_PERCENT)
}

/// Returns one message per fixture whose figures exceed the baseline tolerance.
fn compare(
    measured: &BTreeMap<String, Figures>,
    baseline: &BTreeMap<String, Figures>,
) -> Vec<String> {
    let mut failures = Vec::new();
    for (name, now) in measured {
        let Some(base) = baseline.get(name) else {
            failures.push(format!("{name}: no baseline entry (measured {now:?})"));
            continue;
        };
        if !within_tolerance(now.peak_bytes, base.peak_bytes)
            || !within_tolerance(now.allocations, base.allocations)
        {
            failures.push(format!(
                "{name}: measured peak_bytes={} allocations={}, baseline peak_bytes={} allocations={} (tolerance {TOLERANCE_PERCENT}%)",
                now.peak_bytes, now.allocations, base.peak_bytes, base.allocations
            ));
        }
    }
    for name in baseline.keys() {
        if !measured.contains_key(name) {
            failures.push(format!("{name}: in the baseline but not measured"));
        }
    }
    failures
}

fn render(measured: &BTreeMap<String, Figures>) -> String {
    let mut out = String::from("{\n");
    let last = measured.len().saturating_sub(1);
    for (index, (name, f)) in measured.iter().enumerate() {
        let comma = if index == last { "" } else { "," };
        out.push_str(&format!(
            "  \"{name}\": {{ \"peak_bytes\": {}, \"allocations\": {} }}{comma}\n",
            f.peak_bytes, f.allocations
        ));
    }
    out.push_str("}\n");
    out
}

fn measure_all() -> BTreeMap<String, Figures> {
    let inflate = std::env::var("MEMORY_INFLATE").ok();
    FIXTURES
        .iter()
        .map(|(name, text)| {
            // Git checks the fixtures out with CRLF line endings on Windows,
            // which gives the parser extra whitespace to allocate for. Measure
            // the same LF text on every platform so one baseline fits all.
            let text = text.replace("\r\n", "\n");
            // The first run warms lazily initialised statics.
            let _warm = measure(&text);
            let mut figures = measure(&text);
            if inflate.as_deref() == Some(*name) {
                figures.allocations *= 10;
            }
            ((*name).to_string(), figures)
        })
        .collect()
}

#[test]
fn memory_stays_within_baseline() {
    let measured = measure_all();
    if std::env::var_os("MEMORY_BLESS").is_some() {
        println!("{}", render(&measured));
        return;
    }
    let failures = compare(&measured, &parse_baseline(BASELINE));
    assert!(
        failures.is_empty(),
        "memory regression:\n{}\n\nmeasured figures:\n{}",
        failures.join("\n"),
        render(&measured)
    );
}

#[test]
fn inflated_allocations_fail_the_gate() {
    let baseline = parse_baseline(BASELINE);
    let mut inflated = baseline.clone();
    let entry = inflated.get_mut("primitives").expect("primitives baseline");
    entry.allocations = entry.allocations * (100 + TOLERANCE_PERCENT) / 100 + 1;
    let failures = compare(&inflated, &baseline);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("primitives:"));
    assert!(compare(&baseline, &baseline).is_empty());
}
