"""Specs for merge-qualification.py. Run: python scripts/test_merge_qualification.py"""
import importlib.util
import json
import os
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).parent
spec = importlib.util.spec_from_file_location("mq", HERE / "merge-qualification.py")
mq = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mq)


def target_record(name, **over):
    data = {
        "target": name, "os": "x", "toolchain": "t", "rust_host": "h",
        "passed": 1, "failed": 0, "ignored": 0, "receipt_sha256": "d",
        "ref": "v1", "commit": "abc", "tests_ok": True, "receipts_ok": True,
        "memory_ok": True, "perf_ok": True, "perf_enforced": False,
        "node_smoke_ok": True, "ok": True,
    }
    data.update(over)
    return data


def merged(names, expect=None):
    with tempfile.TemporaryDirectory() as tmp:
        files = []
        for n in names:
            path = os.path.join(tmp, f"qualification-{n}.json")
            with open(path, "w") as fh:
                json.dump(target_record(n), fh)
            files.append(path)
        out = os.path.join(tmp, "q.json")
        args = type("A", (), {"files": files, "out": out, "expect": expect})()
        mq.merge(args)
        with open(out) as fh:
            return json.load(fh)


class MergeSpec(unittest.TestCase):
    def test_all_five_targets_pass(self):
        result = merged(mq.EXPECTED_TARGETS)
        self.assertTrue(result["ok"])
        self.assertEqual(result["missing_targets"], [])

    def test_missing_target_is_not_ok(self):
        result = merged(["linux-x64"])
        self.assertFalse(result["ok"])
        self.assertEqual(
            result["missing_targets"],
            ["linux-arm64", "macos-arm64", "macos-x64", "windows-x64"],
        )

    def test_perf_enforced_is_recorded(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = os.path.join(tmp, "log")
            rec = os.path.join(tmp, "r.json")
            for path, text in ((log, "test result: ok. 1 passed; 0 failed; 0 ignored;\n"), (rec, "{}")):
                with open(path, "w") as fh:
                    fh.write(text)
            out = os.path.join(tmp, "o.json")
            base = dict(
                target="linux-x64", os="o", ref="v1", commit="c", test_log=log,
                receipts=rec, out=out, test_status=0, receipts_status=0,
                memory_status=0, perf_status=0, node_status=0,
            )
            for flag in (0, 1):
                mq.record(type("A", (), dict(base, perf_enforced=flag))())
                with open(out) as fh:
                    self.assertEqual(json.load(fh)["perf_enforced"], flag == 1)


if __name__ == "__main__":
    unittest.main()
