"""Gate: every gate, script and CI job of this repository has a way to the people who use pdd (proposal 0021).

The owner's rule: an improvement that helps to build pdd must also become a feature of pdd. The gate looks at these things:

- the gate files .pdd/gates/*.toml,
- the scripts in scripts/ and stage0/, but not their controls,
- the format of a pull request,
- the jobs of the workflows, written as "job NAME".

A thing that a link in template/ points to reaches every project. Each other one is in docs/what-users-get.toml, once:

    [in_pdd]       # the file of the program, the plugin or the template that has it
    [missing]      # what brings it to a user, for example "part 3 of proposal 0021"
    [only_here]    # the reason why a user does not need it

The gate prints how many are missing. It cannot judge whether a reason is true.
"""

import re
import tomllib
from pathlib import Path

from lib import git

LIST = "docs/what-users-get.toml"
TABLES = ("in_pdd", "missing", "only_here")
SCRIPT = re.compile(r"(?:scripts|stage0)/(?!controls/).*\.(?:py|sh|mjs)|\.pdd/gates/[^/]+\.toml|\.github/pull_request_template\.md")
JOB = re.compile(r"^  ([\w-]+):[ \t]*(?:#.*)?$", re.M)


def things(repo, files):
    """What this repository has, without what the template links to."""
    top = Path(repo).resolve()
    linked = {str(p.resolve().relative_to(top)) for p in (top / f for f in files if f.startswith("template/"))
              if p.is_symlink() and p.resolve().is_relative_to(top)}
    found = {f for f in files if SCRIPT.fullmatch(f)}
    for path in files:
        if re.fullmatch(r"\.github/workflows/[^/]+\.ya?ml", path):
            jobs = (top / path).read_text().split("\njobs:\n")[-1]
            found |= {f"job {name}" for name in JOB.findall(jobs)}
    return found, linked


def check(repo, base):
    files = [f for f in git(repo, "ls-files", "-z").split("\0") if f and (Path(repo) / f).exists()]
    found, linked = things(repo, files)
    path = Path(repo) / LIST
    data = tomllib.loads(path.read_text()) if path.exists() else {}
    findings = [f"{LIST}: there is no table [{name}] in this format" for name in data if name not in TABLES]
    seen = set()
    for table in TABLES:
        for name, why in data.get(table, {}).items():
            if name not in found:
                findings.append(f"{LIST}: [{table}] names {name}, which is not there")
            if name in seen or name in linked:
                findings.append(f"{LIST}: {name} is there twice, or the template has it already")
            seen.add(name)
            if not isinstance(why, str) or not why.strip():
                findings.append(f"{LIST}: {name} needs a text: [{table}] says how, or why not")
            elif table == "in_pdd" and not (why.startswith(("driver/", "plugin/", "template/")) and (Path(repo) / why).is_file()):
                findings.append(f"{LIST}: {name} is said to be in {why}, which is no file of the program, the plugin or the template")
    findings += [f"{name} stays in this repository only: link it in template/, or add it to {LIST}"
                 for name in sorted(found - linked - seen)]
    if missing := data.get("missing"):
        print(f"      {len(missing)} of {len(found)} things do not reach a user yet")
    return findings
