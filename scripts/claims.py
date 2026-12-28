#!/usr/bin/env python3
"""The table of claims: what the program claims, and how strong the evidence for each claim is (proposal 0020).

    python3 scripts/claims.py run RECORD              collect the evidence in this checkout, and write it to RECORD
    python3 scripts/claims.py table RECORD [--json]   print the table
    python3 scripts/claims.py gate                    collect the evidence, and refuse a table that says something wrong

A row comes from a statement of a unit, from a lemma in its complete.rs, or from a file claims/<name>.toml, whose format is
.pdd/schemas/claims.schema.json. No file names a level. It follows from the kind of evidence:

- a statement that the code promises, and the verifier passes: PROVEN ON CODE;
- a lemma about the spec only: PROVEN ON MODEL, which is a gap;
- a test that passes, and that fails with each planted fault: SAMPLED ON CODE;
- everything else: MISSING, with the reason.

The record holds the hash of the files that each piece of evidence is about. When one of them changes, the evidence is old
and the claim is MISSING until `run` ran again.

A claim with several parts gets no level of its own yet. The rule that combines levels becomes a proved unit, and until then
the table shows each part with its own level.

In a project that uses pdd, this script and the ones that it needs are in .pdd/tools/.

The gate starts as {base}/scripts/claims.py in the candidate, or in a negative control, a directory below .pdd/controls/claims/
with a file control.toml: `expect` is a part of the finding, [files] are files to write into a copy of example_unit/, a small finished project beside this script, and `record` is an
optional record that the table takes in place of a new one. Exit code 0 is pass and 1 is fail. Everything else means that the
gate gave no result.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
sys.dont_write_bytecode = True
import check_statements  # noqa: E402
import rust_shapes  # noqa: E402
from lib import header, project_of, run_verus, strip_rust  # noqa: E402

BASE = project_of(__file__)
EXAMPLE = HERE / "example_unit"  # what the negative controls change

PASS, FAIL, NO_RESULT = 0, 1, 2
PROVEN, MODEL, SAMPLED, MISSING = "PROVEN ON CODE", "PROVEN ON MODEL", "SAMPLED ON CODE", "MISSING"
KINDS = ("proof", "lemma", "test", "missing")
# What the verifier reads. The version of Verus is in a file of its own.
VERIFIED = ("core", "statements", "stage0/pins.toml", ".pdd/tools/pins.toml")
NOT_READ = {"target", "__pycache__", "node_modules", "work", ".git"}
# A test of any package: the directory of the package, the file and the test.
TEST = re.compile(r"((?:[\w-]+/)*)tests/(\w+)\.rs::(\w+)")
LEMMA = re.compile(r"(core/src/\w+/complete\.rs)::(\w+)")


# ---- The files that a person writes ----

def misfits(value, schema, root, at=""):
    """Where `value` does not fit the schema. Only the keywords that claims.schema.json uses; another one is an error."""
    known = {"$schema", "$id", "$defs", "$ref", "title", "description", "type", "additionalProperties", "required",
             "properties", "items", "minItems", "enum", "pattern"}
    if extra := set(schema) - known:
        raise ValueError(f"this script does not know the schema keywords {sorted(extra)}")
    if ref := schema.get("$ref"):
        schema = root["$defs"][ref.removeprefix("#/$defs/")]
    here = at or "the file"
    kind = {"object": dict, "array": list, "string": str}.get(schema.get("type"))
    if kind and not isinstance(value, kind):
        return [f"{here} is no {schema['type']}"]
    if "enum" in schema and value not in schema["enum"]:
        return [f"{here} is {value!r}, and not one of {schema['enum']}"]
    out = []
    if isinstance(value, str) and not re.search(schema.get("pattern", ""), value):
        out.append(f"{here} does not fit {schema['pattern']}")
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            out.append(f"{here} is empty")
        for i, item in enumerate(value, 1):
            out += misfits(item, schema.get("items", {}), root, f"{here} {i}")
    if isinstance(value, dict):
        fields = schema.get("properties", {})
        out += [f"{here} has no field `{name}`" for name in schema.get("required", []) if name not in value]
        for name, item in value.items():
            if name in fields:
                out += misfits(item, fields[name], root, f"{at + '.' if at else ''}{name}")
            elif schema.get("additionalProperties") is False:
                out.append(f"{here} has an unknown field `{name}`")
    return out


def pieces(claim):
    """Every place of a claim that has evidence: its parts and its links."""
    return [*claim["part"], *claim.get("link", [])]


def missing_name(repo, piece):
    """What a piece of evidence names that is not there, or None."""
    if path := piece.get("proof"):
        file = repo / path
        if not (re.fullmatch(r"statements/\w+/\w+\.rs", path) and file.is_file()):
            return f"no such statement: {path}"
        if header(file.read_text()).get("status") != "frozen":
            return f"nobody approved this statement yet: {path}"
    if name := piece.get("lemma"):
        m = LEMMA.fullmatch(name)
        if not m or not (repo / m[1]).is_file() or m[2] not in lemmas(repo / m[1]):
            return f"no such lemma: {name}"
    if name := piece.get("test"):
        m = TEST.fullmatch(name)
        file = repo / name.partition("::")[0]
        if not m or not file.is_file() or not re.search(rf"^#\[test\]\nfn {m[3]}\(", file.read_text(), re.M):
            return f"no such test: {name}"
    for fault in piece.get("fault", []):
        file = repo / fault["file"]
        found = file.read_text().count(fault["old"]) if file.is_file() else 0
        if found != 1:
            return f"the planted fault does not fit: its text occurs {found} times in {fault['file']}"
    return None


def problems(repo, claim, schema):
    """What is wrong with the file of one claim, whatever the evidence says."""
    if out := misfits(claim, schema, schema):
        return out
    parts = [part["name"] for part in claim["part"]]
    out = [f"two parts have the name {name}" for name in sorted({n for n in parts if parts.count(n) > 1})]
    for piece in pieces(claim):
        what = f"part {piece['name']}" if "name" in piece else f"link from {piece['from']} to {piece['to']}"
        kinds = [kind for kind in KINDS if kind in piece]
        if len(kinds) != 1:
            out.append(f"{what}: it needs exactly one of {', '.join(KINDS)}, and has {len(kinds)}")
        elif "fault" in piece and kinds != ["test"]:
            out.append(f"{what}: only a test has planted faults")
        elif reason := missing_name(repo, piece):
            out.append(f"{what}: {reason}")
    for link in claim.get("link", []):
        out += [f"a link names the part {end}, which is not there" for end in (link["from"], link["to"]) if end not in parts]
    # Every part must be connected with the first one, in any direction.
    reached = set(parts[:1])
    for _ in parts:
        reached |= {end for link in claim.get("link", []) if reached & {link["from"], link["to"]} for end in (link["from"], link["to"])}
    out += [f"part {name}: no link says how it fits together with the other parts. Without evidence, write a link with `missing`"
            for name in parts if name not in reached]
    for condition in claim.get("condition", []):
        where = condition.get("where")
        if condition["home"] == "assumed" and where:
            out.append(f"condition '{condition['says']}': nothing checks an assumed condition, so it has no `where`")
        if condition["home"] != "assumed" and not (where and (repo / where).is_file()):
            out.append(f"condition '{condition['says']}': `where` must name the file that checks it")
    return out


def claims(repo):
    """{name: claim} of claims/*.toml, and the problems of the files."""
    schema = json.loads((BASE / ".pdd/schemas/claims.schema.json").read_text())
    good, bad = {}, []
    for path in sorted((repo / "claims").glob("*.toml")):
        try:
            claim = tomllib.loads(path.read_text())
        except tomllib.TOMLDecodeError as e:
            bad.append(f"claims/{path.name}: {e}")
            continue
        found = problems(repo, claim, schema)
        bad += [f"claims/{path.name}: {text}" for text in found]
        if not found:
            good[path.stem] = claim
    return good, bad


# ---- The evidence ----

def digest(repo, names):
    """The hash of all files below `names`."""
    sha = hashlib.sha256()
    for name in names:
        top = repo / name
        files = [top] if top.is_file() else sorted(p for p in top.rglob("*") if p.is_file())
        for file in files:
            path = file.relative_to(repo)
            if not NOT_READ & set(path.parts):
                sha.update(f"{path}\0{hashlib.sha256(file.read_bytes()).hexdigest()}\n".encode())
    return sha.hexdigest()


def hashes(repo):
    """The hashes of what the verifier reads, and of what a test can read: the whole project, without the state of a run. A file
    too many only makes evidence old too early."""
    names = sorted(p.name for p in repo.iterdir() if p.name not in NOT_READ | {"plan"})
    return {"verified": digest(repo, VERIFIED), "tested": digest(repo, names)}


def test_key(piece):
    """A test together with its faults: other faults are other evidence."""
    return hashlib.sha256(json.dumps([piece["test"], piece.get("fault", [])], sort_keys=True).encode()).hexdigest()


def cargo_test(tree, target, name):
    """"pass" or "fail" for one test, or the reason why it did not run."""
    package, file, test = TEST.fullmatch(name).groups()
    locked = ["--locked"] if (tree / "Cargo.lock").is_file() else []
    r = subprocess.run(["cargo", "test", *locked, "--manifest-path", f"{package}Cargo.toml", "--test", file, "--", "--exact", test], cwd=tree,
                       env={**os.environ, "CARGO_TARGET_DIR": str(target)}, stdin=subprocess.DEVNULL, capture_output=True,
                       text=True, errors="replace")
    if r.returncode == 0 and "1 passed; 0 failed" in r.stdout:
        return "pass"
    if r.returncode == 101 and "0 passed; 1 failed" in r.stdout:
        return "fail"
    return "it did not run: " + "\n".join((r.stderr + r.stdout).splitlines()[-15:])


def run_test(tree, target, piece):
    """The evidence that one test gives in `tree`, a copy that this function may change."""
    found = {"test": piece["test"], "result": cargo_test(tree, target, piece["test"]), "faults": []}
    for fault in piece.get("fault", []) if found["result"] == "pass" else []:
        file = tree / fault["file"]
        text = file.read_text()
        try:
            file.write_text(text.replace(fault["old"], fault["new"]))
            result = cargo_test(tree, target, piece["test"])
        finally:
            file.write_text(text)
        found["faults"].append({"says": fault["says"], "result": result})
    return found


def run(repo):
    """Collect the evidence: verify the core once, and run each test that a claim names, also with its planted faults."""
    good, _ = claims(repo)
    tests = {test_key(piece): piece for claim in good.values() for piece in pieces(claim) if "test" in piece}
    record = {**hashes(repo), "tests": {}}
    with ThreadPoolExecutor(1) as other:
        verifier = other.submit(run_verus, repo)
        with tempfile.TemporaryDirectory(prefix="pdd-claims-") as tmp:
            tree = Path(tmp) / "tree"
            if tests:
                shutil.copytree(repo, tree, symlinks=True, ignore=lambda _, names: NOT_READ & set(names))
            # Not the target directory of the checkout: a build with a fault must never be where a person starts `pdd`.
            for key, piece in tests.items():
                record["tests"][key] = run_test(tree, Path(tmp) / "target", piece)
        record["verifier"] = verifier.result()[0]
    return record


# ---- The levels ----

def level(repo, piece, record, now):
    """The level of one piece of evidence, and why it is not higher. `now` holds the hashes of the files as they are."""
    if "missing" in piece:
        return MISSING, piece["missing"]
    if "test" in piece:
        found = record["tests"].get(test_key(piece))
        if record["tested"] != now["tested"] or found is None:
            return MISSING, "the evidence is old: the code changed after it"
        if found["result"] != "pass":
            return MISSING, "the test does not pass"
        if not found["faults"]:
            return MISSING, "nothing shows that this test can fail"
        quiet = [fault["says"] for fault in found["faults"] if fault["result"] != "fail"]
        return (MISSING, f"the test does not find a planted fault: {quiet[0]}") if quiet else (SAMPLED, None)
    if record["verified"] != now["verified"]:
        return MISSING, "the evidence is old: the code changed after it"
    if record["verifier"] != "pass":
        return MISSING, "the verifier does not pass"
    if "lemma" in piece:
        return MODEL, "the proof is about the spec, not about the code"
    promise = promises(repo, piece["proof"])
    return (PROVEN, None) if promise["code"] else (MISSING, "the code does not promise this statement")


def is_weaker(one, other):
    """Whether a level is lower than another one. A proof about the model and a test of the code do not compare."""
    order = {MISSING: (0, 0), MODEL: (2, 1), SAMPLED: (1, 2), PROVEN: (2, 2)}
    return one != other and all(a <= b for a, b in zip(order[one], order[other]))


def lemmas(path):
    """{name: its comment} of the public lemmas in a file, without the one that only says that the statements are complete."""
    found = re.findall(r"((?:^///.*\n)*)^pub proof fn (\w+)", path.read_text(), re.M)
    words = {name: " ".join(re.sub(r"^/// ?", "", comment, flags=re.M).split()) for comment, name in found}
    return {name: text for name, text in words.items() if name != "statements_determine_spec"}


def needs(code, name):
    """The `requires` of a function or a lemma, as one line of text, or None."""
    m = re.search(rf"\bpub\s+(?:proof\s+)?fn\s+{name}\s*\(", code)
    after = code[rust_shapes.closing(code, m.end() - 1):]
    found = re.search(r"\brequires\b(.*?)\bensures\b", after[:after.index("\n{")], re.S)
    return " ".join(found[1].split()).rstrip(",") if found else None


def given(text):
    """A `requires` as the conditions of a row. Nothing here shows who keeps it true."""
    return [{"says": text, "home": "assumed"}] if text else []


def promises(repo, statement):
    """Which spec function a statement is about, and which function of the code ensures it."""
    _, unit, file = statement.split("/")
    spec = check_statements.statement_targets(repo, unit).get(file.removesuffix(".rs"))
    out = {"spec": f"core/src/{unit}/spec.rs::{spec}" if spec else None, "code": None, "requires": None}
    for path in sorted((repo / "core/src" / unit).glob("*.rs")) if spec else []:
        name = spec.removeprefix("spec_")
        code = strip_rust(path.read_text())
        if not re.search(rf"\bpub\s+fn\s+{name}\s*\(", code):
            continue
        gaps = check_statements.check_implementation(repo, unit, path.relative_to(repo), name)
        if not any(gap.endswith((f"does not ensure {file.removesuffix('.rs')}", "ensures ...`")) for gap in gaps):
            out["code"] = f"{path.relative_to(repo)}::{name}"
        out["requires"] = needs(code, name)
    return out


def table(repo, record):
    """Every claim as a row, and what the gate must refuse."""
    good, findings = claims(repo)
    rows, now = [], hashes(repo)
    for path in sorted((repo / "statements").glob("*/*.rs")):
        name = str(path.relative_to(repo))
        head, promise = header(path.read_text()), promises(repo, name)
        found, why = level(repo, {"proof": name}, record, now)
        rows.append({"claim": head.get("claim"), "source": head.get("source"), "unit": path.parent.name, "level": found, "why": why,
                     "approved": head.get("status") == "frozen", "spec": promise["spec"], "proof": name, "code": promise["code"],
                     "conditions": given(promise["requires"])})
    for path in sorted((repo / "core/src").glob("*/complete.rs")):
        code = strip_rust(path.read_text())
        for name, words in lemmas(path).items():
            piece = {"lemma": f"{path.relative_to(repo)}::{name}"}
            found, why = level(repo, piece, record, now)
            rows.append({"claim": words or name.replace("_", " "), "unit": path.parent.name, "level": found, "why": why,
                         "proof": piece["lemma"], "conditions": given(needs(code, name))})
    for name, claim in good.items():
        shown = []
        for piece in pieces(claim):
            found, why = level(repo, piece, record, now)
            evidence = next(piece[kind] for kind in KINDS if kind in piece)
            what = piece.get("name") or f"{piece['from']} to {piece['to']}"
            shown.append({"part": what, "says": piece["says"], "level": found, "why": why, "evidence": evidence})
        row = {"claim": claim["claim"], "source": claim["source"], "file": f"claims/{name}.toml", "parts": shown,
               "conditions": claim.get("condition", [])}
        if len(shown) == 1:
            row |= {"level": shown[0]["level"], "why": shown[0]["why"]}
        elif gap := next((p for p in shown if p["level"] == MISSING), None):
            row |= {"level": MISSING, "why": f"{gap['part']}: {gap['why']}"}
        else:
            row |= {"level": None, "why": "no program combines the levels of the parts yet"}
        if lowered := claim.get("lowered"):
            if not all(is_weaker(lowered["to"], p["level"]) for p in shown):
                findings.append(f"claims/{name}.toml: `lowered` says {lowered['to']}, which is not lower than the evidence")
            else:
                row |= {"level": lowered["to"], "why": f"a person lowered it: {lowered['reason']}"}
        rows.append(row)
        findings += [f"claims/{name}.toml: {p['part']}: {p['why']}" for p in shown
                     if p["level"] == MISSING and not any(piece.get("missing") == p["evidence"] for piece in pieces(claim))]
    return rows, findings


def show(rows):
    for row in rows:
        print(f"{row['level'] or 'NOT COMBINED'}  {row['claim']}")
        if row["why"]:
            print(f"    {row['why']}")
        if row.get("approved") is False:
            print("    nobody approved this statement yet")
        for name in ("source", "spec", "proof", "code"):
            if row.get(name):
                print(f"    {name}: {row[name]}")
        for part in row.get("parts", []):
            print(f"    {part['part']}: {part['level']}. {part['says']}\n        {part['why'] or part['evidence']}")
        for condition in row["conditions"]:
            print(f"    given ({condition['home']}): {condition['says']}")
    counts = {name: sum(row["level"] == name for row in rows) for name in (PROVEN, MODEL, SAMPLED, MISSING, None)}
    print(", ".join(f"{n} {name or 'not combined'}" for name, n in counts.items() if n))


# ---- The gate ----

def refused(repo, record=None):
    """The findings of the gate, after it printed the table."""
    _, findings = claims(repo)
    if not findings:
        rows, findings = table(repo, record or run(repo))
        show(rows)
    for finding in findings:
        print(f"FAIL  {finding}")
    return findings


def control(case):
    want = tomllib.loads((case / "control.toml").read_text())
    with tempfile.TemporaryDirectory(prefix="pdd-control-") as tmp:
        repo = Path(tmp) / "repo"
        shutil.copytree(EXAMPLE, repo)
        shutil.rmtree(repo / "claims")
        if (BASE / "rust-toolchain.toml").is_file():
            shutil.copy(BASE / "rust-toolchain.toml", repo)
        for name, text in want["files"].items():
            (repo / name).parent.mkdir(parents=True, exist_ok=True)
            (repo / name).write_text(text)
        findings = refused(repo, want.get("record"))
    if not findings:
        return PASS
    if any(want["expect"] in finding for finding in findings):
        return FAIL
    print("the gate refused the control for another reason than the one that it names")
    return NO_RESULT


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    step = parser.add_subparsers(dest="step", required=True)
    step.add_parser("run").add_argument("record", type=Path)
    shown = step.add_parser("table")
    shown.add_argument("record", type=Path)
    shown.add_argument("--json", action="store_true")
    step.add_parser("gate")
    args = parser.parse_args()
    here = Path.cwd().resolve()
    if args.step == "run":
        args.record.write_text(json.dumps(run(here), indent=2) + "\n")
        return PASS
    if args.step == "table":
        rows, findings = table(here, json.loads(args.record.read_text()))
        print(json.dumps(rows, indent=2)) if args.json else show(rows)
        for finding in findings:
            print(f"FAIL  {finding}", file=sys.stderr)
        return FAIL if findings else PASS
    # Decided by the place, not by what the directory holds: a candidate cannot pass for a control.
    if (BASE / ".pdd" / "controls") in here.parents:
        return control(here)
    return FAIL if refused(here) else PASS


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:  # Python exits with 1 on an exception, which would read as fail.
        print(f"the gate crashed: {e!r}")
        sys.exit(NO_RESULT)
