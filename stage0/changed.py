"""Say which slow CI jobs a change can affect, and whether each job that did not run may be left out (proposals 0017 and 0018).

    python3 stage0/changed.py --base REV --event pull_request     prints lines for $GITHUB_OUTPUT
    NEEDS='{"unit": {"result": "skipped"}, ...}' python3 stage0/changed.py --verdict

`false` means that the jobs of this group cannot find anything new, because no file that they read has changed. Only a pull
request can leave out a job. The lists name what is harmless, so a file on no list runs everything. CI takes this script from
the base branch, so a change cannot loosen its own checks.

The lines are `mutants` and `rest` (whether each group of jobs runs), `units` (the units to judge) and `unit_jobs` (the matrix of
the job `unit`). A unit is judged unless everything that its judge reads is the same as in the base: its own files, its own lines in
the shared files, and the same for each unit that it uses. The links between the units come from the code, in the base and in the
change. When a file could hide a link, every unit is judged.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tomllib

# A name that ends in / is a directory, and any other name is one file.
TEXTS = ("proposals/", "decisions/", "reports/", "research/", "questionnaires/", "CLAUDE.md",
         "BUILD_WITH_PDD.md")
HARMLESS = {
    # Making, counting and judging the mutants of the core.
    "mutants": (*TEXTS, "driver/", "plugin/", "evidence/", ".pdd/", "pdd.toml", "plan/steps.toml", "scripts/page_check/",
                "scripts/render_questionnaire.py", "scripts/test_checks.py"),
    # The driver, the plugin and the self-tests with their recordings.
    "rest": TEXTS,
}
# The directories of a unit, and the files in which each unit has lines of its own.
OWN = ("core/src/", "statements/", "mutants/")
LIB, WIRING, TRUSTED = SHARED = ("core/src/lib.rs", "core/src/statements.rs", "trusted.toml")
# Ways to name another unit that a search for `crate::<unit>` would miss.
HIDES_A_NAME = re.compile(r"\bsuper\b|\bextern\b|\binclude\w*\s*!|\bmacro_rules\b|#\s*!?\s*\[[^\]]*\bpath\b")
JOBS = {"unit": "mutants", "mutants": "mutants", "selftest": "rest", "evidence": "rest", "driver": "rest", "plugin": "rest",
        "template": "rest"}


def changed_files(repo, base):
    """Every path that differs from the base. A renamed file counts with its old and its new name."""
    out = subprocess.run(["git", "-C", str(repo), "diff", "--name-only", "--no-renames", "-z", base, "HEAD"],
                         capture_output=True, text=True, check=True).stdout
    return [path for path in out.split("\0") if path]


def is_harmless(path, group):
    return any(path.startswith(name) if name.endswith("/") else path == name for name in HARMLESS[group])


def needed(paths):
    """For each group of jobs, whether it must run. No path at all is odd, so then everything runs."""
    return {group: not paths or any(not is_harmless(path, group) for path in paths) for group in HARMLESS}


def tree(repo, rev):
    """{path: text} of the files in one commit that belong to units, or that units share."""
    git = ["git", "-C", str(repo)]
    listed = subprocess.run([*git, "ls-tree", "-r", "-z", rev, "--", *OWN, TRUSTED], capture_output=True, text=True, check=True).stdout
    blobs = [(path, info.split()[2]) for info, path in (line.split("\t", 1) for line in listed.split("\0") if line)]
    out = subprocess.run([*git, "cat-file", "--batch"], input="".join(f"{blob}\n" for _, blob in blobs).encode(),
                         capture_output=True, check=True).stdout
    files, at = {}, 0
    for path, _ in blobs:
        end = out.index(b"\n", at)
        size = int(out[at:end].split()[2])
        files[path] = out[end + 1:end + 1 + size].decode()
        at = end + 1 + size + 1
    return files


def units_of(files):
    return sorted({path.split("/")[2] for path in files if path.startswith("core/src/") and path.count("/") > 2})


def entries(files):
    """The entry of each unit in trusted.toml, and the rest of that file."""
    data = tomllib.loads(files.get(TRUSTED, ""))
    return {entry.get("unit"): entry for entry in data.pop("mutants", [])}, data


def shared_lines(files, units):
    """({unit: its lines in the shared files}, what is left of these files)."""
    own = {unit: [] for unit in units}
    trusted, rest = entries(files)

    def take(unit, text):
        if unit not in own:
            return text
        own[unit].append(text)
        return ""
    lib = re.sub(r"^pub mod (\w+);\n", lambda m: take(m[1], m[0]), files.get(LIB, ""), flags=re.M)
    wiring = re.sub(r'^#\[path = "\.\./\.\./statements/(\w+)/(\w+)\.rs"\]\npub mod \2;\npub use \2::\*;\n+',
                    lambda m: take(m[1], m[0].strip()), files.get(WIRING, ""), flags=re.M)
    for unit in own:
        own[unit] = (sorted(own[unit]), trusted.pop(unit, None))
    return own, (lib, wiring, trusted, rest)


def links(files, units):
    """{unit: the units that it names}, or None when a file could hide a name."""
    def text_of(unit):
        return "\n".join(text for path, text in files.items()
                         if path.endswith(".rs") and path.startswith(tuple(f"{own}{unit}/" for own in OWN)))
    texts = {unit: text_of(unit) for unit in units}
    # A unit can also name what a statement file of another unit defines, because the crate exports all of them.
    owner = {}
    for path, text in files.items():
        if path.startswith("statements/") and path.endswith(".rs"):
            names = re.findall(r"\b(?:fn|struct|enum|union|trait|type|const|static|mod)\s+(\w+)", text)
            for name in (path.split("/")[-1][:-3], *names):
                owner.setdefault(name, set()).add(path.split("/")[1])
    found = {}
    for unit, text in texts.items():
        roots = [m[1] for m in re.finditer(r"\bcrate\b(?:\s*::\s*(\w+))?", text)]
        if HIDES_A_NAME.search(text) or any(root not in (*units, "statements") for root in roots):
            return None
        named = {other for word in set(re.findall(r"\w+", text)) for other in owner.get(word, ())}
        found[unit] = ({root for root in roots if root != "statements"} | named) - {unit}
    return found


def affected(repo, base, paths):
    """The units that this change can affect, and why. Every unit when that is not sure."""
    old, new = tree(repo, base), tree(repo, "HEAD")
    before, units = units_of(old), units_of(new)
    if set(before) - set(units):
        return units, "a unit was deleted or renamed"
    own_places = tuple(f"{own}{unit}/" for own in OWN for unit in units)
    for path in paths:
        if path not in SHARED and not path.startswith(own_places) and not is_harmless(path, "mutants"):
            return units, f"{path} can affect every unit"
    old_lines, old_rest = shared_lines(old, units)
    new_lines, new_rest = shared_lines(new, units)
    if old_rest != new_rest:
        return units, "the common part of a shared file changed"
    old_links, new_links = links(old, before), links(new, units)
    if old_links is None or new_links is None:
        return units, "a file could hide which unit it uses"
    hit = {unit for unit in units if old_lines[unit] != new_lines[unit]
           or any(path.startswith(tuple(f"{own}{unit}/" for own in OWN)) for path in paths)}
    while True:
        more = {unit for unit in units if (new_links[unit] | old_links.get(unit, set())) & hit} - hit
        if not more:
            return sorted(hit), "their files or lines changed, or they use such a unit"
        hit |= more


def unit_jobs(files, units):
    """One job for each part of the two slow steps of each unit, as its entry in trusted.toml says."""
    trusted, _ = entries(files)
    jobs = []
    for unit in units:
        entry = trusted.get(unit) or {}
        if not entry.get("file") or not entry.get("functions"):
            raise SystemExit(f"trusted.toml: the unit {unit} needs a [[mutants]] entry with file and functions")
        for step in ("spec", "code"):
            count = entry.get(f"{step}_parts", 1)
            jobs += [{"unit": unit, "file": entry["file"], "functions": " ".join(entry["functions"]),
                      "step": step, "part": k, "parts": count} for k in range(1, count + 1)]
    return jobs


def verdict(needs):
    """Why the jobs before `stage0` do not count as passed. An empty list means that they do."""
    problems = [f"the job {job} is missing" for job in ("changes", *JOBS) if job not in needs]
    outputs = needs.get("changes", {}).get("outputs", {})
    for job, end in needs.items():
        result = end.get("result")
        may_be_left_out = job in JOBS and outputs.get(JOBS[job]) == "false"
        if result != "success" and not (result == "skipped" and may_be_left_out):
            problems.append(f"the job {job} ended with: {result}")
    return problems


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base")
    ap.add_argument("--event")
    ap.add_argument("--verdict", action="store_true")
    args = ap.parse_args()
    if args.verdict:
        problems = verdict(json.loads(os.environ["NEEDS"]))
        print("\n".join(problems) or "each other job passed, or this change cannot affect it")
        return 1 if problems else 0
    files = tree(".", "HEAD")
    groups, units = dict.fromkeys(HARMLESS, True), units_of(files)
    if args.event == "pull_request":
        paths = changed_files(".", args.base)
        groups = needed(paths)
        units, why = affected(".", args.base, paths) if groups["mutants"] else ([], "no file that a mutant judge reads changed")
        groups["mutants"] = bool(units)
        print(f"units to judge: {', '.join(units) or 'none'}: {why}", file=sys.stderr)
    for group, runs in groups.items():
        print(f"{group}={'true' if runs else 'false'}")
    print(f"units={' '.join(units)}")
    print(f"unit_jobs={json.dumps(unit_jobs(files, units))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
