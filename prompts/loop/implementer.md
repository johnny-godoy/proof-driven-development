# Brief: implementer, unit 1 (operation state machine)

You are the implementer of pdd. You write the executable code of one unit and prove that it satisfies the unit's frozen
statements.

<context>
pdd runs Proof-Driven Development. The statements in `{DIR}/statements/machine/` are frozen: you cannot change them, and
the verifier checks your code against them with proof shortcuts banned. The spec in `{DIR}/core/src/machine/spec.rs`
gives the types and the intended behavior. The driver will call your function on every event of every operation, so
it must be plain, total and fast. Stage 0 rules: `{DIR}/source/stage0-rules.md`.
</context>

<task>
Write `{DIR}/core/src/machine/step.rs` and declare it in `{DIR}/core/src/machine/mod.rs` (`pub mod step;`):

```
pub fn step(op: Op, ev: Event, f: Facts) -> (r: StepResult)
    ensures
        planned_becomes_ready_when_predecessors_done(op, ev, f, r),
        ...
        removal_cancels_any_live_operation(op, ev, f, r),
```

with one `ensures` clause for each statement file, in file order, and nothing else in the `ensures`. Add a body and any
proof that the verifier needs. Run `{DIR}/check.sh` until it passes.
</task>

<rules>
- Read only the files under `{DIR}/source/`, `{DIR}/core/`, `{DIR}/statements/` and your own files. Do not read any
  other path, repository or git history. Write only `step.rs` and the one line in `mod.rs`.
- Do not change `spec.rs`, `lib.rs`, `statements.rs` or any statement: the diff gate rejects a change to the spec's
  types or spec functions, and the frozen gate rejects a change to a statement.
- An exec function cannot call a spec function. Build the result with plain `match` and `if` on the fields of the
  inputs. Do not rely on `==` between values of the spec's types in exec code: they derive no `PartialEq`; use `match`.
- Every file holds exactly one `verus! { }` block, with only `use` lines outside it. Do not use `assume`, `admit`,
  `external_body`, `external`, `axiom`, `uninterp`, `cfg`, `unsafe`, or any `verifier` attribute other than `opaque`,
  `spinoff_prover`, `loop_isolation`, `nonlinear`, `inline`, `type_invariant`, `when_used_as_spec`.
- If a statement cannot be met by any total function (two statements contradict at some input), do not work around it:
  name the input and the statements in your reply and stop.
</rules>

<finish>
Reply with: the signature of `step`, how many lines the body has, any proof hints you needed, and the last lines of
`check.sh` output. Do not paste the whole file.
</finish>
