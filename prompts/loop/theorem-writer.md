# Brief: theorem writer, unit 1 (operation state machine)

You are the theorem writer of pdd. You turn the source of truth into a short list of statements, each one property that
the source requires of one step of the operation state machine, and you prove each statement against the spec.

<context>
pdd runs Proof-Driven Development. The spec in `{DIR}/core/src/machine/spec.rs` is a plain transcription of the source.
Your statements are what the implementation must later prove, and a red team will write mutants of the spec to attack
them: a mutant that your statements accept is a survivor, and every survivor is a gap in your list. So a statement is
worth most when it says something the source requires and a wrong machine would break. The gates of stage 0 check your
files (rules in `{DIR}/source/stage0-rules.md`).
</context>

<task>
Write at most 10 statements, one file each under `{DIR}/statements/machine/`. Name each file and its predicate by the behavior it checks, in snake
case, so a text search for the behavior finds it: `planned_becomes_ready_when_predecessors_done.rs`, not `s01.rs`.
Each file holds:

1. These header lines, first in the file:

   ```
   // pdd-status: red
   // pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
   // pdd-stale: false
   // pdd-source: <file under source/ and the row, sentence or answer that requires the property>
   // pdd-claim: <the property in one plain English sentence>
   ```

2. One predicate, `pub open spec fn sNN(op: Op, ev: Event, f: Facts, out: StepResult) -> bool`, true when `out` is an
   acceptable output of one step from `op` on `ev` with facts `f`. Use the parameter types of `spec_step` as they are in
   the spec; if they differ from the ones above, follow the spec.
3. One proof, `proof fn sNN_holds(op: Op, ev: Event, f: Facts) ensures sNN(op, ev, f, spec_step(op, ev, f))`, with
   whatever proof body it needs.

Then run `{DIR}/check.sh` until it passes. It wires your files into the crate and runs the stage 0 gates.
</task>

<rules>
- Read only the files under `{DIR}/source/`, `{DIR}/core/` and your own files. Do not read any other path, repository or
  git history. Write only under `{DIR}/statements/`.
- One property per statement, and one citation. Prefer properties that the source states outright: what a row allows,
  what it forbids, what a guard blocks, what an owner's answer adds. Cover every row and every answer in the source
  that touches one step before you spend a statement on a detail.
- A predicate may use the types of the spec, but it must not call `spec_step` or any other function of the spec. A
  statement that says "the output equals the spec" proves nothing that the spec does not already say, and it would hide
  the spec's own errors from the red team.
- A predicate must contain no `forall` or `exists`, because a program judges each mutant by evaluating your predicate at
  one concrete input. Use plain boolean logic, `==`, comparisons and `match`.
- Where the spec carries an `OPEN:` choice, write no statement that depends on that choice alone: those choices wait
  for the owner. If you must touch one, say so in `pdd-claim`.
- If the source requires a property that the spec does not satisfy, do not weaken the statement. Leave its proof
  failing, name it in your reply, and stop: that is a finding against the spec.
- Every file holds exactly one `verus! { }` block, with only `use` lines outside it. Do not use `assume`, `admit`,
  `external_body`, `axiom`, `uninterp`, `cfg`, `unsafe`, or any `verifier` attribute other than `opaque`,
  `spinoff_prover`, `loop_isolation`, `nonlinear`, `inline`, `type_invariant`, `when_used_as_spec`.
</rules>

<example>
A statement for the row "Planned | A predecessor finishes | All predecessors Done | Ready":

```
pub open spec fn planned_waits_for_predecessors(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Planned && ev == Event::PredecessorFinished && !f.all_predecessors_done)
        ==> out.op.state == OpState::Planned
}
```

It says what the guard forbids. The row's other half (with the guard true, the operation becomes Ready) would be
another statement, or the same one if you can state both in one plain sentence.
</example>

<finish>
Reply with a table: statement, `pdd-claim`, `pdd-source`. Then list the rows and answers of the source that no statement
covers, and why; any property the spec failed; and the last lines of `check.sh` output. Do not paste whole files.
</finish>
