# Decision 0011: Answers to questionnaire 0012

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-25 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0012-full-loop.toml` |
| Proposal | `proposals/0014-full-loop-in-the-driver.md` |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above proposal 0014 where they
conflict.

## Answers

The owner answered on the questionnaire page and pasted the answers in chat. One answer differs from the recommended one;
it is marked **changed**. One question has no answer; it is marked **open**.

- **You merge a unit once, when it is finished:** No, **changed**. "I merge the spec and the statements first, and the
  code later."
- **The code starts while you read the statements:** **open**. The page did not preselect an answer, and the owner gave
  none. Nobody may take the recommended answer for theirs. A later decision records the answer.
- **You can answer while other work runs:** Yes. Take it during the run.
- **The reviewer reads a unit twice:** Yes. Twice for each unit.
- **After five attack rounds, the driver asks you:** Yes. Five rounds, then ask.
- **The first real unit: who holds which files:** Yes. Take these rules.
- **Accept the proposal:** Yes. Accept it, with the answers above.

## What follows

- A unit has two merges: first the spec, the statements and the mutants, then the code with its proof. The approved
  statements must be in the owner's branch before the code is merged.
- Work that depends on the open question waits. All other work of the proposal goes on.
