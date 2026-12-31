#!/usr/bin/env python3
"""Set up projects with `pdd init`, and check what a user gets (proposals 0021 and 0022).

    PDD=path/to/pdd python3 stage0/try_template.py

Without PDD, it builds the program. It also builds a later version from the last commit. It checks:

- for each combination of the parts, the project has exactly the files that FILES names, and no link;
- a project with proofs verifies with the Verus that its own files install. VERUS can name an installed one, to save time;
- the gates are the ones of this repository. In a project without a unit they refuse each example of bad work, and they
  accept a good unit;
- the jobs for GitLab run in gitlab-ci-local, which also knows the schema of GitLab. This needs npm, rsync, ffmpeg and CHROME;
- `pdd update` of a later version brings the new texts, keeps the changes of the user, and never touches the user's own files.

Exit code 0 is pass and 1 is fail.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
STEPS = ("spec", "statements", "attack", "kill", "code")
TOOLS = ("check_statements.py", "claims.py", "gate_approved.py", "gate_axioms.py", "install_verus.sh", "judge_mutant.py", "lib.py", "mutate_code.py",
         "mutate_spec.py", "pins.toml", "run_mutants.py", "rust_shapes.py", "unit_gate.py")
JOBS = 4


def below(place, pattern, to=None):
    """The committed files here that match, with the path that they have in a project."""
    out = subprocess.run(["git", "-C", str(HERE), "ls-files", "-z", f":(glob){place}/{pattern}"], capture_output=True, text=True, check=True)
    return [(to or place) + f.removeprefix(place) for f in out.stdout.split("\0") if f]


# Which answer brings which files.
FILES = {
    None: [".gitignore", "pdd.toml", "test.sh", ".pdd/run_tests.sh", ".pdd/files.toml", ".pdd/rules.md", ".pdd/repairs.toml", ".pdd/gates/tests.toml",
           *(f".pdd/controls/tests/broken-file/{name}" for name in ("content", "expect", "path"))],
    "proofs": ["Cargo.toml", "core/Cargo.toml", "core/src/lib.rs", "core/src/statements.rs", "rust-toolchain.toml", "trusted.toml",
               *(f".pdd/gates/unit-{step}.toml" for step in STEPS), ".pdd/gates/claims.toml", *below(".pdd/controls", "unit-*/**/*"),
               *below(".pdd/controls", "claims/**/*"),
               ".pdd/gates/approved.toml", *below("template/.pdd/controls/approved", "**/*", ".pdd/controls/approved"), ".pdd/schemas/claims.schema.json",
               *(f".pdd/tools/{name}" for name in TOOLS), *below("scripts/example_unit", "**/*", ".pdd/tools/example_unit")],
    "gitlab": [".pdd/ci_setup.sh", ".pdd/tools/install_pdd.sh", ".gitlab-ci.yml", ".gitlab/pdd.yml", ".gitlab/merge_request_templates/Default.md"],
    "github": [".pdd/ci_setup.sh", ".pdd/tools/install_pdd.sh", ".github/pull_request_template.md", ".github/workflows/pdd.yml",
               ".github/workflows/progress.yml", ".pdd/tools/ci_progress.py"],
    "visible": ["trusted.toml", "evidence/.gitignore", ".pdd/gates/shown.toml", *below("stage0/controls/shown", "**/*", ".pdd/controls/shown"),
                *(f".pdd/tools/{name}" for name in ("lib.py", "pins.toml", "gate_shown.py", "evidence.py", "page_check/check.mjs", "page_check/package.json",
                                                    "page_check/package-lock.json", "page_check/picture.mjs", "page_check/record_output.mjs",
                                                    "page_check/video.mjs"))],
    "github and visible": [".github/workflows/evidence.yml"],
}
SYSTEMS = ("github", "gitlab", "none")
NEW = "<!-- of the new version -->\n"
VISIBLE = "src/pages/ public/"


def run(*command, at):
    """The output of a command, which must succeed."""
    r = subprocess.run([str(c) for c in command], cwd=at, stdin=subprocess.DEVNULL, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"FAIL  {' '.join(map(str, command))} ended with {r.returncode}:\n{(r.stdout + r.stderr)[-3000:]}")
    return r.stdout + r.stderr


def commit(repo, message):
    run("git", "add", "-A", at=repo)
    run("git", "-c", "user.name=stage0", "-c", "user.email=stage0@invalid", "commit", "-q", "--allow-empty", "-m", message, at=repo)


def program():
    """The program pdd, built from this checkout when nobody names one."""
    if "PDD" in os.environ:
        return os.environ["PDD"]
    run("cargo", "build", "-q", "--locked", "-p", "pdd-driver", at=HERE)
    return str(HERE / os.environ.get("CARGO_TARGET_DIR", "target") / "debug/pdd")


def set_up(pdd, place, answers):
    """A new project with a small test, after `pdd init` with these parts."""
    project = new_project(place, {"test.sh": "[ ! -e broken ] || { echo the file broken is here; exit 1; }\n"})
    (project.parent / "broken").write_text("x\n")
    parts = ["--ci", next(ci for ci in SYSTEMS if answers[ci]), *(["--proofs"] if answers["proofs"] else []),
             *(part for path in VISIBLE.split() if answers["visible"] for part in ("--visible", path))]
    said = run(pdd, "init", "--test", "sh {base}/test.sh", "--broken", project.parent / "broken", "--as", "broken",
               "--says", "the file broken is here", "--time-zone", "UTC", *parts, at=project)
    if json.loads(said)["not_written"] or json.loads(said)["warnings"]:
        raise SystemExit(f"FAIL  pdd init is not content with a new project:\n{said}")
    return project


def new_project(place, files=None):
    """A git repository of a user, with these files."""
    place.mkdir()
    run("git", "init", "-q", at=place)
    for name, text in (files or {}).items():
        (place / name).write_text(text)
    commit(place, "the project before pdd")
    return place


def files_of(project):
    return sorted(str(p.relative_to(project)) for p in project.rglob("*")
                  if (p.is_symlink() or not p.is_dir()) and ".git" not in p.relative_to(project).parts)


def check_files(project, answers):
    """What is wrong with the files of a new project."""
    want = sorted({f for names, files in FILES.items() if all(answers[n] for n in (names or "").split(" and ") if n) for f in files})
    found = files_of(project)
    problems = [f"{f} is missing" for f in want if f not in found] + [f"{f} is not on the list" for f in found if f not in want]
    for name in found:
        if (project / name).is_symlink():
            problems.append(f"{name} is a link")
    trusted = tomllib.loads((project / "trusted.toml").read_text()) if (project / "trusted.toml").exists() else {}
    if trusted != ({"allow": []} if answers["proofs"] else {}) | ({"shown": {"paths": VISIBLE.split()}} if answers["visible"] else {}):
        problems.append(f"trusted.toml holds {trusted}")
    return problems


def verify(project, tmp):
    """What is wrong with the core of a new project. The project installs its own verifier, and later steps use it."""
    if "VERUS" not in os.environ:
        run("bash", ".pdd/tools/install_verus.sh", tmp / "verus", at=project)
        os.environ["VERUS"] = str(tmp / "verus/verus-x86-linux/verus")
    out = run(os.environ["VERUS"], "--crate-type=lib", "--crate-name=pdd_core", "--no-cheating", "core/src/lib.rs", at=project)
    run("cargo", "metadata", "--no-deps", "--format-version", "1", at=project)
    return [] if re.search(r"verification results:: \d+ verified, 0 errors", out) else [f"the core does not verify:\n{out[-1000:]}"]


def check_gates(project):
    """What is wrong with the gates in a new project, which has no unit: they must refuse all their examples."""
    problems, controls = [], []
    for path in sorted((project / ".pdd/gates").glob("*.toml")):
        gate = tomllib.loads(path.read_text())
        if path.stem == "tests":  # `pdd init` tried it.
            continue
        controls += [(path.stem, gate["command"], c) for c in gate["negative_controls"]]
        if path.stem in ("shown", "approved"):  # Here, gates of stage 0 do this.
            continue
        ours = tomllib.loads((HERE / ".pdd/gates" / path.name).read_text().replace("{base}/scripts/", "{base}/.pdd/tools/"))
        ours["harmless"] = gate.get("harmless")  # What no unit reads differs in each project.
        if path.stem == "claims":  # A project has other kinds of tasks, and other files.
            ours |= {"kinds": gate["kinds"], "inputs": gate["inputs"]}
        if {"harmless": None} | gate != ours:
            problems.append(f".pdd/gates/{path.name} is not the one that this repository uses")

    def refused(control):
        gate, command, name = control
        r = subprocess.run([c.replace("{base}", str(project)) for c in command], cwd=project / f".pdd/controls/{gate}/{name}",
                           capture_output=True, text=True)
        return [] if r.returncode == 1 else [f"{gate}: {name} ended with {r.returncode}:\n{(r.stdout + r.stderr)[-1000:]}"]

    with ThreadPoolExecutor(JOBS) as pool:
        return problems + [p for found in pool.map(refused, controls) for p in found]


def check_unit(project):
    """What is wrong when the project gets a good unit of its own: the gate of each step must accept it, and the one for claims."""
    shutil.copytree(project / ".pdd/tools/example_unit", project, dirs_exist_ok=True)

    def accepted(step):
        own = shutil.copytree(project, project.parent / f"unit-{step}")  # each step writes the lists of the unit
        command = ["claims.py", "gate"] if step == "claims" else ["unit_gate.py", step]
        r = subprocess.run([sys.executable, f".pdd/tools/{command[0]}", command[1]], cwd=own, env={**os.environ, "PDD_UNIT": "library"},
                           capture_output=True, text=True)
        return [] if r.returncode == 0 else [f"{step} ended with {r.returncode}:\n{(r.stdout + r.stderr)[-1000:]}"]

    with ThreadPoolExecutor(JOBS) as pool:
        return [p for found in pool.map(accepted, (*STEPS, "claims")) for p in found]


def check_approved(project):
    """What is wrong with the changes of approved text that the gate must accept: the driver finishes a unit, and a person reopens it."""
    repo = project.parent / "approved"
    run("git", "init", "-q", repo, at=project)
    shutil.copytree(project / ".pdd/tools/example_unit", repo, dirs_exist_ok=True)
    problems = []
    for old, new in (("frozen", "provisional"), ("provisional", "frozen"), ("frozen", "reopened"), ("reopened", "red")):
        if new != "provisional":
            base = run("git", "rev-parse", "HEAD", at=repo).strip()
        for path in (repo / "statements").rglob("*.rs"):
            path.write_text(path.read_text().replace(f"// pdd-status: {old}\n", f"// pdd-status: {new}\n"))
        commit(repo, new)
        if new != "provisional":
            r = subprocess.run([sys.executable, project / ".pdd/tools/gate_approved.py"], cwd=repo, env={**os.environ, "PDD_STEP_BASE": base},
                               capture_output=True, text=True)
            problems += [] if r.returncode == 0 else [f"from {old} to {new} ended with {r.returncode}:\n{(r.stdout + r.stderr)[-1000:]}"]
    return problems


def check_shown(project):
    """What is wrong with the evidence of a visible change, from the commit to the text of the comment."""
    commit(project, "the files of pdd")
    base = run("git", "rev-parse", "HEAD", at=project).strip()
    env = {**os.environ, "PDD_STEP_BASE": base}

    def gate():
        return subprocess.run([sys.executable, ".pdd/tools/gate_shown.py", "gate"], cwd=project, env=env, capture_output=True).returncode

    (project / "src/pages").mkdir(parents=True)
    (project / "src/pages/home.txt").write_text("Welcome")
    commit(project, "a new page")
    problems = [] if gate() == 1 else ["a visible change without evidence passed"]
    (project / "evidence/home.sh").write_text("#!/bin/bash\n# Show the page.\ncat src/pages/home.txt\ncp src/pages/home.txt evidence/home.png\n")
    commit(project, "say how it is shown\n\nShown-By: evidence/home.sh")
    problems += [] if gate() == 0 else ["a visible change with evidence did not pass"]
    out = project.parent / f"{project.name}-evidence"
    run(sys.executable, ".pdd/tools/evidence.py", "make", "--base", base, out, at=project)
    if sorted(p.name for p in out.iterdir()) != ["below.json", "home.png", "index.json"] or "Welcome" not in (out / "index.json").read_text():
        problems.append("the script left no evidence")
    if run("git", "status", "--porcelain", at=project):
        problems.append("git sees a file that the script made")
    return problems


def add(path, text):
    path.write_text(path.read_text() + text)


def newer_program(tmp):
    """The program pdd of a later version, where three files of the template are different."""
    source = tmp / "source"
    run("git", "clone", "-q", HERE, source, at=HERE)
    text = source / ".github/pull_request_template.md"  # The template links to this file.
    text.write_text(NEW + text.read_text())
    add(source / "stage0/pins.toml", f"# {NEW}")
    add(source / "template/.pdd/ci_setup.sh", f"# {NEW}")
    for name in ("driver/Cargo.toml", "Cargo.lock"):
        path = source / name
        path.write_text(re.sub(r'(name = "pdd-driver"\nversion = )"[^"]+"', r'\1"99.0.0"', path.read_text()))
    target = tmp / "target"
    subprocess.run(["cargo", "build", "-q", "--locked", "-p", "pdd-driver"], cwd=source, env={**os.environ, "CARGO_TARGET_DIR": str(target)}, check=True)
    return target / "debug/pdd"


def check_update(newer, project):
    """What is wrong after a user changed the project, a new version of pdd came, and the user updates."""
    commit(project, "the files of pdd")
    own = "\n<!-- of the user -->\n"
    add(project / ".github/pull_request_template.md", own)
    add(project / "trusted.toml", "# of the user\n")
    commit(project, "changes of the user")
    said = json.loads(run(newer, "update", at=project))
    after = (project / ".github/pull_request_template.md").read_text()
    problems = [] if after.startswith(NEW) and after.endswith(own) else ["the update lost a change of the user or of the new version"]
    if NEW not in (project / ".pdd/tools/pins.toml").read_text():
        problems.append("the update did not bring the new version of a linked file")
    if NEW in (project / ".pdd/ci_setup.sh").read_text() or not (project / "trusted.toml").read_text().endswith("# of the user\n"):
        problems.append("the update changed a file of the user")
    if said["joined"] != [".github/pull_request_template.md"] or said["written"] != [".pdd/tools/pins.toml"] or said["left"]:
        problems.append(f"the report is wrong: {said}")
    return problems


def main():
    failed = False

    def say(name, problems):
        nonlocal failed
        failed = failed or bool(problems)
        print(f"{'FAIL' if problems else 'pass'}  {name}", *(f"      {p}" for p in problems), sep="\n", flush=True)

    with tempfile.TemporaryDirectory(prefix="pdd-template-") as name:
        tmp = Path(name)
        pdd = program()
        builder = ThreadPoolExecutor(1)
        newer = builder.submit(newer_program, tmp)
        for proofs, ci, visible in product((True, False), SYSTEMS, (True, False)):
            answers = {"proofs": proofs, "visible": visible, **{system: system == ci for system in SYSTEMS}}
            project = set_up(pdd, tmp / f"project-{proofs}-{ci}-{visible}", answers)
            what = f"proofs: {'yes' if proofs else 'no'}, CI: {ci}, visible: {'yes' if visible else 'no'}"
            say(f"a project with {what}", check_files(project, answers))
            if visible and not proofs and ci != "gitlab":  # The same files as on GitHub, and the jobs below run them.
                say("its gate refuses each example of bad work", check_gates(project))
                say("the evidence of a visible change", check_shown(project))
            if proofs and visible and ci == "github":
                updated = shutil.copytree(project, tmp / "updated")
                say("its core verifies", verify(project, tmp))
                say("the gates refuse each example of bad work", check_gates(project))
                say("the gates accept a good unit and its claim", check_unit(project))
                say("a unit can be finished and reopened", check_approved(project))
        # A list that names one file too many or too few must be found.
        (project / "extra.txt").write_text("x")
        (project / "pdd.toml").unlink()
        say("a wrong list of files is found", [] if len(check_files(project, answers)) == 2 else ["it is not"])
        say("an update keeps the changes of the user", check_update(newer.result(), updated))
        # The script stops when the bad change passes.
        run("bash", "evidence/merge-request-on-gitlab.sh", at=HERE)
        say("the jobs for GitLab accept a good change and refuse a bad one", [])
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
