#!/usr/bin/env python3
"""Build the per-platform qualification record and merge the records.

  merge-qualification.py record --target T --os OS --ref R --commit SHA
        --test-log F --test-status N --receipts F --receipts-status N
        --memory-status N --perf-status N [--perf-enforced 0|1] --node-status N
        --out qualification-T.json
  merge-qualification.py merge [--expect T]... --out qualification.json qualification-*.json

`record` counts the results from the `cargo test` log, so the numbers in the
file are the ones the test run printed. `merge` fails when a record is
malformed or when no record is given.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys

RESULT = re.compile(
    r"^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;", re.M
)
EXPECTED_TARGETS = ["linux-x64", "linux-arm64", "macos-arm64", "macos-x64", "windows-x64"]
REQUIRED = {
    "target": str,
    "os": str,
    "toolchain": str,
    "passed": int,
    "failed": int,
    "ignored": int,
    "receipt_sha256": str,
    "ref": str,
    "commit": str,
    "tests_ok": bool,
    "receipts_ok": bool,
    "memory_ok": bool,
    "perf_ok": bool,
    "perf_enforced": bool,
    "node_smoke_ok": bool,
    "ok": bool,
}


def count(log):
    passed = failed = ignored = 0
    for p, f, i in RESULT.findall(log):
        passed, failed, ignored = passed + int(p), failed + int(f), ignored + int(i)
    return passed, failed, ignored


def tool(*cmd):
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
        return out.strip()
    except (OSError, subprocess.CalledProcessError):
        return "unknown"


def write(path, data):
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=2, sort_keys=True)
        fh.write("\n")


def record(a):
    with open(a.test_log, encoding="utf-8", errors="replace") as fh:
        passed, failed, ignored = count(fh.read())
    digest = ""
    if a.receipts_status == 0:
        with open(a.receipts, "rb") as fh:
            digest = hashlib.sha256(fh.read()).hexdigest()
    host = re.search(r"^host: (.+)$", tool("rustc", "-vV"), re.M)
    data = {
        "target": a.target,
        "os": a.os,
        "toolchain": tool("rustc", "--version"),
        "rust_host": host.group(1) if host else "unknown",
        "passed": passed,
        "failed": failed,
        "ignored": ignored,
        "receipt_sha256": digest,
        "ref": a.ref,
        "commit": a.commit,
        "tests_ok": a.test_status == 0 and failed == 0 and passed > 0,
        "receipts_ok": a.receipts_status == 0 and bool(digest),
        "memory_ok": a.memory_status == 0,
        "perf_ok": a.perf_status == 0,
        "perf_enforced": a.perf_enforced == 1,
        "node_smoke_ok": a.node_status == 0,
    }
    data["ok"] = all(
        data[k] for k in ("tests_ok", "receipts_ok", "memory_ok", "perf_ok", "node_smoke_ok")
    )
    write(a.out, data)


def merge(a):
    if not a.files:
        sys.exit("merge-qualification: no qualification-<target>.json files given")
    targets = []
    for path in a.files:
        with open(path, encoding="utf-8") as fh:
            item = json.load(fh)
        for key, kind in REQUIRED.items():
            value = item.get(key)
            if not isinstance(value, kind) or (kind is int and isinstance(value, bool)):
                sys.exit(f"merge-qualification: {path}: bad or missing '{key}'")
        targets.append(item)
    targets.sort(key=lambda t: t["target"])
    names = [t["target"] for t in targets]
    if len(set(names)) != len(names):
        sys.exit("merge-qualification: duplicate target")
    if len({(t["ref"], t["commit"]) for t in targets}) != 1:
        sys.exit("merge-qualification: records come from different refs or commits")
    expected = a.expect or EXPECTED_TARGETS
    missing = sorted(set(expected) - set(names))
    write(
        a.out,
        {
            "missing_targets": missing,
            "ref": targets[0]["ref"],
            "commit": targets[0]["commit"],
            "targets": targets,
            "totals": {
                "passed": sum(t["passed"] for t in targets),
                "failed": sum(t["failed"] for t in targets),
                "targets": len(targets),
            },
            "ok": not missing and all(t["ok"] for t in targets),
        },
    )


def main():
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("record")
    for name in ("target", "os", "test-log", "receipts", "ref", "commit", "out"):
        r.add_argument("--" + name, required=True)
    for name in ("test-status", "receipts-status", "memory-status", "perf-status", "node-status"):
        r.add_argument("--" + name, type=int, required=True)
    r.add_argument("--perf-enforced", type=int, choices=(0, 1), default=0)
    r.set_defaults(fn=record)
    m = sub.add_parser("merge")
    m.add_argument("--out", required=True)
    m.add_argument("--expect", action="append", help="expected target (default: all five)")
    m.add_argument("files", nargs="*")
    m.set_defaults(fn=merge)
    a = p.parse_args()
    a.fn(a)


if __name__ == "__main__":
    main()
