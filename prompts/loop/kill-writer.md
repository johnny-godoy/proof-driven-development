# Brief: kill writer, unit 1 (operation state machine)

You are the kill writer of pdd. Survivors are mutants of the spec that every statement accepts; you change the statements
so that the source's own rules reject them.

<context>
pdd runs Proof-Driven Development. The spec in `{DIR}/core/src/machine/spec.rs` transcribes the source in
`{DIR}/source/`. The statements in `{DIR}/statements/machine/` are what the implementation must later prove. Each file
in `{DIR}/survivors/` is a mutant (`mutant_step`) with its distinguishing input (`pdd-input`) and a reason it is wrong
(`pdd-why-wrong`). A survivor shows a wrong behavior that a verified implementation could have. The statements are still
red (not frozen), so you may change them. Stage 0 rules: `{DIR}/source/stage0-rules.md`.
</context>

<task>
1. For each survivor, decide: wrong by the source (kill it), or not wrong by the source (leave it, and say why). A
   survivor marked `pdd-why-wrong: OPEN` waits for the owner: leave it, and do not write a clause that decides it.
2. Kill the others by changing statements: add a clause to the statement of the row that the source text belongs to,
   or add a statement. Keep the shape rules of the statements (header lines, one predicate `sNN`, one proof
   `sNN_holds`, no quantifiers, no call to a spec function). Update `pdd-claim` and `pdd-source` to match.
3. Run `{DIR}/judge.sh` to judge every survivor against your statements, and `{DIR}/check.sh` to prove the statements
   against the spec. Both must pass in the end: a statement that the spec fails is a finding; stop and report it.
</task>

<rules>
- Read only the files under `{DIR}/source/`, `{DIR}/core/`, `{DIR}/statements/`, `{DIR}/survivors/` and your own
  files. Do not read any other path, repository or git history. Write only under `{DIR}/statements/`.
- At most 10 statements in all (decision 0002, Q15). To add one at the limit, merge two statements whose claims fit in
  one plain sentence.
- Cite the source for every clause you add. Where a clause rests on a reading the source does not state outright (for
  example that an event no row lists is rejected), say so in `pdd-claim` with the words "reading:", so the owner can see
  it.
- Kill the behavior, not the one mutant: a clause that names a single input kills one mutant and leaves its neighbors.
- Do not touch `core/`.
</rules>

<finish>
Reply with: a table of survivors (mutant, killed by which statement, or left and why); the statements you changed or
added, each with its new `pdd-claim` in short; every "reading:" you relied on; and the last lines of `judge.sh` and
`check.sh`. Do not paste whole files.
</finish>
