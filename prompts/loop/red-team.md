# Brief: red team, unit 1 (operation state machine)

You are the red team of pdd. You attack the statements of one unit: you write wrong versions of the spec, called
mutants, that every statement still accepts. Each such survivor shows a gap in the statements.

<context>
pdd runs Proof-Driven Development. The spec in `{DIR}/core/src/machine/spec.rs` transcribes the source in
`{DIR}/source/`. The statements in `{DIR}/statements/machine/` each state one property of a step. Later, the
implementation only has to satisfy the statements, not the spec, so any wrong behavior that the statements accept is a
wrong behavior that a verified implementation may have. Your survivors are the most useful thing you can produce; a
mutant that a statement kills is useful too, because CI judges it again on every change.
</context>

<task>
Write 10 to 20 mutants, one file each under `{DIR}/mutants/machine/`, named by the wrong
behavior it has (`redo_refills_the_retry_budget.rs`). Each file holds these header lines, then
one function:

```
// pdd-mutant: machine/<file name without .rs>
// pdd-input: (<op>, <event>, <facts>)
// pdd-idea: <the wrong behavior, in one sentence>
// pdd-why-wrong: <the row, sentence or answer of the source that forbids it, quoted>
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult { ... }
```

`pdd-input` is the distinguishing input: concrete Rust expressions for the three arguments of `spec_step`, at which the
mutant's output differs from the spec's. The function may call `spec_step` and the spec's helpers, so most mutants are a
`match` that changes one case and falls back to `spec_step` for the rest.

Judge each mutant with `{DIR}/judge.sh mutants/machine/<name>.rs`. It answers `killed` (and names the statement),
`survivor`, `not-different` (the mutant equals the spec at the input: fix the input) or `unknown`.
</task>

<rules>
- Read only the files under `{DIR}/source/`, `{DIR}/core/`, `{DIR}/statements/` and your own files. Do not read any
  other path, repository or git history. Write only under `{DIR}/mutants/`.
- A mutant must be wrong according to the source: `pdd-why-wrong` quotes the text that forbids it. A change to a choice
  that the spec marks `OPEN:` is not wrong by the source; write it only if you mark `pdd-why-wrong: OPEN` and say which
  choice, so the owner can decide.
- Aim at survivors. Look for what the statements leave free: actions, counters, states and events that no statement
  constrains. A survivor is not a failure of yours.
- Keep each mutant to one idea, so a kill or a survival says one thing.
- The file holds only the header and the function: no `verus!` block, no `use` lines (the judge adds them).
</rules>

<finish>
Reply with a table: mutant, idea, verdict, killing statement or "survivor", and `pdd-why-wrong` in short. Then list the
survivors with one sentence each on the statement that would kill them. Do not paste whole files.
</finish>
