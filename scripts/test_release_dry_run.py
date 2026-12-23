"""Specs for release.yml's dry run. Run: python scripts/test_release_dry_run.py

A release.yml run with publish=false must not write anywhere: no crate or
npm upload and no GitHub release created or changed, also when it is started
from a v* tag. The specs read the job-level `if:` guards of release.yml and of
qualify.yml (which release.yml calls) and evaluate them for each kind of run.
Only the standard library is used, so the workflow files are read with a small
line parser that knows the shape of these two files.
"""
import math
import pathlib
import re
import unittest

WORKFLOWS = pathlib.Path(__file__).parent.parent / ".github" / "workflows"


# -- workflow files ---------------------------------------------------------

def read_jobs(name):
    """Return {job: {"if", "with", "steps"}} for a workflow.

    "if" is the job's guard (None when it has none), "with" the inputs a
    reusable-workflow call passes, and "steps" a list of {"if", "lines"}.
    """
    jobs, job, section, step = {}, None, None, None
    in_jobs = False
    for raw in (WORKFLOWS / name).read_text().splitlines():
        if raw.lstrip().startswith("#") or not raw.strip():
            continue
        line = raw.rstrip()
        indent = len(line) - len(line.lstrip())
        text = line.strip()
        if indent == 0:
            in_jobs = text == "jobs:"
            job = None
            continue
        if not in_jobs:
            continue
        if indent == 2 and text.endswith(":"):
            job = text[:-1]
            jobs[job] = {"if": None, "with": {}, "steps": []}
            section = step = None
        elif indent == 4 and job:
            key, _, value = text.partition(":")
            section = key
            if key == "if":
                jobs[job]["if"] = value.strip()
        elif job and section == "with" and indent == 6:
            key, _, value = text.partition(":")
            jobs[job]["with"][key] = value.strip()
        elif job and section == "steps" and indent >= 6:
            if indent == 6 and text.startswith("- "):
                step = {"if": None, "lines": []}
                jobs[job]["steps"].append(step)
                text = text[2:]
                indent = 8
            if step is None:
                continue
            if indent == 8 and text.startswith("if:"):
                step["if"] = text[3:].strip()
            step["lines"].append(text)
    return jobs


WRITES = [
    re.compile(r"\bgh release (create|upload|edit|delete)\b"),
    re.compile(r"\bcargo publish\b(?!.*--dry-run)"),
    re.compile(r"\bnpm publish\b(?!.*--dry-run)"),
]


def writes(step):
    """The step's command lines that upload or change something outside the run."""
    return [l for l in step["lines"]
            if not l.startswith(("name:", "if:", "echo")) and any(p.search(l) for p in WRITES)]


# -- GitHub expressions (the subset these files use) -------------------------

TOKEN = re.compile(r"\s*(==|!=|&&|\|\||!|\(|\)|'[^']*'|[A-Za-z_][\w.-]*)")


def tokens(expr):
    expr = expr.strip()
    if expr.startswith("${{") and expr.endswith("}}"):
        expr = expr[3:-2]
    out, pos = [], 0
    while pos < len(expr.rstrip()):
        m = TOKEN.match(expr, pos)
        if not m:
            raise ValueError(f"cannot read {expr!r} at {pos}")
        out.append(m.group(1))
        pos = m.end()
    return out


def number(v):
    if v is None:
        return 0
    if isinstance(v, bool):
        return int(v)
    if isinstance(v, str):
        if v.strip() == "":
            return 0
        try:
            return float(v)
        except ValueError:
            return math.nan
    return v


def equal(a, b):
    if type(a) is type(b):
        return a.lower() == b.lower() if isinstance(a, str) else a == b
    return number(a) == number(b)


def truthy(v):
    return v not in (None, False, 0, "") and not (isinstance(v, float) and math.isnan(v))


def lookup(path, ctx):
    value = ctx
    for part in path.split("."):
        value = value.get(part) if isinstance(value, dict) else None
    return value


def evaluate(expr, ctx):
    toks = tokens(expr)
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else None

    def take():
        nonlocal pos
        pos += 1
        return toks[pos - 1]

    def primary():
        t = take()
        if t == "(":
            v = disjunction()
            assert take() == ")"
            return v
        if t == "!":
            return not truthy(primary())
        if t.startswith("'"):
            return t[1:-1]
        if t in ("true", "false"):
            return t == "true"
        if t == "null":
            return None
        if peek() == "(":
            take()
            assert take() == ")"
            assert t in ("always", "success"), f"unknown function {t}"
            return True
        return lookup(t, ctx)

    def comparison():
        v = primary()
        while peek() in ("==", "!="):
            op, rhs = take(), primary()
            v = equal(v, rhs) if op == "==" else not equal(v, rhs)
        return v

    def conjunction():
        v = comparison()
        while peek() == "&&":
            take()
            rhs = comparison()
            v = rhs if truthy(v) else v
        return v

    def disjunction():
        v = conjunction()
        while peek() == "||":
            take()
            rhs = conjunction()
            v = v if truthy(v) else rhs
        return v

    result = disjunction()
    assert pos == len(toks), f"trailing tokens in {expr!r}"
    return result


def runs(job, ctx):
    """True when a job's `if:` lets it run in ctx (no `if:` means it runs)."""
    return job["if"] is None or truthy(evaluate(job["if"], ctx))


# -- the runs ---------------------------------------------------------------

def version_publish(event, input_publish):
    """release.yml's version job: publish is true on a tag push or publish=true."""
    return "true" if event == "push" or input_publish else "false"


def release_run(event, ref_type, publish_input=False):
    publish = version_publish(event, publish_input)
    github = {"event_name": event, "ref_type": ref_type,
              "ref_name": "v0.1.0" if ref_type == "tag" else "main"}
    inputs = {"publish": publish_input, "tag": ""} if event == "workflow_dispatch" else {}
    return {
        "github": github,
        "inputs": inputs,
        "needs": {"version": {"result": "success", "outputs": {"publish": publish}}},
    }


def qualify_called_from(ctx):
    """The context qualify.yml's jobs see when release.yml calls it."""
    call = read_jobs("release.yml")["qualify"]
    inputs = {k: evaluate(v, ctx) if "${{" in v else v for k, v in call["with"].items()}
    return {"github": ctx["github"], "inputs": inputs,
            "needs": {"merge": {"result": "success"}}}


def running_writes(name, ctx):
    """Every upload command in a workflow that would run in ctx, as 'file job: line'."""
    found = []
    for job_name, job in read_jobs(name).items():
        if not runs(job, ctx):
            continue
        for step in job["steps"]:
            if runs(step, ctx):
                found += [f"{name} {job_name}: {line}" for line in writes(step)]
    return found


def all_running_writes(ctx):
    return running_writes("release.yml", ctx) + running_writes("qualify.yml", qualify_called_from(ctx))


class DryRun(unittest.TestCase):
    def test_dry_run_from_a_tag_writes_nothing(self):
        ctx = release_run("workflow_dispatch", "tag", publish_input=False)
        self.assertEqual(all_running_writes(ctx), [])

    def test_dry_run_from_a_branch_writes_nothing(self):
        ctx = release_run("workflow_dispatch", "branch", publish_input=False)
        self.assertEqual(all_running_writes(ctx), [])

    def test_tag_push_publishes_and_attaches_qualification(self):
        found = all_running_writes(release_run("push", "tag"))
        self.assert_publishes(found)

    def test_publish_dispatch_from_a_tag_publishes_and_attaches_qualification(self):
        found = all_running_writes(release_run("workflow_dispatch", "tag", publish_input=True))
        self.assert_publishes(found)

    def assert_publishes(self, found):
        text = "\n".join(found)
        self.assertRegex(text, r"release\.yml crates: cargo publish -p")
        self.assertRegex(text, r"release\.yml npm: npm publish .*--provenance")
        self.assertRegex(text, r"release\.yml github-release: gh release create")
        self.assertRegex(text, r"qualify\.yml release: gh release upload .*qualification\.json")

    def test_qualify_on_its_own_tag_push_still_attaches(self):
        ctx = {"github": {"event_name": "push", "ref_type": "tag"}, "inputs": {},
               "needs": {"merge": {"result": "success"}}}
        self.assertRegex("\n".join(running_writes("qualify.yml", ctx)),
                         r"qualify\.yml release: gh release upload")

    def test_qualify_run_by_hand_on_a_branch_attaches_nothing(self):
        ctx = {"github": {"event_name": "workflow_dispatch", "ref_type": "branch"}, "inputs": {},
               "needs": {"merge": {"result": "success"}}}
        self.assertEqual(running_writes("qualify.yml", ctx), [])


if __name__ == "__main__":
    unittest.main()
