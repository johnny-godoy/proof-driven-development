#!/usr/bin/env python3
"""Make mechanical mutants of spec_step, find a distinguishing input for each, and judge them.

Mutation tools for Rust (cargo-mutants) cannot see code inside `verus! { }`,
so this script mutates the text of `spec_step` in core/src/<unit>/spec.rs
directly. It is written for the shape of the unit 1 spec: one `match` on
(state, event), one arm per table row, guards as `if f.<field>`. Each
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

For each mutant, the script looks for an input where the mutant and the spec
differ. Candidates are every (state, event) pair the mutated arm's pattern
matches, with all facts true or all false, and with the counter pairs in
COUNTERS; if none differs, every (state, event) pair. A disjunction over the
candidates is evaluated with Verus `by (compute)` and bisected to one input.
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
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import judge_mutant  # noqa: E402

# (retries_left, blocks) pairs: both sides of `retries_left > 0`, retries 1, and a first and a later block.
COUNTERS = [(2, 0), (1, 0), (0, 0), (0, 1), (1, 2)]
ARM = re.compile(r"^\s*(?:\((\w+(?:::\w+)?),\s*(\w+(?:::\w+)?)\)|_)\s*=>", re.M)


def enum_variants(spec, name):
    m = re.search(rf"pub enum {name}\s*\{{(.*?)\n\}}", spec, re.S)
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return re.findall(r"^\s*(\w+)\s*(?:\{[^}]*\})?\s*,", body, re.M)


def struct_fields(spec, name):
    m = re.search(rf"pub struct {name}\s*\{{(.*?)\n\}}", spec, re.S)
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return re.findall(r"pub\s+(\w+)\s*:", body)


def step_body(spec):
    m = judge_mutant.SPEC_FN.search(spec)
    start = m.start()
    depth, i = 0, spec.index("{", m.end() - 1)
    for j in range(i, len(spec)):
        depth += {"{": 1, "}": -1}.get(spec[j], 0)
        if depth == 0:
            return start, j + 1
    raise SystemExit("spec_step has no closing brace")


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


def find_input(repo, unit, src, cands):
    """Search for one candidate where mutant_step differs from spec_step.

    Returns (input, None) when one is found, (None, "unknown") when Verus could not decide some part of the set, and
    (None, None) when Verus showed that no candidate differs. A large set that comes back unknown is split and both
    halves are searched; only a single candidate that stays unknown makes the result unknown.
    """
    def any_differs(cs):
        goal = " || ".join(f"mutant_step{c} != spec_step{c}" for c in cs)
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
    found = search(cands) if cands else None
    return found, ("unknown" if unknown and found is None else None)


def slug(text):
    return re.sub(r"_+", "_", re.sub(r"[^a-z0-9]+", "_", text.lower())).strip("_")


def snake(word):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", word).lower()


def mutant_name(op, desc, arm):
    """A name that says what the mutant changes and where, for example
    go_to_done_not_ready_on_planned_predecessor_finished."""
    where = "any" if arm is None else "_".join(snake(x.split("::")[-1]) for x in arm[2:4] if x != "_") or "any"
    if op == "drop-arm":
        return f"drop_row_{where}"
    what = slug(re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", desc.replace("f.", "").replace("`", "")))
    return f"{what}_on_{where}"


def make(repo, unit, out_dir, ident, op, desc, src, arm):
    types = TYPES
    inp, doubt = find_input(repo, unit, src, candidates(types, arm[2], arm[3]) if arm else [])
    if inp is None:
        inp, doubt2 = find_input(repo, unit, src, candidates(types, "_", "_"))
        doubt = doubt or doubt2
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


def mechanical_mutants(spec):
    """{name: (operator, description, mutant source, arm)} for every one-site change of spec_step."""
    TYPES.update(states=enum_variants(spec, "OpState"), events=enum_variants(spec, "Event"),
                 routes=enum_variants(spec, "RouteTarget"), facts=struct_fields(spec, "Facts"),
                 struct_actions=[v for v in re.findall(r"^\s*(\w+)\s*\{", re.search(
                     r"pub enum Action\s*\{(.*?)\n\}", spec, re.S).group(1), re.M)])
    s, e = step_body(spec)
    fn = spec[s:e].replace("fn spec_step", "fn mutant_step", 1)
    work = {}
    for op, i, j, repl, desc in sites(fn, TYPES):
        arm = arm_at(fn, i)
        name = base = mutant_name(op, desc, arm)
        k = 2
        while name in work:
            name, k = f"{base}_{k}", k + 1
        line = spec[:s].count("\n") + fn[:i].count("\n") + 1
        work[name] = (op, f"{desc} (spec.rs line {line})", fn[:i] + repl + fn[j:] + "\n", arm)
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
        for name, (op, desc, _, _) in work.items():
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
