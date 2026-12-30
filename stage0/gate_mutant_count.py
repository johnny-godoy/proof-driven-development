"""Gate: each unit has at least as many mutants as trusted.toml records.

The mutants are not stored in the repository: CI generates them before the
gates run (proposal 0003). A generator outside the trust root could be
weakened to produce fewer mutants, and every other gate would still pass. This
gate counts what the run produced against a floor that only an accepted
proposal can change. Each entry of trusted.toml looks like this:

    [[mutants]]
    unit = "machine"
    file = "core/src/machine/step.rs"   # the exec code that CI mutates
    functions = ["step"]                # its functions, one for each spec function
    spec_parts = 1    # how many CI jobs share the spec mutants, and code_parts
                      # the code mutants; 1 when it is not given
    spec = 121        # mechanical spec mutants: files in mutants/<unit>/generated/
                      # plus mutants proven equivalent in core/src/<unit>/complete.rs
    red_team = 39     # committed red team mutants: mutants/<unit>/*.rs
    code = 80         # code mutant patches: mutants/<unit>/code/*.patch
    proposal = "proposals/NNNN-title.md"

A spec or red team mutant counts only if it is a file with a `pdd-mutant:`
header naming it and a `mutant_<name>` function; a patch counts only if it has a
`pdd-mutant:` header. Each name counts once. The floor is a minimum: more
mutants pass. Each directory in core/src/ must have an entry, because CI reads
its units from here. In a pull request CI judges only the units that the change
can affect (proposal 0018), and then this gate counts exactly those.

What this shows: the run produced at least the recorded number of mutants. What
it does not show: that each one was judged correctly. The judges are the
scripts that CI runs before the gates, and gate_mutants for the code patches.
"""

import re
import tomllib
from pathlib import Path

from lib import files_at, header, read

EQUIVALENT = re.compile(r"proof\s+fn\s+(\w+)_is_equivalent\s*\(")
MUTANT_FN = re.compile(r"\bfn\s+mutant_\w+\s*\(")
FIELDS = ("spec", "red_team", "code")


def named(repo, paths, need_fn):
    """The distinct mutant names among these files, counting only well-formed ones."""
    names = set()
    for path in paths:
        text = read(repo, path)
        name = header(text).get("mutant")
        if name and (not need_fn or MUTANT_FN.search(text)):
            names.add(name)
    return names


def counts(repo, unit):
    base = f"mutants/{unit}"
    generated = named(repo, files_at(repo, None, f"{base}/generated", ".rs"), True)
    complete = Path(repo) / "core" / "src" / unit / "complete.rs"
    equivalent = set(EQUIVALENT.findall(complete.read_text())) if complete.exists() else set()
    red_team = [p for p in files_at(repo, None, base, ".rs") if p.count("/") == 2]
    return {
        "spec": len(generated) + len(equivalent),
        "red_team": len(named(repo, red_team, True)),
        "code": len(named(repo, files_at(repo, None, f"{base}/code", ".patch"), False)),
    }


def bad_entry(entry):
    """What is wrong with the form of an entry, or None."""
    unit, functions = entry.get("unit"), entry.get("functions")
    if not unit or not all(isinstance(entry.get(f), int) for f in FIELDS) or not entry.get("proposal"):
        return f"needs unit, {', '.join(FIELDS)} and proposal"
    if not str(entry.get("file", "")).startswith(f"core/src/{unit}/") or not functions or not isinstance(functions, list):
        return f"needs a file in core/src/{unit}/ and functions"
    if any(type(entry.get(f, 1)) is not int or entry.get(f, 1) < 1 for f in ("spec_parts", "code_parts")):
        return "needs numbers from 1 on as spec_parts and code_parts"
    return None


def check(repo, base, units=None):
    path = Path(repo) / "trusted.toml"
    if not path.exists():
        return []
    findings = []
    entries = tomllib.loads(path.read_text()).get("mutants", [])
    named_units = [entry.get("unit") for entry in entries]
    source = Path(repo) / "core" / "src"
    directories = [p.name for p in source.iterdir() if p.is_dir()] if source.is_dir() else []
    for unit in sorted({*directories, *(units or [])}):
        if named_units.count(unit) != 1:
            findings.append(f"trusted.toml: the unit {unit} has {named_units.count(unit)} [[mutants]] entries, not one")
    for entry in entries:
        unit, problem = entry.get("unit"), bad_entry(entry)
        if problem:
            findings.append(f"trusted.toml: a [[mutants]] entry {problem}: {entry}")
            continue
        if units and unit not in units:
            continue
        found = counts(repo, unit)
        for field in FIELDS:
            if found[field] < entry[field]:
                findings.append(f"{unit}: {found[field]} {field} mutants, fewer than the {entry[field]} in trusted.toml")
    return findings
