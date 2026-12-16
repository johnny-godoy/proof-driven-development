"""Controls for check_extraction.py and check_coverage.py.

    python3 scripts/test_checks.py

Each negative control must produce the named finding; each positive control
must produce none. Run from the repository root (the quote check reads
docs/method.md from git).
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_coverage  # noqa: E402
import check_extraction  # noqa: E402

COMMIT = "7836f0ca3d4d955d48b8042a19309c182eb93c96"
HEAD = f"# pdd-method-commit: {COMMIT}\n# pdd-stale: false\n# pdd-extraction: {{L}}\n# pdd-position: test\n"
GOOD = '''
[[rule]]
id = "{L}-001"
section = "The loop"
quote = "Only a refutation kills."
rule = "A mutant must count as killed only after a refutation."
actor = "gate"
strength = "must"
'''


def write(tmp, name, text):
    p = Path(tmp) / name
    p.write_text(text)
    return str(p)


def extraction_cases(tmp):
    good = HEAD.replace("{L}", "A") + GOOD.replace("{L}", "A")
    yield "accept good extraction", write(tmp, "a.toml", good), None
    yield "reject invented quote", write(tmp, "q.toml", good.replace("Only a refutation kills.", "Any failure kills.")), "quote not found"
    yield "reject bad id", write(tmp, "i.toml", good.replace('"A-001"', '"A-007"')), "expected id A-001"
    yield "reject bad strength", write(tmp, "s.toml", good.replace('"must"', '"always"')), "unknown strength"
    yield "reject no header", write(tmp, "h.toml", GOOD.replace("{L}", "A")), "header pdd-method-commit is missing"


def coverage_cases(tmp):
    a = write(tmp, "ca.toml", HEAD.replace("{L}", "A") + GOOD.replace("{L}", "A"))
    b = write(tmp, "cb.toml", HEAD.replace("{L}", "B") + GOOD.replace("{L}", "B"))
    head = f"# pdd-method-commit: {COMMIT}\n# pdd-stale: false\n"
    row = '[[row]]\nid = "R-001"\nrule = "x"\nsources = {src}\ndisposition = "{d}"\n{extra}\n'
    both = row.format(src='["A-001", "B-001"]', d="Formalized", extra='unit = "machine"')
    yield "accept complete matrix", write(tmp, "m1.toml", head + both), [a, b], None
    yield "reject missing id", write(tmp, "m2.toml", head + row.format(src='["A-001"]', d="Formalized", extra='unit = "m"\nresolution = "r"')), [a, b], "B-001: in no row"
    yield "reject id used twice", write(tmp, "m3.toml", head + both + both.replace("R-001", "R-002")), [a, b], "A-001: used 2 times"
    yield "reject one-sided row without resolution", write(tmp, "m4.toml", head + row.format(src='["A-001"]', d="Formalized", extra='unit = "m"') + '[[rejected]]\nids = ["B-001"]\nreason = "dup"\n'), [a, b], "add a `resolution`"
    yield "reject Excluded without reason", write(tmp, "m5.toml", head + row.format(src='["A-001", "B-001"]', d="Excluded", extra="")), [a, b], "needs `reason`"
    yield "reject Excluded without approval", write(tmp, "m7.toml", head + row.format(src='["A-001", "B-001"]', d="Excluded", extra='reason = "v0-scope: x"')), [a, b], "needs `approved`"
    yield "accept approved exclusion", write(tmp, "m8.toml", head + row.format(src='["A-001", "B-001"]', d="Excluded", extra='reason = "v0-scope: x"\napproved = "decision 0001"')), [a, b], None
    yield "reject unknown disposition", write(tmp, "m6.toml", head + row.format(src='["A-001", "B-001"]', d="Planned", extra="")), [a, b], "is not one of"


def judge(name, findings, expect):
    ok = not findings if expect is None else any(expect in f for f in findings)
    print(f"{'ok  ' if ok else 'FAIL'}  {name}")
    if not ok:
        for f in findings or ["(no findings)"]:
            print(f"      {f}")
    return ok


def main():
    ok = True
    with tempfile.TemporaryDirectory() as tmp:
        for name, path, expect in extraction_cases(tmp):
            ok &= judge(name, check_extraction.check(path)[0], expect)
        for name, path, extractions, expect in coverage_cases(tmp):
            ok &= judge(name, check_coverage.check(path, extractions)[0], expect)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
