# Decision 0012: The code may start before the statements are approved

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-25 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0012-full-loop.toml`, the question that decision 0011 left open |
| Proposal | `proposals/0014-full-loop-in-the-driver.md` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Answer

The owner answered in chat: "the code may start before statement approval".

## What follows

- After the attack and the statement review, the driver marks the statements `provisional` and starts the code. It does not
  wait for the owner.
- When the owner rejects or changes a statement, the unit goes back to the attack, and the code that was built on the old
  text starts again. The owner accepts that this work can be wasted.
- The start is all that changes. The code is finished and ready to merge only when the owner approved every statement, on
  the same text that the code was proved against, and merged the statements first (decision 0011).
