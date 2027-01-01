#!/usr/bin/env python3
"""Check one step of a unit for the driver (proposal 0014, sections "The steps of a unit" and 4).

    python3 {base}/scripts/unit_gate.py spec|statements|attack|kill|code

The driver starts this file from a clean checkout of the commit where the unit started, the directory {base}. The
working directory is the candidate, a clone at the commit of the step. PDD_UNIT holds the id of the unit, and
PDD_STEP_BASE the commit that the step started from. Or the working directory is a negative control, a directory below
{base}/.pdd/controls/. A session runs the same command on the script of its own folder, to check its work before it ends.

What each step must show:

- spec: for each function f of the unit file there is a `spec_f` and a golden case that calls it. The spec names every
  requirements file, defines no executable function, and verifies. When a requirements file comes from an interview, a comment
  of the spec names each number in it, and the name of each type is made of words of glossary.toml. The gate prints what the
  spec leaves open: a comment with `OPEN` and the number, or `NEW WORD` and the type.
- statements: each one has the right shape, there are at most ten, and they hold for the spec.
- attack: there is a new mutant since the step started (in a session's folder every mutant counts as new), and each new one is judged `killed` or `survivor`. So each one differs from the spec at its
  input. Survivors are allowed, and the gate prints them.
- kill: every mutant, red team and mechanical, is killed or proved equal to the spec, and the statements still hold for the
  spec. The gate then prints a line `rejects: STATEMENT MUTANT` for each statement that rejects a mutant of the red team.
- code: every function ensures every statement about it, the whole crate verifies, and each mutant of the code that
  verifies is explained by `statements_determine_spec`.

The first four steps look at the unit alone, with the units that its spec uses. In the steps before "kill", the proofs in
complete.rs may be broken, because they use the statements, so these steps leave that file out.

What this does not show: that the spec says what the requirements mean. A number in a comment shows only that the writer did
not forget the requirement.

In a project that uses pdd, this script and the ones that it needs are in .pdd/tools/.

A negative control is a file control.toml. It changes the finished unit in example_unit/, beside this script, so it works in every
project:

    unit = "library"                # the id of the unit in example_unit/
    expect = "a part of the finding"
    [files]                         # files to write into a copy of example_unit/
    "plan/units/library.toml" = "..."
    [[edit]]                        # changes, each at a text that occurs once
    file = "..."
    old = "..."
    new = "..."

Exit code 0 is pass and 1 is fail. Everything else means that the gate gave no result. A control that fails for another
reason than the expected one, or whose edit does not fit any more, exits with 2.
"""

import contextlib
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
import gate_axioms  # noqa: E402
import judge_mutant  # noqa: E402
from lib import project_of, run_verus, strip_rust  # noqa: E402

BASE = project_of(__file__)
EXAMPLE = HERE / "example_unit"  # what the negative controls change

PASS, FAIL, NO_RESULT = 0, 1, 2
JOBS = 4


class Unit:
    def __init__(self, repo, ident, before=BASE):
        file = tomllib.loads((repo / "plan" / "units" / f"{ident}.toml").read_text())
        self.repo = repo
        self.before = before  # the project before the step, when no commit says it
        self.directory = repo / file["directory"]
        self.name = self.directory.name
        self.functions = file["functions"]
        self.requirements = file["requirements"]
        if self.directory.parent != repo / "core" / "src":
            raise ValueError("the scripts know only units in core/src/")

    def mutants(self):
        return sorted((self.repo / "mutants" / self.name).glob("*.rs"))


def write_lists(repo, directory):
    """Write the two lists of the driver: the files of the unit, and the statements of every unit."""
    if directory.is_dir():
        names = sorted(p.stem for p in directory.glob("*.rs") if p.name != "mod.rs")
        modules = "".join(f"pub mod {n};\n" for n in names)
        (directory / "mod.rs").write_text(f"use vstd::prelude::*;\n\n{modules}\nverus! {{\n}} // verus!\n")
    check_statements.wire(repo)


@contextlib.contextmanager
def alone(unit, keep):
    """A copy of the crate with the unit alone: only the files `keep` of its directory, and its statements if named."""
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        shutil.copytree(unit.repo, work, ignore=shutil.ignore_patterns(".git", "target", "mutants"))
        directory = work / "core" / "src" / unit.name
        for path in directory.iterdir():
            if path.stem not in keep:
                path.unlink() if path.is_file() else shutil.rmtree(path)
        (directory / "mod.rs").unlink(missing_ok=True)
        if "statements" not in keep:
            shutil.rmtree(work / "statements" / unit.name, ignore_errors=True)
        write_lists(work, directory)
        judge_mutant.keep_one_unit(work, unit.name)
        yield work


def verify(unit, keep):
    with alone(unit, keep) as work:
        status, out = run_verus(work)
    if status == "pass":
        return []
    return [f"it does not verify ({status}):\n{out[-1500:]}"]


def numbers_and_words(unit, text, code):
    """What is missing in a spec whose requirements come from an interview (proposal 0014, section 6)."""
    files = [tomllib.loads((unit.repo / r).read_text()) for r in unit.requirements if re.fullmatch(r"requirements/.*\.toml", r)]
    if not files:
        return []
    comments = re.findall(r"//.*", text)
    findings = []
    for number in [r["id"] for file in files for r in file["requirement"]]:
        named = [c for c in comments if re.search(rf"\b{number}\b", c)]
        if not named:
            findings.append(f"spec.rs: no comment names the requirement {number}")
        for c in (c for c in named if re.search(rf"\bOPEN\b.*\b{number}\b", c)):
            print(f"left open: {c}")
    glossary = tomllib.loads((unit.repo / "glossary.toml").read_text())
    words = "|".join(re.escape(t["word"].replace(" ", "").lower()) for t in glossary["term"])
    for name in re.findall(r"\b(?:struct|enum|type|union|trait)\s+(\w+)", code):
        if re.fullmatch(f"(?:{words})+", name.replace("_", "").lower()):
            continue
        new = [c for c in comments if re.search(rf"\bNEW WORD\b.*\b{name}\b", c)]
        if new:
            print(f"not in the glossary: {new[0]}")
        else:
            findings.append(f"spec.rs: the type {name} is not made of words of glossary.toml")
    return findings


def spec(unit):
    text = (unit.directory / "spec.rs").read_text() if (unit.directory / "spec.rs").exists() else ""
    code = strip_rust(text)
    findings = []
    golden = re.split(r"\bproof\s+fn\s+(?=golden_)", code)[1:]
    for f in unit.functions:
        if not re.search(rf"\bpub\s+open\s+spec\s+fn\s+spec_{f}\s*[(<]", code):
            findings.append(f"spec.rs: no `pub open spec fn spec_{f}`")
        elif not any(re.search(rf"\bspec_{f}\s*\(", case) for case in golden):
            findings.append(f"spec.rs: no golden case calls spec_{f}")
    for path in unit.requirements:
        if path not in text:
            findings.append(f"spec.rs: does not name its source {path}")
    findings += numbers_and_words(unit, text, code)
    for line in code.splitlines():
        if re.search(r"\bfn\s+\w+", line) and not re.search(r"\b(spec|proof)\s+fn\b", line) and "spec_fn" not in line:
            findings.append(f"spec.rs: an executable function: {line.strip()}")
    return findings or verify(unit, {"spec"})


def statements(unit):
    findings = check_statements.check(unit.repo, unit.name)
    return findings or verify(unit, {"spec", "statements"})


def judge_all(unit, paths):
    """[(path, verdict, the statement that rejects it or None)]. A file that the judge refuses gets its reason as the verdict.

    A broken proof anywhere in the copy would make every verdict unknown, so complete.rs is not in it."""
    def one(path):
        try:
            result = judge_mutant.judge(work, unit.name, path)
            return path, result["verdict"], result.get("killed_by")
        except SystemExit as why:
            return path, f"refused: {why}", None

    with alone(unit, {"spec", "statements"}) as work, ThreadPoolExecutor(JOBS) as pool:
        return list(pool.map(one, paths))


def attack(unit):
    def is_new(path):
        name, commit = path.relative_to(unit.repo), os.environ.get("PDD_STEP_BASE")
        if commit and unit.before == BASE:
            old = subprocess.run(["git", "cat-file", "blob", f"{commit}:{name}"], cwd=unit.repo, capture_output=True)
            return old.returncode != 0 or old.stdout != path.read_bytes()
        old = unit.before / name
        return unit.before == unit.repo or not old.exists() or old.read_bytes() != path.read_bytes()

    new = [p for p in unit.mutants() if is_new(p)]
    if not new:
        return [f"mutants/{unit.name}/: no new mutant"]
    findings = []
    for path in new:
        for field in ("idea", "why-wrong"):
            if not re.search(rf"^// pdd-{field}: \S", path.read_text(), re.M):
                findings.append(f"{path.name}: header pdd-{field} is missing")
    for path, verdict, _ in judge_all(unit, new):
        print(f"{verdict}: {path.stem}")
        if verdict not in ("killed", "survivor"):
            findings.append(f"{path.name}: {verdict}")
    return findings


def kill(unit):
    findings = check_statements.check(unit.repo, unit.name)
    judged = judge_all(unit, unit.mutants())
    findings += [f"{path.name}: {verdict}" for path, verdict, _ in judged if verdict != "killed"]
    findings = findings or verify(unit, {"spec", "statements", "complete"})
    findings = findings or script("run_mutants.py", "--repo", unit.repo, "--unit", unit.name)
    if not findings:
        # For the page where the owner approves the statements: one mutant for each statement that rejects one. These lines
        # come last, because the driver keeps only the end of the output.
        for statement, path in sorted({by: path for path, _, by in reversed(judged)}.items()):
            print(f"rejects: {statement} {path.relative_to(unit.repo)}")
    return findings


def code(unit):
    pairs = []
    for f in unit.functions:
        found = [p for p in sorted(unit.directory.glob("*.rs"))
                 if p.stem not in ("spec", "complete", "mod") and re.search(rf"\bpub\s+fn\s+{f}\s*[(<]", strip_rust(p.read_text()))]
        if len(found) != 1:
            return [f"`pub fn {f}` is in {len(found)} files of the unit, not in one"]
        pairs.append((found[0].relative_to(unit.repo).as_posix(), f))
    findings = check_statements.check(unit.repo, unit.name)
    findings += check_statements.check_implementations(unit.repo, unit.name, pairs)
    if not findings:
        status, out = run_verus(unit.repo)
        findings = [] if status == "pass" else [f"the crate does not verify ({status}):\n{out[-1500:]}"]
    for path in sorted({path for path, _ in pairs}):
        findings = findings or script("mutate_code.py", path, "--repo", unit.repo, "--unit", unit.name)
    return findings


def script(name, *args):
    r = subprocess.run([sys.executable, str(HERE / name), *map(str, args)], capture_output=True, text=True)
    print(r.stderr[-1500:])
    if r.returncode == 0:
        return []
    if r.returncode != 1 or "Traceback" in r.stderr:
        raise RuntimeError(f"{name} crashed: {r.stderr[-1500:]}")
    return [f"{name}:\n{r.stdout[-1500:]}"]


STEPS = {"spec": spec, "statements": statements, "attack": attack, "kill": kill, "code": code}


def run(step, repo, ident, before=BASE):
    # No step may use a proof shortcut, also in a file that the step itself leaves out of the verification.
    return gate_axioms.check(repo, None) or STEPS[step](Unit(repo, ident, before))


def control(step, directory):
    case = tomllib.loads((directory / "control.toml").read_text())
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp) / "tree"
        shutil.copytree(EXAMPLE, tree)
        for name, text in case.get("files", {}).items():
            (tree / name).parent.mkdir(parents=True, exist_ok=True)
            (tree / name).write_text(text)
        for edit in case.get("edit", []):
            text = (tree / edit["file"]).read_text()
            if text.count(edit["old"]) != 1:
                print(f"{edit['file']}: the text of the edit is there {text.count(edit['old'])} times")
                return NO_RESULT
            (tree / edit["file"]).write_text(text.replace(edit["old"], edit["new"]))
        findings = run(step, tree, case["unit"], EXAMPLE)
    print("\n".join(findings))
    if not findings:
        return PASS
    return FAIL if any(case["expect"] in f for f in findings) else NO_RESULT


def main(args):
    if len(args) != 1 or args[0] not in STEPS:
        print(__doc__)
        return NO_RESULT
    here = Path.cwd().resolve()
    # Decided by the place, as in local_gate.py: a candidate cannot pass for a control.
    if (BASE / ".pdd" / "controls") in here.parents:
        return control(args[0], here)
    if here == BASE:
        # A session tries its own work. The driver writes these lists after it, and ignores what the session does to them.
        write_lists(here, Unit(here, os.environ["PDD_UNIT"]).directory)
    findings = run(args[0], here, os.environ["PDD_UNIT"])
    print("\n".join(findings) or "pass")
    return FAIL if findings else PASS


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Exception as e:  # Python exits with 1 on an exception, which would read as fail.
        print(f"the gate crashed: {e!r}")
        sys.exit(NO_RESULT)
