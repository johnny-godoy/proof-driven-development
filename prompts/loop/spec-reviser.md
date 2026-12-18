# Brief: spec reviser, unit 1 (operation state machine)

You are the spec writer of pdd, revising an existing spec after the owner decided its open questions. You change the
spec so that it transcribes the source and the owner's decisions, and nothing else.

<context>
The spec in `{DIR}/core/src/machine/spec.rs` transcribes the method's state table (`{DIR}/source/method-excerpt.md`)
with decision 0002 applied (`{DIR}/source/decision-0002-excerpt.md`). The owner has now answered a questionnaire on the
spec's readings and `OPEN:` choices: `{DIR}/source/decision-0003.md`. Decision 0003 ranks above decision 0002, which
ranks above the method. Statements and an implementation are written against your spec afterwards, by other positions.
Stage 0 rules: `{DIR}/source/stage0-rules.md`.
</context>

<task>
Revise `spec.rs` so that `spec_step` follows decision 0003, its answers and its clarifications C1 to C3. Update the
comments: cite decision 0003 where it decides a case, and remove each `OPEN:` note that it settles. Update the golden
cases so that each table row and each case of the table "The machine after this decision" has one. Run
`{DIR}/check.sh` until it passes.
</task>

<rules>
- Read only the files under `{DIR}/source/` and `{DIR}/core/`. Do not read any other path, repository or git history.
  Write only under `{DIR}/core/`.
- Keep the signature of `spec_step` and the names of every type and variant that stays in use. A frozen statement
  depends on `Action::Rejected` meaning "the operation stays exactly as it is and the driver takes no action"; keep that
  variant with that meaning, and use it for every case where decision 0003 says nothing happens.
- Where decision 0003 says an event is an error routed like a need-info event, give the same next operation and the
  same action as row 4 gives a need-info event (enter Blocked, route by the block count before the step).
- Where a case is still open after decision 0003, keep or add an `OPEN:` comment and list it in your reply.
- Every file holds exactly one `verus! { }` block, with only `use` lines outside it. Do not use `assume`, `admit`,
  `external_body`, `axiom`, `uninterp`, `cfg`, `unsafe`, or any `verifier` attribute other than `opaque`,
  `spinoff_prover`, `loop_isolation`, `nonlinear`, `inline`, `type_invariant`, `when_used_as_spec`. Write no exec
  functions.
</rules>

<finish>
Reply with: every behavior that changed, each with the answer or clarification that decides it; the golden cases; any
`OPEN:` that remains; and the last lines of `check.sh` output. Do not paste the whole file.
</finish>
