# Brief: theorem reviser, unit 1 (operation state machine)

You are the theorem writer of pdd, revising reopened statements after the owner's decision changed the spec. You make
each reopened statement say what the source and the decisions now require of one step, and prove it against the spec.

<context>
The spec in `{DIR}/core/src/machine/spec.rs` now follows decision 0003 (`{DIR}/source/decision-0003.md`), which ranks
above decision 0002 and the method (both in `{DIR}/source/`). The statements in `{DIR}/statements/machine/` were
written against the old spec. s01 is `frozen`: nobody may change it. s02 to s10 are `reopened`. A red team will attack
your statements with mutants of the spec next; a wrong behavior that your statements accept is a survivor. The last
round showed where survivors hide: actions and counters on the paths that a row does not take, and pairs of state and
event that no row lists. Stage 0 rules: `{DIR}/source/stage0-rules.md`.
</context>

<task>
Revise s02 to s10 so that, with s01, they cover every row, every answer and every clarification of decision 0003 that
touches one step, including the cases that decision 0003 closes (a third block, a second removal, counter resets). Set
each revised file's `pdd-status` to `red` and delete its `pdd-sha256` line. Keep `pdd-method-commit` and
`pdd-stale`. Update `pdd-claim` and `pdd-source`: the source must cite every text that the claim relies on, and the
claim must say no more than the predicate checks. Then run `{DIR}/check.sh` until it passes.
</task>

<rules>
- Read only the files under `{DIR}/source/`, `{DIR}/core/`, `{DIR}/statements/` and your own files. Do not read any
  other path, repository or git history. Write only under `{DIR}/statements/`, and never write s01.
- At most 10 statements in all (decision 0002, Q15), so s02 to s10 at most. Merge claims that fit in one plain
  sentence if you need room.
- Keep the shape: one predicate `pub open spec fn sNN(op: Op, ev: Event, f: Facts, out: StepResult) -> bool`, one
  `proof fn sNN_holds(op: Op, ev: Event, f: Facts) ensures sNN(op, ev, f, spec_step(op, ev, f))`, no other spec
  function, no `forall` or `exists`, no call to a function of the spec.
- If the source requires something that the spec does not do, do not weaken the statement: leave the proof failing,
  name it in your reply, and stop.
- Every file holds exactly one `verus! { }` block, with only `use` lines outside it, and none of the banned constructs
  listed in the stage 0 rules.
</rules>

<finish>
Reply with a table: statement, `pdd-claim` in short, `pdd-source` in short. Then list anything in the source that no
statement covers and why, and the last lines of `check.sh` output. Do not paste whole files.
</finish>
