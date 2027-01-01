"""Controls for check_extraction.py, check_coverage.py and render_questionnaire.py.

    python3 scripts/test_checks.py

Each negative control must produce the named finding; each positive control
must produce none. Run from the repository root (the quote check reads
docs/method.md from git).
"""

import copy
import sys
import tempfile
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_coverage  # noqa: E402
import check_extraction  # noqa: E402
import render_questionnaire  # noqa: E402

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


INTERVIEW = """
id = "x"
title = "Interview"
subtitle = "A shop"
source = "The chat"
intro = "x"
round = 2
understood = "You want to sell books."
settled = [{id = "who-buys", text = "Only signed-in people buy."}]
section = [{id = "s", title = "Paying"}]
[[question]]
id = "goal"
section = "s"
kind = "open"
title = "The goal"
question = "What is it for?"
example = "Sell more."
no_picture = "It has no answers to compare."
[[question]]
id = "refund"
section = "s"
must_choose = true
after = ["who-buys"]
title = "Refunds"
question = "Is a refund full?"
example = "You pay 10 and get 10 back."
default = "Yes. Full."
alternatives = ["No. Half."]
path.default = ["You: send it back", "You get 10 back"]
path.1 = ["You: send it back", "You get 5 back"]
"""


def questionnaire_cases():
    """Each case: its name, a change of the good interview, and the finding that the change must cause."""
    good = tomllib.loads(INTERVIEW)

    def case(name, expect, change):
        data = copy.deepcopy(good)
        change(data, *data["question"])
        return name, data, expect

    yield case("accept good interview", None, lambda d, goal, refund: None)
    yield case("reject question that depends on the same page", "keep it for the next round", lambda d, goal, refund: refund.update(after=["goal"]))
    yield case("reject question that depends on nothing settled", "is not settled", lambda d, goal, refund: refund.update(after=["price"]))
    yield case("reject settled question asked again", "already settled", lambda d, goal, refund: goal.update(id="who-buys"))
    yield case("reject open question with a recommendation", "an open question has no", lambda d, goal, refund: goal.update(default="Yes."))
    yield case("reject choice without a recommendation", "needs a recommended answer", lambda d, goal, refund: refund.pop("default"))
    yield case("reject recommended answer that is not yes", "starts with", lambda d, goal, refund: refund.update(default="No."))
    yield case("reject question without an example", "also needs an example", lambda d, goal, refund: goal.pop("example"))
    yield case("reject untitled question in an interview", "needs a title", lambda d, goal, refund: goal.pop("title"))
    yield case("reject unknown kind", "the kind is", lambda d, goal, refund: goal.update(kind="opne"))
    yield case("reject question that shows nothing", "show the answers with", lambda d, goal, refund: refund.pop("path"))
    yield case("accept record that is older than the pictures", None, lambda d, goal, refund: (d.update(id="0013"), refund.pop("path")))
    yield case("reject record that is newer without a picture", "show the answers with", lambda d, goal, refund: (d.update(id="0014"), refund.pop("path")))
    yield case("reject path that leaves out an answer", "path.1 is missing", lambda d, goal, refund: refund["path"].pop("1"))
    yield case("reject path of an answer that does not exist", "path.2 is no answer", lambda d, goal, refund: refund["path"].update({"2": ["x"]}))
    yield case("reject two answers with the same path", "the same path", lambda d, goal, refund: refund["path"].update({"1": refund["path"]["default"]}))
    yield case("reject long step", "more than 60", lambda d, goal, refund: refund["path"].update({"1": ["x" * 61]}))
    yield case("reject empty reason for no picture", "needs the reason", lambda d, goal, refund: goal.update(no_picture=""))
    yield case("reject image without words for it", "needs `alt`", lambda d, goal, refund: refund.update(image={"file": "x.png", "caption": "x"}))
    yield case("reject video without captions", "needs `captions`", lambda d, goal, refund: refund.update(video={"file": "x.mp4", "text": "x", "caption": "x"}))
    yield case("reject eight questions in a round", "at most 7", lambda d, goal, refund: d["question"].extend(dict(goal, id=f"q-{n}") for n in "abcdef"))
    yield case("accept many questions outside an interview", None, lambda d, goal, refund: (d.pop("round"), d["question"].extend(dict(goal, id=f"q-{n}") for n in "abcdef")))

    def by_pdd(d, goal, refund):
        d.pop("round")
        d.update(written_by="pdd")
        refund.update(kind="decision", alternatives=["Fix s07.", "It is right."], asks={"2": [{"name": "why", "label": "Why?"}]})
        refund.pop("default")
        refund.pop("example", None)
        refund["path"] = {"1": ["A"], "2": ["B"]}

    def but(more):
        return lambda d, goal, refund: (by_pdd(d, goal, refund), more(d, refund))
    yield case("accept decision that pdd wrote", None, by_pdd)
    yield case("reject decision that an agent wrote", "say what you recommend", but(lambda d, q: d.pop("written_by")))
    yield case("reject decision with one answer", "two or more", but(lambda d, q: q.update(alternatives=["Fix it."])))
    yield case("reject words for no answer", "asks.3 is no other answer", but(lambda d, q: q.update(asks={"3": []})))
    yield case("reject decision that shows nothing", "show the answers with", but(lambda d, q: q.pop("path")))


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
    for name, data, expect in questionnaire_cases():
        ok &= judge(name, render_questionnaire.problems(data), expect)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
