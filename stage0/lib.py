"""Shared helpers for the stage 0 gates. Standard library only.

Every gate module has one function, check(repo, base), that returns a list of
findings. An empty list means the gate passes. `base` is the git revision the
change is compared with (the pull request base), or None.
"""

import hashlib
import os
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

STAGE0 = Path(__file__).resolve().parent
PINS = tomllib.loads((STAGE0 / "pins.toml").read_text())



def project_of(script):
    """The repository that a script belongs to. Here the scripts are in scripts/ and stage0/. The template puts them all into
    .pdd/tools/ of a project."""
    parent = Path(script).resolve().parent.parent
    return parent.parent if parent.name == ".pdd" else parent


# Paths that hold verified code and statements.
CORE = "core"
STATEMENTS = "statements"
EXTRACTIONS = "extractions"
# The method (proposal 0019): an index, and one file for each topic. Before the split it was one file at the path of the index.
METHOD = "docs/method.md"
METHOD_FILES = "docs/method/"


def git(repo, *args, check=True):
    """Run git in `repo` and return stdout."""
    r = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    if check and r.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)} failed: {r.stderr.strip()}")
    return r.stdout


def show(repo, rev, path):
    """Return the text of `path` at `rev`, or None if it does not exist there."""
    r = subprocess.run(["git", "-C", str(repo), "show", f"{rev}:{path}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def files_at(repo, rev, prefix, suffix):
    """List the paths under `prefix` with `suffix` at `rev` (None: the working tree)."""
    if rev is None:
        root = Path(repo) / prefix
        if not root.exists():
            return []
        return sorted(str(p.relative_to(repo)) for p in root.rglob(f"*{suffix}") if p.is_file())
    out = git(repo, "ls-tree", "-r", "--name-only", rev, "--", prefix, check=False)
    return sorted(p for p in out.splitlines() if p.endswith(suffix))


METHOD_LINK = re.compile(r"\]\((method/[^)#\s]+)")


def method_index(repo, rev):
    """The text of the index at `rev`, the files that it links to in its order, and the files that are there. At a commit
    before the split, both lists are empty and the text is the whole method."""
    text = show(repo, rev, METHOD) or ""
    return text, ["docs/" + link for link in METHOD_LINK.findall(text)], files_at(repo, rev, METHOD_FILES, "")


def method_text(repo, rev):
    """The text of the method at `rev`: its files, joined in the order of the index."""
    text, linked, there = method_index(repo, rev)
    return "".join(show(repo, rev, path) or "" for path in linked) if linked or there else text


def read(repo, path):
    return (Path(repo) / path).read_text()


def part_of(items, part):
    """The items of part (k, n): every n-th one, from number k on. The parts 1 to n hold each item once."""
    k, n = part
    if not 1 <= k <= n:
        raise ValueError(f"there is no part {k} of {n}")
    return items[k - 1::n]


def part_numbers(text):
    """(K, N) for the text "K/N"."""
    k, n = (int(x) for x in text.split("/"))
    if not 1 <= k <= n:
        raise ValueError(text)
    return k, n


HEADER_LINE = re.compile(r"^\s*(?://|#)\s*pdd-([a-z0-9-]+):\s*(.*?)\s*$")


def header(text):
    """Return the `pdd-<field>: value` lines of the first 30 lines as a dict."""
    fields = {}
    for line in text.splitlines()[:30]:
        m = HEADER_LINE.match(line)
        if m:
            fields[m.group(1)] = m.group(2)
    return fields


# Header fields that may change on a frozen statement. Every other byte is hashed.
MUTABLE_FIELDS = ("status", "stale", "sha256")


def statement_hash(text):
    """sha256 of a statement file without its mutable header lines."""
    kept = []
    for line in text.splitlines(keepends=True):
        m = HEADER_LINE.match(line)
        if m and m.group(1) in MUTABLE_FIELDS:
            continue
        kept.append(line)
    return hashlib.sha256("".join(kept).encode()).hexdigest()


def strip_rust(text):
    """Remove comments and the contents of string literals, keeping line breaks.

    The audit and the diff check then see only code, so a word in a comment
    never counts and a cheat cannot hide in a comment-like string.
    """
    out, i, n = [], 0, len(text)
    while i < n:
        c, nxt = text[i], text[i + 1 : i + 2]
        if c == "/" and nxt == "/":
            while i < n and text[i] != "\n":
                i += 1
        elif c == "/" and nxt == "*":
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth, i = depth + 1, i + 2
                elif text.startswith("*/", i):
                    depth, i = depth - 1, i + 2
                else:
                    out.append("\n" if text[i] == "\n" else "")
                    i += 1
        elif c == '"':
            out.append('"')
            i += 1
            while i < n and text[i] != '"':
                i += 2 if text[i] == "\\" else 1
            out.append('"')
            i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


VERIFICATION_LINE = re.compile(r"verification results:: (\d+) verified, (\d+) errors")


def verus_path():
    return os.environ.get("VERUS", "verus")


def run_verus(root):
    """Verify core/src/lib.rs under `root` with proof shortcuts banned.

    Returns (status, output). status is "absent" (no crate), "pass",
    "verify-fail" (the verifier found errors) or "error" (it did not reach
    verification, for example a compile error).
    """
    lib = Path(root) / CORE / "src" / "lib.rs"
    if not lib.exists():
        return "absent", ""
    cmd = [verus_path(), "--crate-type=lib", "--crate-name=pdd_core", "--no-cheating", str(lib)]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=PINS["verus"]["timeout_seconds"])
    out = r.stdout + r.stderr
    m = VERIFICATION_LINE.search(out)
    if r.returncode == 0 and m and m.group(2) == "0":
        return "pass", out
    if m and int(m.group(2)) > 0:
        return "verify-fail", out
    return "error", out


def check_verus_version():
    """Return a finding if the installed Verus is not the pinned one."""
    r = subprocess.run([verus_path(), "--version"], capture_output=True, text=True)
    want = PINS["verus"]["version"]
    if f"Version: {want}" not in r.stdout + r.stderr:
        return [f"verus: installed version is not the pinned {want}"]
    return []


def commit_tree(repo, src, subs, message):
    """Commit the files below `src` as the whole content of `repo`, with each text of `subs` replaced. Returns the commit."""
    for p in repo.iterdir():
        if p.name != ".git":
            shutil.rmtree(p) if p.is_dir() else p.unlink()
    for f in src.rglob("*"):
        if f.is_file():
            dest = repo / f.relative_to(src)
            dest.parent.mkdir(parents=True, exist_ok=True)
            text = f.read_text()
            for k, v in subs.items():
                text = text.replace(k, v)
            dest.write_text(text)
    git = ["git", "-C", str(repo), "-c", "user.name=stage0", "-c", "user.email=stage0@invalid"]
    subprocess.run([*git, "add", "-A"], check=True, capture_output=True)
    subprocess.run([*git, "commit", "--allow-empty", "-qm", message], check=True, capture_output=True)
    return subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
