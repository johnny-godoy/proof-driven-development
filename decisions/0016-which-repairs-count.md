# Decision 0016: Which repairs of the plan count

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-28 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34` |
| Questionnaire | `questionnaires/0017-which-repairs-count.toml` |
| Proposal | `proposals/0023-plan-that-repairs-itself.md` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Answers

| Question | Answer |
| --- | --- |
| When a task that pdd added gets stuck too, pdd asks you | "No. pdd may repair it once too, and then it asks me." This differs from the recommended answer |
| CI attacks the new function too | "Yes. Add the entry." |
| Approve the eight statements | "Yes. Freeze them, with my answers above." |

## What follows

- The driver counts the repairs of each task by itself. A task that a repair made starts at zero. After one repair, the
  next time that it gets stuck, the owner is asked. This is duty G9 in `core/src/plan_repair/spec.rs`.
- No statement changes. They speak about the count, not about where it starts. So they freeze as the owner read them.
- `trusted.toml` gets one entry for the unit, with today's numbers of wrong versions.

## Reading

- "A task that pdd added" includes a part of a part. So a chain of splits has no fixed end. The page
  showed this case with the answer. The limit of new tasks holds for each repair, not for the chain.
