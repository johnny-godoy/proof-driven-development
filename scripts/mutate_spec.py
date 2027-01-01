#!/usr/bin/env python3
"""Make mechanical mutants of a unit's spec functions, find a distinguishing input for each, and judge them.

Mutation tools for Rust (cargo-mutants) cannot see code inside `verus! { }`,
so this script mutates the text of each function under mutation (every
`pub open spec fn spec_<name>` in core/src/<unit>/spec.rs) directly. The
mutant of spec_<name> is mutant_<name>; a recursive call to spec_<name> in its
body becomes a call to mutant_<name>, so the change applies at every level.

The table operators are written for the shape of the unit 1 spec: one `match`
on (state, event), one arm per table row, guards as `if f.<field>`. Each
operator changes one site:

    neg-guard     if f.x {            ->  if !f.x {
    bound         op.retries_left > 0 ->  op.retries_left > 1
    state         with_state(op, S)   ->  with_state(op, T), for each other state T
    action        Action::A (unit)    ->  Action::Rejected
    action-kind   Action::A { target  ->  Action::B { target, for each other such variant B
    no-spend      (op.retries_left - 1) as u8 -> op.retries_left
    route         route_for(op.blocks) -> each RouteTarget variant
    no-count      enter_blocked(op)   ->  with_state(op, OpState::Blocked)
    reject-moves  rejected(op)        ->  a result that moves to Ready
    escalate      rejected(op)        ->  error(op)
    swallow       error(op)           ->  rejected(op)
    no-reset      with_state_reset_blocks(op, S) -> with_state(op, S)
    error-no-count  error(op)         ->  Blocked without counting the block
    error-route     error(op)         ->  Blocked, always routed to one target
    is-variant    op.state is S       ->  false
    drop-arm      delete one arm, so its cases fall to the last arm

The sequence operators (SEQUENCE_OPERATORS below) are written for specs over
sequences, such as unit 2's hash chain.

When a unit has more than one function under mutation, each mutant name ends
in `_in_<name>`, so it says which function it changes.

For each mutant, the script looks for an input where the mutant and the spec
differ. For unit 1, candidates are every (state, event) pair the mutated
arm's pattern matches, with all facts true or all false, and with the counter
pairs in COUNTERS; if none differs, every (state, event) pair. For any other
unit, candidates are the arguments of every call of spec_<name> in the golden
cases of spec.rs (`proof fn golden_...`), plus the inputs listed for
spec_<name> in core/src/<unit>/candidates.toml, if that file exists:

    [spec_verify]
    inputs = ["(seq![], |e: Entry| example_hash(e))"]

A weak candidate list cannot hide a mutant: a mutant with no differing
candidate fails the run until complete.rs proves it equivalent. One Verus run asks for
every candidate whether the mutant agrees with the spec there, `by (compute)`, and names one where it does not.
When Verus cannot evaluate one of them, a disjunction over the candidates is bisected to one input.
A mutant with no differing candidate is reported as "equivalent on the
candidates": the candidates may miss its input, so this is not a proof of
equivalence.

Then judge_mutant.py judges the mutant at that input. The script writes each
mutant to <out>/<name>.rs, where <name> says what the mutant changes and a summary to stdout as JSON. The exit
code is 1 when any mutant is not killed (survivor, unknown, not different
or equivalent on the candidates), because each needs a classification.
"""

import argparse
import itertools
import json
import re
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
import judge_mutant  # noqa: E402
import rust_shapes  # noqa: E402
from lib import project_of  # noqa: E402

ROOT = project_of(__file__)

# (retries_left, blocks) pairs: both sides of `retries_left > 0`, retries 1, and a first and a later block.
COUNTERS = [(2, 0), (1, 0), (0, 0), (0, 1), (1, 2)]
ARM = re.compile(r"^\s*(?:\((\w+(?:::\w+)?),\s*(\w+(?:::\w+)?)\)|_)\s*=>", re.M)


def enum_variants(spec, name):
    m = re.search(rf"pub enum {name}\s*\{{(.*?)\n\}}", spec, re.S)
    if not m:
        return []
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return re.findall(r"^\s*(\w+)\s*(?:\{[^}]*\})?\s*,", body, re.M)


def struct_fields(spec, name):
    m = re.search(rf"pub struct {name}\s*\{{(.*?)\n\}}", spec, re.S)
    if not m:
        return []
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return re.findall(r"pub\s+(\w+)\s*:", body)


def fn_span(text, name="spec_step"):
    """(start, end) of `pub open spec fn <name>` in text, `end` just after its closing brace."""
    f = rust_shapes.spec_fn(text, re.escape(name))
    if not f:
        raise SystemExit(f"{name} not found")
    return f["start"], f["end"]


def arms(fn):
    """[(start, end, state_pattern, event_pattern)] for each arm of the match."""
    heads = list(ARM.finditer(fn))
    out = []
    for k, h in enumerate(heads):
        end = heads[k + 1].start() if k + 1 < len(heads) else fn.rindex("}", 0, fn.rindex("}"))
        line_start = fn.rindex("\n", 0, h.start()) + 1
        out.append((line_start, end, h.group(1) or "_", h.group(2) or "_"))
    return out


def sites(fn, types):
    """Yield (operator, start, end, replacement, description) for each one-site change."""
    states, routes, kinds = types["states"], types["routes"], types["struct_actions"]
    for m in re.finditer(r"if f\.(\w+) \{", fn):
        yield "neg-guard", m.start(), m.end(), f"if !f.{m.group(1)} {{", f"negate guard f.{m.group(1)}"
    for m in re.finditer(r"op\.retries_left > 0", fn):
        yield "bound", m.start(), m.end(), "op.retries_left > 1", "retries left means more than one"
    for m in re.finditer(r"(with_state(?:_reset_blocks)?)\(op, OpState::(\w+)\)", fn):
        for t in states:
            if t != m.group(2):
                yield "state", m.start(), m.end(), f"{m.group(1)}(op, OpState::{t})", f"go to {t}, not {m.group(2)}"
    for m in re.finditer(r"with_state_reset_blocks\(op, (OpState::\w+)\)", fn):
        yield "no-reset", m.start(), m.end(), f"with_state(op, {m.group(1)})", "the block count is not reset"
    for m in re.finditer(r"\berror\(op\)", fn):
        yield "swallow", m.start(), m.end(), "rejected(op)", "an error is rejected instead of blocking"
    for m in re.finditer(r"\brejected\(op\)", fn):
        yield "escalate", m.start(), m.end(), "error(op)", "a rejected event blocks the operation"
    for m in re.finditer(r"Action::(\w+)(?=\s*[,}\n])", fn):
        if m.group(1) != "Rejected" and m.group(1) not in kinds:
            yield "action", m.start(), m.end(), "Action::Rejected", f"action Rejected, not {m.group(1)}"
    for m in re.finditer(r"Action::(\w+) \{ target", fn):
        for k in kinds:
            if k != m.group(1):
                yield "action-kind", m.start(), m.end(), f"Action::{k} {{ target", f"action {k}, not {m.group(1)}"
    for m in re.finditer(r"\(op\.retries_left - 1\) as u8", fn):
        yield "no-spend", m.start(), m.end(), "op.retries_left", "a retry does not use the budget"
    for m in re.finditer(r"route_for\(op\.blocks\)", fn):
        for r in routes:
            yield "route", m.start(), m.end(), f"RouteTarget::{r}", f"always route to {r}"
    for m in re.finditer(r"enter_blocked\(op\)", fn):
        yield "no-count", m.start(), m.end(), "with_state(op, OpState::Blocked)", "a block is not counted"
    for m in re.finditer(r"rejected\(op\)", fn):
        repl = "StepResult { op: with_state(op, OpState::Ready), action: Action::Rejected }"
        yield "reject-moves", m.start(), m.end(), repl, "a rejected event moves the operation to Ready"
    for m in re.finditer(r"op\.state is \w+", fn):
        yield "is-variant", m.start(), m.end(), "false", f"`{m.group(0)}` is never true"
    for a in arms(fn)[:-1]:
        yield "drop-arm", a[0], a[1], "", f"drop the arm ({a[2]}, {a[3]})"
    for m in re.finditer(r"\berror\(op\)", fn):
        uncounted = "StepResult { op: with_state(op, OpState::Blocked), action: Action::RouteEvent { target: route_for(op.blocks) } }"
        yield "error-no-count", m.start(), m.end(), uncounted, "an error block is not counted"
        for r in routes:
            fixed = f"StepResult {{ op: enter_blocked(op), action: Action::RouteEvent {{ target: RouteTarget::{r} }} }}"
            yield "error-route", m.start(), m.end(), fixed, f"an error always routes to {r}"
    # A guard that calls a spec helper on the state and the event, such as the test for a late or repeated event.
    for m in re.finditer(r"if (\w+)\(op\.state, ev\) \{", fn):
        yield "neg-test", m.start(), m.end(), f"if !{m.group(1)}(op.state, ev) {{", f"negate the test {m.group(1)}"


def arm_at(fn, pos):
    for a in arms(fn):
        if a[0] <= pos < a[1]:
            return a
    return None


def candidates(types, state_pat, event_pat):
    states = types["states"] if state_pat == "_" else [state_pat.split("::")[-1]]
    events = types["events"] if event_pat == "_" else [event_pat.split("::")[-1]]
    fields = types["facts"]
    facts = ["Facts { " + ", ".join(f"{x}: {v}" for x in fields) + " }" for v in ("true", "false")]
    out = []
    for s, e, fa, (r, b) in itertools.product(states, events, facts, COUNTERS):
        out.append(f"(Op {{ state: OpState::{s}, retries_left: {r}, blocks: {b} }}, Event::{e}, {fa})")
    return out


def find_input(repo, unit, src, cands, fn="spec_step"):
    """Search for one candidate where the mutant of `fn` differs from `fn`.

    Returns (input, None) when one is found, (None, "unknown") when Verus could not decide some part of the set, and
    (None, None) when Verus showed that no candidate differs. A set that Verus cannot decide in one run is split and both
    halves are searched; only a single candidate that stays unknown makes the result unknown.
    """
    if not cands:
        return None, None
    mutant = rust_shapes.mutant_of(fn)
    # `!(a != b)` is refuted exactly where they differ, and Verus stops at the first one.
    first, _ = judge_mutant.first_refuted(repo, unit, src, [f"!({mutant}{c} != {fn}{c})" for c in cands])
    if first is not None:
        return (None if first == "all" else cands[first]), None

    def any_differs(cs):
        goal = " || ".join(f"{mutant}{c} != {fn}{c}" for c in cs)
        return judge_mutant.evaluate(repo, unit, src, goal)[0]

    unknown = []

    def search(cs):
        answer = any_differs(cs)
        if answer == "false":
            return None
        if len(cs) == 1:
            if answer != "true":
                unknown.append(cs[0])
            return cs[0] if answer == "true" else None
        half = len(cs) // 2
        return search(cs[:half]) or search(cs[half:])
    found = search(cands)
    return found, ("unknown" if unknown and found is None else None)


def listed_inputs(repo, unit, fn):
    """Candidate inputs for `fn` outside unit 1: the calls in the golden cases, then candidates.toml."""
    unit_dir = Path(repo) / "core" / "src" / unit
    spec = (unit_dir / "spec.rs").read_text()
    out = []
    for g in re.finditer(r"\bproof\s+fn\s+golden_\w+\s*\(\s*\)", spec):
        body_start = spec.index("{", g.end())
        body = spec[body_start:rust_shapes.closing(spec, body_start)]
        for c in re.finditer(rf"\b{re.escape(fn)}\s*\(", body):
            call = body[c.end() - 1:rust_shapes.closing(body, c.end() - 1)]
            call = "(" + ", ".join(" ".join(x.split()) for x in rust_shapes.split_top(call[1:-1])) + ")"
            if call not in out:
                out.append(call)
    extra = unit_dir / "candidates.toml"
    if extra.exists():
        for call in tomllib.loads(extra.read_text()).get(fn, {}).get("inputs", []):
            if call not in out:
                out.append(call)
    return out


def slug(text):
    return re.sub(r"_+", "_", re.sub(r"[^a-z0-9]+", "_", text.lower())).strip("_")


def snake(word):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", word).lower()


def mutant_name(op, desc, arm):
    """A name that says what the mutant changes and where, for example
    go_to_done_not_ready_on_planned_predecessor_finished."""
    if op in SEQUENCE_OPS:
        return slug(desc.replace("`", ""))[:60].strip("_")
    where = "any" if arm is None else "_".join(snake(x.split("::")[-1]) for x in arm[2:4] if x != "_") or "any"
    if op == "drop-arm":
        return f"drop_row_{where}"
    what = slug(re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", desc.replace("f.", "").replace("`", "")))
    return f"{what}_on_{where}"


def make(repo, unit, out_dir, ident, op, desc, src, arm, fn="spec_step"):
    if TYPES.get("states"):
        inp, doubt = find_input(repo, unit, src, candidates(TYPES, arm[2], arm[3]) if arm else [], fn)
        if inp is None:
            inp, doubt2 = find_input(repo, unit, src, candidates(TYPES, "_", "_"), fn)
            doubt = doubt or doubt2
    else:
        inp, doubt = find_input(repo, unit, src, listed_inputs(repo, unit, fn), fn)
    entry = {"mutant": f"{unit}/{ident}", "operator": op, "idea": desc}
    if inp is None:
        entry["verdict"] = ("unknown: Verus could not decide some candidates" if doubt
                            else "equivalent on the candidates")
        return entry
    path = out_dir / f"{ident}.rs"
    path.write_text(f"// pdd-mutant: {unit}/{ident}\n// pdd-input: {inp}\n// pdd-idea: {op}: {desc}\n{src}")
    result = judge_mutant.judge(repo, unit, path)
    entry.update({"input": inp, "verdict": result["verdict"], "killed_by": result.get("killed_by")})
    return entry


TYPES = {}


SEQUENCE_OPERATORS = """
    off-by-one     s.len() - n            ->  s.len() - (n + 1), and s.len() - (n - 1) when n > 1
    length-test    s.len() == n           ->  s.len() == n + 1; not n == 0 in a recursive
                                              function, where the empty sequence would reach
                                              the recursive call and the mutant would not compile
    first-not-last s[s.len() - 1], s.last() ->  s[0]
    negate-eq      a == b                 ->  a != b
    skip-check     a line `a == b`        ->  `true`: the check is skipped; in `a == b || {` only the
                                              comparison changes, so the block is skipped
    skip-rest      a line `&& rest`       ->  deleted: the rest of the conjunction is skipped
    flip-base      a line `true`/`false`  ->  the other value
    start-value    Seq::<u8>::empty()     ->  seq![0u8]
    skip-hash      hash(x)                ->  x.prev: the entry's own link, not its hash
    field-ignored  Struct { f: f, ...     ->  f: Seq::empty()
    no-append      s.push(x)              ->  s: nothing is appended
    drop-history   s.push(x)              ->  seq![x]: the earlier entries are lost
    front-not-back s.drop_last()          ->  s.drop_first()
    negate-ne      a != b                 ->  a == b; not in a length test of the measure of a
                                              recursive function (see never-branch)
    other-variant  E::A                   ->  E::B, for each other variant B of a field-less enum E
    never-branch   if c {                 ->  if false {: the branch is never taken; not for a
                                              test `x.len() == 0`, because the branches below it
                                              may index an empty sequence (an unspecified value,
                                              so no input decides the mutant) or recurse on it (the
                                              mutant fails its termination check); nor for a length
                                              test of the measure of a recursive function, for the
                                              same reason. The skip is by syntax, so it may also
                                              skip a mutant that could be judged, such as one whose
                                              earlier branches already show the length is not 0
    always-branch  if c {                 ->  if true {: the branch is always taken
    no-result      Some(x)                ->  None
    no-sort        insert_by_cost_rank(s, g) -> s.push(g): the gate is added unsorted
    no-advance     f(a.drop_first(), b.drop_first()) -> f(a.drop_first(), b) in a recursive call,
                                              for an argument that is not the decreasing measure
    drop-condition  &&& check             ->  &&& true, for a one-line check; not for the length test that
                                              keeps a recursive call off the empty sequence
    drop-choice    ||| check              ->  ||| false, for a one-line check
    drop-side      => a && b,             ->  => a,  and  => b, in a match arm
    flip-arm       => true,               ->  => false, and the other way
    move-bound     a <= b                 ->  a < b, and the other way
"""
SEQUENCE_OPS = {"off-by-one", "length-test", "first-not-last", "negate-eq", "skip-check", "skip-rest", "flip-base",
                "start-value", "skip-hash", "field-ignored", "no-append", "drop-history", "front-not-back",
                "negate-ne", "other-variant", "never-branch", "always-branch", "no-result", "no-sort", "no-advance",
                "drop-condition", "drop-choice", "drop-side", "flip-arm", "move-bound"}


def sequence_sites(fn, enums=None):
    """Yield (operator, start, end, replacement, description) for specs over sequences. See SEQUENCE_OPERATORS.
    `enums` maps each field-less enum of the spec to its variants."""
    enums = enums or {}
    shape = rust_shapes.spec_fn(fn, r"\w+")
    body = fn.index("{", shape["body_start"])
    for m in re.finditer(r"(\w+)\.len\(\) - (\d+)", fn):
        n = int(m.group(2))
        yield "off-by-one", m.start(), m.end(), f"{m.group(1)}.len() - {n + 1}", f"index {m.group(1)}.len() - {n + 1}, not - {n}"
        if n > 1:
            yield "off-by-one", m.start(), m.end(), f"{m.group(1)}.len() - {n - 1}", f"index {m.group(1)}.len() - {n - 1}, not - {n}"
    recursive = rust_shapes.CLAUSE.search(fn[:body]) is not None and "decreases" in fn[:body]
    for m in re.finditer(r"(\w+)\.len\(\) == (\d+)", fn):
        n = int(m.group(2))
        if n == 0 and recursive:
            continue  # the empty sequence would reach the recursive call, and Verus cannot prove termination
        yield "length-test", m.start(), m.end(), f"{m.group(1)}.len() == {n + 1}", f"test length {n + 1}, not {n}"
    for m in re.finditer(r"(\w+)\[\1\.len\(\) - 1\]", fn):
        yield "first-not-last", m.start(), m.end(), f"{m.group(1)}[0]", "read the first entry, not the last"
    for m in re.finditer(r"(\w+)\.last\(\)", fn):
        yield ("first-not-last", m.start(), m.end(), f"{m.group(1)}[0]",
               f"read the first entry, not the last, at line {fn[:m.start()].count(chr(10)) + 1}")
    for m in re.finditer(r" == ", fn):
        if m.start() > body and not re.search(r"\.len\(\)$", fn[:m.start()]):
            yield "negate-eq", m.start(), m.end(), " != ", f"negate the comparison of line {fn[:m.start()].count(chr(10)) + 1}"
    for m in re.finditer(r"^([ \t]+)(\S[^\n]* == [^\n]*?)$", fn, re.M):
        if m.start() > body and not m.group(2).startswith(("if ", "} else", "&&", "||")):
            line = fn[:m.start()].count(chr(10)) + 1
            if m.group(2).endswith("|| {"):
                # `a == b || {`: replace only the comparison. Without the `{`, the mutant would not compile.
                yield "skip-check", m.start(2), m.end(2) - 5, "true", f"skip the block of line {line}"
                continue
            arm = re.match(r"[^\n]*?(?<![=<])=> (.*?),?$", m.group(2))
            if arm and arm.group(1).endswith("{"):
                continue  # an arm that opens a block: `true` there would leave the block dangling
            if arm:
                # A match arm: skip only the check after `=>`, so the mutant stays valid Rust.
                yield "skip-check", m.start(2) + arm.start(1), m.start(2) + arm.end(1), "true", f"skip the check of line {line}"
            elif not re.match(r"\w+: ", m.group(2)):
                # A struct field (`name: if a == b ...`) is not a check; negate-eq mutates its comparison.
                yield "skip-check", m.start(2), m.end(2), "true", f"skip the check of line {line}"
    for m in re.finditer(r"\n[ \t]+&& [^\n]*", fn):
        what = "the check of the earlier entries" if re.search(r"\bmutant_\w+\(", m.group(0)) else f"`{m.group(0).strip()}`"
        yield "skip-rest", m.start(), m.end(), "", f"skip {what}"
    for m in re.finditer(r"^([ \t]+)(true|false)$", fn, re.M):
        other = "false" if m.group(2) == "true" else "true"
        yield "flip-base", m.start(2), m.end(2), other, f"{other} not {m.group(2)} at line {fn[:m.start()].count(chr(10)) + 1}"
    for m in re.finditer(r"Seq::<u8>::empty\(\)", fn):
        yield "start-value", m.start(), m.end(), "seq![0u8]", f"start value 0 not empty at line {fn[:m.start()].count(chr(10)) + 1}"
    for m in re.finditer(r"\bhash\((\w+\[[^\]]*\])\)", fn):
        yield "skip-hash", m.start(), m.end(), f"{m.group(1)}.prev", "link to the previous entry's own link, not its hash"
    for m in re.finditer(r"\b(\w+): \1\b", fn):
        yield "field-ignored", m.start(), m.end(), f"{m.group(1)}: Seq::empty()", f"ignore the field {m.group(1)} at line {fn[:m.start()].count(chr(10)) + 1}"
    for m in re.finditer(r"\b(\w+)\.push\(", fn):
        end = rust_shapes.closing(fn, m.end() - 1)
        arg = fn[m.end():end - 1]
        yield "no-append", m.start(), end, m.group(1), f"do not append at line {fn[:m.start()].count(chr(10)) + 1}"
        yield "drop-history", m.start(), end, f"seq![{arg}]", f"keep only the new entry at line {fn[:m.start()].count(chr(10)) + 1}"
    for m in re.finditer(r"\.drop_last\(\)", fn):
        yield "front-not-back", m.start(), m.end(), ".drop_first()", "recurse on the chain without its first entry"

    def line(pos):
        return fn[:pos].count(chr(10)) + 1
    measure = re.search(r"decreases\s+(\w+)\.len\(\)", fn[:body])

    def guards_call(cond):
        """A length test of the measure of a recursive function: changing it may let the recursive call run on an
        empty sequence, so the mutant fails its termination check and no input decides it. The test is by syntax:
        where earlier branches already show the length is not 0, a judgeable mutant is skipped too."""
        return bool(recursive and measure and cond.startswith(measure.group(1) + ".")
                    and re.fullmatch(r"\w+\.len\(\) (?:==|!=) \w+(?:\.\w+)*(?:\.len\(\))?", cond))
    for m in re.finditer(r" != ", fn):
        cond = re.search(r"\bif (.+?) \{\n", fn[fn.rindex(chr(10), 0, m.start()):])
        if m.start() > body and not (cond and guards_call(cond.group(1))):
            yield "negate-ne", m.start(), m.end(), " == ", f"negate the inequality of line {line(m.start())}"
    for enum, variants in enums.items():
        for m in re.finditer(rf"\b{enum}::(\w+)\b(?!\s*[{{(])", fn):
            # An arm pattern: another variant there repeats an arm and leaves one variant uncovered, so the mutant does
            # not compile and no input decides it.
            if re.match(r"\s*=>", fn[m.end():]):
                continue
            if m.start() > body and m.group(1) in variants:
                for v in variants:
                    if v != m.group(1):
                        yield ("other-variant", m.start(), m.end(), f"{enum}::{v}",
                               f"{snake(v)} not {snake(m.group(1))} at line {line(m.start())}")
    for m in re.finditer(r"\bif (.+?) \{\n", fn):
        if m.start() < body:
            continue
        cond = m.group(1)
        guards_index = re.fullmatch(r"[\w.]+\.len\(\) == 0", cond)
        if not (guards_index or guards_call(cond)):
            yield "never-branch", m.start(1), m.end(1), "false", f"never take the branch of line {line(m.start())}"
        yield "always-branch", m.start(1), m.end(1), "true", f"always take the branch of line {line(m.start())}"
    for m in re.finditer(r"\bSome\(", fn):
        end = rust_shapes.closing(fn, m.end() - 1)
        if re.match(r"\s*=>", fn[end:]):
            continue  # a match pattern, not a result
        yield "no-result", m.start(), end, "None", f"no result at line {line(m.start())}"
    for m in re.finditer(r"\binsert_by_cost_rank\(", fn):
        end = rust_shapes.closing(fn, m.end() - 1)
        args = rust_shapes.split_top(fn[m.end():end - 1])
        if len(args) == 2:
            yield ("no-sort", m.start(), end, f"{args[0].strip()}.push({args[1].strip()})",
                   f"add the gate unsorted at line {line(m.start())}")
    if measure:
        for m in re.finditer(r"\b(mutant_\w+)\(", fn):
            end = rust_shapes.closing(fn, m.end() - 1)
            for a in re.finditer(r"\b(\w+)\.drop_first\(\)", fn[m.end():end]):
                if a.group(1) != measure.group(1):
                    s = m.end() + a.start()
                    yield ("no-advance", s, m.end() + a.end(), a.group(1),
                           f"do not advance {a.group(1)} in the recursive call of line {line(s)}")
    for m in re.finditer(r"^[ \t]+(&&&|\|\|\|) ([^\n]*[^\n{,])$", fn, re.M):
        if m.start() < body or m.group(2).startswith("match "):
            continue
        if m.group(1) == "|||":
            yield "drop-choice", m.start(2), m.end(2), "false", f"drop the choice of line {line(m.start(2))}"
        elif not (measure and recursive and m.group(2) == f"{measure.group(1)}.len() > 0"):
            yield "drop-condition", m.start(2), m.end(2), "true", f"drop the condition of line {line(m.start(2))}"
    for m in re.finditer(r"(?<![=<])=> ([^\n{}|]+?) && ([^\n{}|&]+),$", fn, re.M):
        yield "drop-side", m.start(1), m.end(2), m.group(1), f"keep only the first check of line {line(m.start(1))}"
        yield "drop-side", m.start(1), m.end(2), m.group(2), f"keep only the second check of line {line(m.start(1))}"
    for m in re.finditer(r"(?<![=<])=> (true|false),$", fn, re.M):
        other = "false" if m.group(1) == "true" else "true"
        yield "flip-arm", m.start(1), m.end(1), other, f"{other} not {m.group(1)} in the arm of line {line(m.start(1))}"
    for m in re.finditer(r" (<=?) ", fn):
        if m.start() > body:
            other = "<" if m.group(1) == "<=" else "<="
            at = f"{line(m.start())} column {m.start() - fn.rindex(chr(10), 0, m.start())}"
            yield "move-bound", m.start(1), m.end(1), other, f"move the bound of line {at}"


def as_mutant(spec, name):
    """The text of spec function `name`, renamed to its mutant, with recursive calls renamed too."""
    s, e = fn_span(spec, name)
    return s, re.sub(rf"\b{re.escape(name)}\b", rust_shapes.mutant_of(name), spec[s:e])


def mechanical_mutants(spec):
    """{name: (operator, description, mutant source, arm, function)} for every one-site change of each
    function under mutation."""
    action = re.search(r"pub enum Action\s*\{(.*?)\n\}", spec, re.S)
    TYPES.update(states=enum_variants(spec, "OpState"), events=enum_variants(spec, "Event"),
                 routes=enum_variants(spec, "RouteTarget"), facts=struct_fields(spec, "Facts"),
                 struct_actions=re.findall(r"^\s*(\w+)\s*\{", action.group(1), re.M) if action else [])
    functions = rust_shapes.spec_functions(spec)
    enums = {}
    for e in re.finditer(r"pub enum (\w+)\s*\{(.*?)\n\}", spec, re.S):
        if "{" not in re.sub(r"//[^\n]*", "", e.group(2)) and "(" not in re.sub(r"//[^\n]*", "", e.group(2)):
            enums[e.group(1)] = enum_variants(spec, e.group(1))
    work = {}
    for target in functions:
        s, fn = as_mutant(spec, target)
        found = list(sites(fn, TYPES)) if TYPES["states"] else list(sequence_sites(fn, enums))
        for op, i, j, repl, desc in found:
            arm = arm_at(fn, i)
            name = base = mutant_name(op, desc, arm) + (f"_in_{target[5:]}" if len(functions) > 1 else "")
            k = 2
            while name in work:
                name, k = f"{base}_{k}", k + 1
            line = spec[:s].count("\n") + fn[:i].count("\n") + 1
            work[name] = (op, f"{desc} (spec.rs line {line})", fn[:i] + repl + fn[j:] + "\n", arm, target)
    return work


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--out", type=Path, help="folder for the mutant files (default mutants/<unit>)")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--list", action="store_true", help="only list the mutants, do not judge")
    ap.add_argument("--only", help="comma-separated mutant names to run (see --list)")
    a = ap.parse_args()
    repo = Path(a.repo)
    spec = (repo / "core" / "src" / a.unit / "spec.rs").read_text()
    work = mechanical_mutants(spec)
    if a.list:
        for name, (op, desc, *_) in work.items():
            print(f"{name}  ({desc})")
        return 0
    chosen = list(work.items())
    if a.only:
        keep = {x.strip() for x in a.only.split(",")}
        chosen = [c for c in chosen if c[0] in keep]
    out_dir = a.out or repo / "mutants" / a.unit
    out_dir.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(a.jobs) as pool:
        results = list(pool.map(lambda kw: make(repo, a.unit, out_dir, kw[0], *kw[1]), chosen))
    print(json.dumps(results, indent=2))
    open_ = [r["mutant"] for r in results if r["verdict"] != "killed"]
    if open_:
        print(f"{len(open_)} mutants not killed: {', '.join(open_)}", file=sys.stderr)
    return 1 if open_ else 0


if __name__ == "__main__":
    sys.exit(main())
