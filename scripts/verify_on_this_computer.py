#!/usr/bin/env python3
"""The two steps around a real run of pdd that need no judgment (VERIFICATION.md).

    python3 scripts/verify_on_this_computer.py before            is this computer ready for `pdd run`?
    python3 scripts/verify_on_this_computer.py collect DIRECTORY copy the records of the runs to a new directory

`before` prints one line for each check, and exits with 1 when one fails. It starts one short session with the worker
command of pdd.toml, because the driver throws the output of a session away: a session that is not signed in would show
only as "no valid result".

`collect` changes no record. It lists each line that holds something private, because this repository is public. Of the
transcripts of the sessions it takes only names, times and counts, never their text.
"""
import argparse
import getpass
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# With one of these, `claude -p` does not use the subscription, and each session costs money.
PAID = ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX")
PROMPT = "and do exactly what it says. The file that its agent_file field names tells you how to work."
RECORDS = ("events.jsonl", "pending.jsonl", "controls.json")
FREE_GB = 15


def run(command, cwd=ROOT, timeout=60, env=None):
    """The exit code and the output. A program that is missing or too slow is a failure, not a crash."""
    try:
        out = subprocess.run(command, cwd=cwd, timeout=timeout, env=env, stdin=subprocess.DEVNULL, text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return out.returncode, out.stdout.strip()
    except (OSError, subprocess.TimeoutExpired) as e:
        return 127, str(e)


def git(*args, repo=ROOT):
    return run(["git", *args], cwd=repo)


def session_problem(command):
    """Why a session with this worker command cannot work here, or None."""
    with tempfile.TemporaryDirectory(prefix="pdd-ready-") as folder:
        git("init", "-q", repo=folder)
        code, out = run([*command, "Write a file ready.txt that holds only the word ready. Then stop."], cwd=folder, timeout=240)
        made = Path(folder, "ready.txt")
        if made.is_file() and made.read_text().strip() == "ready":
            return None
        try:
            said = json.loads(out[out.index("{"):])
            out = f"{said.get('result', '')} (tools denied: {len(said.get('permission_denials') or [])})"
        except (ValueError, AttributeError):
            pass
        return f"the session wrote no file, exit code {code}: {out[:300]}"


def before():
    failed = 0

    def check(name, problem):
        nonlocal failed
        failed += problem is not None
        print(f"ok    {name}" if problem is None else f"FAIL  {name}: {problem}", flush=True)

    def program(name, command):
        code, out = run(command)
        check(name, None if code == 0 else out.splitlines()[-1] if out else f"exit code {code}")

    here = f"{platform.system()} {platform.machine()}"
    check("Linux on x86-64", None if here == "Linux x86_64" else f"this is {here}, and the pinned verifier needs Linux x86_64")
    for name, command in [("git", ["git", "--version"]), ("cargo", ["cargo", "--version"]), ("rustup", ["rustup", "--version"]),
                          ("ps", ["ps", "-A", "-o", "pid="]), ("Claude Code", ["claude", "--version"])]:
        program(name, command)
    verus = os.environ.get("VERUS", "")
    code, out = run([verus, "--version"]) if verus else (1, "")
    check("the verifier", None if code == 0 else 'type: export VERUS="$(bash stage0/install_verus.sh)"')
    free = shutil.disk_usage(ROOT).free / 1e9
    check("free disk space", None if free >= FREE_GB else f"{free:.0f} GB are free, and builds need about {FREE_GB}")
    for key in ("user.name", "user.email"):
        check(f"git {key}", None if git("config", key)[1] else f"it is not set, and pdd commits with it: git config {key} ...")
    found = [name for name in PAID if os.environ.get(name)]
    check("sessions use the subscription", f"{', '.join(found)} is set, so sessions could cost money. Unset it" if found else None)
    git("fetch", "-q", "origin", "main")
    check("the branch main", None if git("branch", "--show-current")[1] == "main" else "check out main")
    behind = git("rev-list", "--count", "HEAD..origin/main")[1]
    check("main is up to date", None if behind == "0" else f"commits missing here: {behind}. Type: git pull --ff-only")
    changed = git("status", "--porcelain")[1]
    check("no uncommitted file", None if not changed else changed.replace("\n", ", ")[:200])
    check("no other run", "plan/lock exists. See 'When pdd stops' in VERIFICATION.md" if (ROOT / "plan/lock").exists() else None)
    if failed:
        print("the real session was not tried, because something above fails")
    else:
        command = tomllib.loads((ROOT / "pdd.toml").read_text())["worker"]["command"]
        check("a real session writes a file", session_problem(command))
    print("ready" if not failed else "not ready")
    return 1 if failed else 0


def one_session(path, since):
    """Names, times and counts of one transcript, or None when no driver started it since then."""
    text = path.read_text(errors="replace")
    if PROMPT not in text:
        return None
    times, models, tools, skills, denied, prompted = [], set(), {}, [], 0, False
    for line in text.splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        if entry.get("timestamp"):
            times.append(datetime.fromisoformat(entry["timestamp"].replace("Z", "+00:00")).timestamp())
        message = entry.get("message") if isinstance(entry.get("message"), dict) else {}
        content = message.get("content")
        if entry.get("type") == "user" and isinstance(content, str) and PROMPT in content:
            prompted = True
        if entry.get("type") == "assistant" and message.get("model"):
            models.add(message["model"])
        for part in content if isinstance(content, list) else []:
            if not isinstance(part, dict):
                continue
            if part.get("type") == "text" and entry.get("type") == "user" and PROMPT in str(part.get("text")):
                prompted = True
            if part.get("type") == "tool_use":
                tools[part.get("name")] = tools.get(part.get("name"), 0) + 1
                if part.get("name") == "Skill":
                    skills.append(str((part.get("input") or {}).get("skill")))
            if part.get("type") == "tool_result" and part.get("is_error") and "denied" in str(part.get("content")):
                denied += 1
    if not prompted or not times or min(times) < since:
        return None

    def of_brief(field):
        found = re.search(rf'\\*"{field}\\*": *\\*"([A-Za-z0-9_.-]+)', text)
        return found.group(1) if found else None

    return {"operation": of_brief("operation"), "position": of_brief("position"), "start": int(min(times)),
            "minutes": round((max(times) - min(times)) / 60, 1), "models": sorted(models), "tools": tools,
            "skills": skills, "tools_denied": denied}


def private_lines(name, text, words):
    lines = enumerate(text.splitlines(), 1)
    return [f"{name}:{n} holds {what}" for n, line in lines for what, word in words if word and word in line]


def collect(out, repo=ROOT, config=None):
    if out.exists():
        sys.exit(f"{out} exists. Name a new directory")
    if out.resolve().is_relative_to(repo.resolve()):
        sys.exit("name a directory outside this clone, because pdd stops when a file appears here")
    log = repo / "plan/events.jsonl"
    if not log.is_file():
        sys.exit("plan/events.jsonl does not exist, so nothing ran here")
    if (repo / "plan/lock").exists():
        sys.exit("plan/lock exists, so a run may be going on. Collect the records after it")
    events = [json.loads(line)["content"] for line in log.read_text().splitlines()]
    since = min((e["time"] for e in events if "time" in e), default=0)
    config = config or Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")
    sessions = [one_session(p, since - 60) for p in sorted((config / "projects").glob("*/*.jsonl"))]
    branches = git("for-each-ref", "--format=%(refname:short) %(objectname)", "refs/heads/pdd", repo=repo)[1]
    summary = {
        "commit": git("rev-parse", "HEAD", repo=repo)[1],
        "system": f"{platform.system()} {platform.machine()}",
        "claude": run(["claude", "--version"])[1],
        "sessions": sorted((s for s in sessions if s), key=lambda s: s["start"]),
        "branches": dict(line.split() for line in branches.splitlines()),
    }
    out.mkdir(parents=True)
    for name in RECORDS:
        if (repo / "plan" / name).is_file():
            shutil.copyfile(repo / "plan" / name, out / name)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    words = [("the home directory", str(Path.home())), ("the email of git", git("config", "user.email", repo=repo)[1])]
    # A short user name, or "root", is part of too many words.
    words += [("the user name", getpass.getuser())] if len(getpass.getuser()) > 4 else []
    found = [hit for p in sorted(out.iterdir()) for hit in private_lines(p.name, p.read_text(errors="replace"), words)]
    print(f"collected {len(events)} log entries, {len(summary['sessions'])} sessions and {len(summary['branches'])} branches in {out}")
    print("\n".join(["PRIVATE, ask before you push:", *found]) if found else "nothing private found by the search for the home directory, the user name and the email")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    step = parser.add_subparsers(dest="step", required=True)
    step.add_parser("before")
    step.add_parser("collect").add_argument("directory", type=Path)
    args = parser.parse_args()
    return before() if args.step == "before" else collect(args.directory)


if __name__ == "__main__":
    sys.exit(main())
