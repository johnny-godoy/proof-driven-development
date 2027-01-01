"""Gate: contracts in the verified core do not weaken against the base.

For each core/**/*.rs file at the base revision, every checked item that
existed there must still exist, and:

- the signature of a fn (its modifiers and everything up to its first
  clause) is unchanged;
- its requires, recommends and decreases clauses are unchanged;
- its ensures clauses are kept; new ensures clauses may be added, because a
  conjunction with more clauses only makes the contract stronger;
- the body of a spec fn is unchanged, because statements read it;
- a struct or enum definition is unchanged.

The checked items are every struct and enum, every spec fn (public or
not, because a public spec fn can read a private one), and every fn of any
mode whose modifiers include pub or pub(...). A private proof or exec fn is
not checked: it is a step inside a public proof or function, and Verus
checks every public contract again, whatever the private steps ensure
(proposal 0008). A public item made private fails as a changed signature.

Exec and proof bodies may change: that is the implementer's job. Statement
files are covered by the frozen gate, not by this one. A deliberate change
to a contract fails this gate; the human merges it with the reason recorded
in the pull request.
"""

import re
from collections import Counter

from lib import CORE, files_at, read, show, strip_rust

ITEM = re.compile(r"\b(fn|struct|enum)\s+(\w+)")
ITEM_START = re.compile(
    r"\s*(?:$|}|#|pub\b|fn\b|spec\b|proof\b|exec\b|open\b|closed\b|struct\b|enum\b|impl\b|"
    r"const\b|broadcast\b|trait\b|type\b|use\b|mod\b)"
)
CLAUSE = re.compile(r"\b(requires|ensures|recommends|decreases|returns|opens_invariants|no_unwind)\b")
QUANTIFIER = re.compile(r"\b(forall|exists|choose)\s*\|[^|]*\|")
CLOSE = {"(": ")", "[": "]", "{": "}"}


def norm(s):
    return " ".join(s.split())


def items(code):
    """Return {(kind, name, n): (header, body, is_spec, is_checked)} for one file."""
    result, seen = {}, Counter()
    for m in ITEM.finditer(code):
        kind, name = m.groups()
        line_start = code.rfind("\n", 0, m.start()) + 1
        prefix = code[line_start : m.start()]
        i, depth, last_group = m.end(), 0, None
        while i < len(code):
            c = code[i]
            if c in CLOSE:
                if depth == 0:
                    group_start = i
                depth += 1
            elif c in ")]}":
                depth -= 1
                if depth == 0 and c == "}":
                    last_group = (group_start, i + 1)
                    if ITEM_START.match(code, i + 1):
                        break
            elif c == ";" and depth == 0:
                last_group = None
                break
            i += 1
        if last_group:
            header, body = code[m.start() : last_group[0]], code[last_group[0] : last_group[1]]
        else:
            header, body = code[m.start() : i], ""
        key = (kind, name, seen[(kind, name)])
        seen[(kind, name)] += 1
        words = prefix.split()
        is_spec = "spec" in words
        is_checked = kind != "fn" or is_spec or any(w == "pub" or w.startswith("pub(") for w in words)
        result[key] = (norm(prefix + " " + header), norm(body), is_spec, is_checked)
    return result


def split_clauses(text):
    """Split one clause section on top-level commas."""
    text = QUANTIFIER.sub(lambda m: m.group(0).replace(",", " "), text)
    parts, depth, cur = [], 0, []
    for c in text:
        depth += 1 if c in "([{" else -1 if c in ")]}" else 0
        if c == "," and depth == 0:
            parts.append(norm("".join(cur)))
            cur = []
        else:
            cur.append(c)
    parts.append(norm("".join(cur)))
    return [p for p in parts if p]


def sections(header):
    """Return (signature, {clause keyword: [clauses]})."""
    pieces = CLAUSE.split(header)
    out = {}
    for kw, text in zip(pieces[1::2], pieces[2::2]):
        out.setdefault(kw, []).extend(split_clauses(text))
    return norm(pieces[0]), out


def compare(path, key, old, new):
    kind, name, _ = key
    where = f"{path}: {kind} {name}"
    (old_header, old_body, old_spec, _), (new_header, new_body, _, _) = old, new
    if kind != "fn":
        return [] if old_header + old_body == new_header + new_body else [f"{where}: definition changed"]
    findings = []
    old_sig, old_cl = sections(old_header)
    new_sig, new_cl = sections(new_header)
    if old_sig != new_sig:
        findings.append(f"{where}: signature changed")
    for kw in set(old_cl) | set(new_cl):
        before, after = old_cl.get(kw, []), new_cl.get(kw, [])
        if kw == "ensures":
            missing = Counter(before) - Counter(after)
            if missing:
                findings.append(f"{where}: ensures clause removed or changed: {next(iter(missing))}")
        elif before != after:
            findings.append(f"{where}: {kw} clauses changed")
    if old_spec and old_body != new_body:
        findings.append(f"{where}: spec fn body changed")
    return findings


def check(repo, base):
    if base is None:
        return []
    findings = []
    for path in files_at(repo, base, CORE, ".rs"):
        old_items = items(strip_rust(show(repo, base, path)))
        try:
            new_items = items(strip_rust(read(repo, path)))
        except FileNotFoundError:
            new_items = {}
        for key, old in old_items.items():
            if not old[3]:
                continue
            if key not in new_items:
                findings.append(f"{path}: {key[0]} {key[1]} was removed")
            else:
                findings.extend(compare(path, key, old, new_items[key]))
    return findings
