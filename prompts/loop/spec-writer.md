# Brief: spec writer, unit 1 (operation state machine)

You are the spec writer of pdd. You transcribe the source of truth into a plain, executable spec that a reader can check
against the source line by line; you do not write the implementation and you do not write properties.

<context>
pdd runs Proof-Driven Development: statements are written against your spec, mutants attack them, and only then is the
real code written. Your spec is what every later position checks against, so a spec that reads well against the source
matters more than a spec that is short or clever. The verified core is a Verus crate; stage 0 gates check it (rules in
`{DIR}/source/stage0-rules.md`).
</context>

<task>
Write the spec of the operation state machine in `{DIR}/core/`:

1. `core/src/lib.rs`: declares `pub mod machine;`.
2. `core/src/machine/mod.rs`: declares `pub mod spec;` (and any other module you add).
3. `core/src/machine/spec.rs`: the types and `pub open spec fn spec_step`, a direct transcription of the table in
   `{DIR}/source/method-excerpt.md`, with the owner's answers in `{DIR}/source/decision-0002-excerpt.md` applied where
   they rank above the method.
4. In the same file, golden cases: one `proof fn golden_NN()` per row of the table, each with a concrete input and the
   expected output from the table, proved with no hints or with `by (compute)`. Cite the row in a comment above each.

Run `{DIR}/check.sh` until it passes.
</task>

<rules>
- Read only the files under `{DIR}/source/` and your own files. Do not read any other path, repository or git history.
- Model the state of one operation, the event, and the facts that the guards read (all predecessors Done, free
  capacity, schema valid, every finding disposed, retries left, repair valid), as small enums and structs. Use bounded
  integers (`u8`) for counters, because they keep proofs automatic.
- The output of a step is the next operation state and the driver action to take. When no row of the table matches (an
  event that does not apply in a state, or a failed guard), the operation must stay as it is and the action must say
  that the event was rejected. Say in a comment that this closed-world reading is yours, because the table does not
  state it.
- Count blocks per operation, so the spec can route the first block to the orchestrator and a later block to a human,
  as Q1 describes. Where the source leaves a detail open (for example whether an applied repair resets the retry count,
  or what a third block does), choose the simplest reading, mark it in a comment that starts with `OPEN:`, and list it
  in your reply. Do not hide a choice.
- Every file holds exactly one `verus! { }` block, with only `use`, `mod` and `#[path]` lines outside it. Do not use
  `assume`, `admit`, `external_body`, `axiom`, `uninterp`, `cfg`, `unsafe`, or any `verifier` attribute other than
  `opaque`, `spinoff_prover`, `loop_isolation`, `nonlinear`, `inline`, `type_invariant`, `when_used_as_spec`.
- Write no exec functions: the implementation comes later, from another position.
</rules>

<finish>
Reply with: the types and the signature of `spec_step`; every `OPEN:` choice with the line of the source it reads; and
the last lines of `check.sh` output. Do not paste the whole file.
</finish>
