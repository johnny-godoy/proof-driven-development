"""Run the real driver on a small project, up to the approval of the statements, and keep the page of `pdd questions`.

    python3 evidence/make_statement_cards.py target/debug/pdd evidence/statement-cards.html

The unit is a small part of `unit_loop`: four of its statements and two of its mutants. The same file is the stand-in for a
session (`session PROMPT`) and for the gate of the whole attack round (`kill`), which asks the real judge about each mutant.
"""

import json
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UNIT = "unit_loop"
STATEMENTS = [
    "agent_sends_back_at_most_twice_and_never_an_approved_text",
    "approval_counts_only_after_the_statement_review_and_for_the_same_text",
    "new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs",
    "passed_step_leads_only_to_the_step_after_it",
]
MUTANTS = [
    "approval_of_an_older_text_counts_before_the_check_of_the_branch",
    "third_agent_finding_about_the_code_is_passed_on_to_the_last_check",
]
STEPS = ["spec", "statements", "attack", "kill", "code"]
POSITIONS = ["spec-writer", "statement-writer", "red-team", "kill-writer", "implementer", "reviewer"]


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def session(prompt):
    brief = json.loads(Path(re.match(r"Read (.*) and do exactly", prompt)[1]).read_text())
    hands_in = {
        "spec-writer": [f"core/src/{UNIT}/spec.rs"],
        "statement-writer": [f"statements/{UNIT}/{name}.rs" for name in STATEMENTS],
        "red-team": [f"mutants/{UNIT}/{name}.rs" for name in MUTANTS],
        "implementer": [f"core/src/{UNIT}/decide.rs"],
    }.get(brief["position"], [])
    for path in hands_in:
        text = (ROOT / path).read_text()
        write(Path(path), text.replace("// pdd-status: frozen\n", "// pdd-status: red\n"))
    result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
    write(Path(brief["result_file"]), json.dumps(result | {"status": "done"}))


def judge(mutant):
    r = subprocess.run([sys.executable, ROOT / "scripts/judge_mutant.py", "--unit", UNIT, ROOT / mutant], capture_output=True, text=True)
    return json.loads(r.stdout)["killed_by"]


def kill():
    mutants = sorted(str(p) for p in Path("mutants", UNIT).glob("*.rs"))
    with ThreadPoolExecutor(2) as pool:
        for mutant, statement in zip(mutants, pool.map(judge, mutants)):
            print(f"rejects: {statement} {mutant}")


def git(repo, *args):
    set_up = ["-c", "user.name=recording", "-c", "user.email=recording@invalid", "-c", "init.defaultBranch=main"]
    subprocess.run(["git", *set_up, *args], cwd=repo, check=True)


def commit(repo, message):
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", message)


def approve_once(pdd, repo):
    """The owner approves and merges the first text. Then two gates change, and the owner sends the unit back."""
    def decide(*args):
        subprocess.run([pdd, "decide", "next-step", "--text", "1", *args], cwd=repo, capture_output=True, check=True)

    decide("approve")
    git(repo, "merge", "-q", "--no-ff", "-m", "merge the statements", "pdd/statements/next-step")
    subprocess.run([pdd, "run"], cwd=repo, capture_output=True)
    git(repo, "merge", "-q", "--no-ff", "-m", "merge the unit", "pdd/unit/next-step")
    for step, why in (("code", "ci: give the gate of the code more time"), ("spec", "ci: check the spec with a new script")):
        gate = repo / f".pdd/gates/unit-{step}.toml"
        gate.write_text(gate.read_text().replace("cost_rank = 1", "cost_rank = 2"))
        commit(repo, why)
    write(repo / "notes.md", "No gate reads this.\n")
    commit(repo, "docs: add notes")
    decide("change-spec", "--why", "An agent may send it back twice, not three times.")


def project(repo):
    me = str(Path(__file__).resolve())
    write(repo / "pdd.toml", f'[humans.owner]\ntime_zone = "UTC"\n[worker]\ncommand = {json.dumps([sys.executable, me, "session"])}\ntimeout_seconds = 60\n')
    for step in STEPS:
        # The other gates are not what this page shows, so they accept everything but their control.
        command = [sys.executable, me, "kill"] if step == "kill" else ["true"]
        write(repo / f".pdd/gates/unit-{step}.toml", f'name = "unit-{step}"\nkinds = ["unit-{step}"]\nwhen = "every-commit"\ncost_rank = 1\n'
              f'command = {json.dumps(["sh", "-c", "[ -f IS_CONTROL ] && exit 1; exec \"$@\"", "gate", *command])}\ninputs = []\n'
              'negative_controls = ["refused"]\n')
        write(repo / f".pdd/controls/unit-{step}/refused/IS_CONTROL", "x\n")
    for agent in POSITIONS:
        write(repo / f".claude/agents/{agent}.md", f"You are the {agent}.\n")
    write(repo / ".gitignore", "plan/*\n!plan/operations/\n!plan/units/\n.pdd/work/\n")
    write(repo / "requirements.md", "See proposal 0014.\n")
    write(repo / "plan/units/next-step.toml", 'id = "next-step"\npurpose = "Decides what pdd does next for a unit."\n'
          f'requirements = ["requirements.md"]\ndirectory = "core/src/{UNIT}"\nfunctions = ["after"]\n')
    git(repo, "init", "-q")
    commit(repo, "start")


def main(pdd, target):
    with tempfile.TemporaryDirectory(prefix="pdd-recording-") as tmp:
        repo = Path(tmp) / "shop"
        project(repo)
        first = json.loads(subprocess.run([pdd, "run"], cwd=repo, capture_output=True, text=True).stdout)
        assert first["units"][0]["end"] == "waits for your approval", first
        approve_once(pdd, repo)
        run = subprocess.run([pdd, "run"], cwd=repo, capture_output=True, text=True)
        said = json.loads(run.stdout)
        assert said["units"][0]["end"] == "waits for your approval", said
        page = Path(json.loads(subprocess.run([pdd, "questions", Path(tmp) / "page"], cwd=repo, capture_output=True, text=True, check=True).stdout)["page"])
        question = tomllib.loads(page.with_suffix(".toml").read_text())["question"][0]
        cards = {Path(c["file"]).stem: c for c in question["cards"]}
        changed = question["protected"]["files"]
        assert [line.split(":")[0] for line in changed] == [".pdd/gates/unit-code.toml", ".pdd/gates/unit-spec.toml"], changed
        assert sorted(cards) == STATEMENTS, sorted(cards)
        shown = {name: card["wrong"] for name, card in cards.items() if "wrong" in card}
        ideas = {Path(judge(f"mutants/{UNIT}/{m}.rs")).stem: re.search(r"^// pdd-idea: (.*)$", (ROOT / f"mutants/{UNIT}/{m}.rs").read_text(), re.M)[1]
                 for m in MUTANTS}
        assert shown == ideas, (shown, ideas)
        shutil.copy(page, target)
    print(f"{target}: {len(cards)} statements, {len(shown)} with a wrong version that the verifier rejected, "
          f"{len(changed)} changed files named")


if __name__ == "__main__":
    if sys.argv[1] == "session":
        session(sys.argv[2])
    elif sys.argv[1] == "kill":
        kill()
    else:
        main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
