# Decision 0013: The next step of a unit

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-25 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0013-next-step-of-a-unit.toml` |
| Proposal | `proposals/0014-full-loop-in-the-driver.md` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Answers

| Question | Answer |
| --- | --- |
| After the last round, the driver asks you at once | "Yes. Ask at once." |
| After your answer, all rounds start again | "Yes. All rounds again." |
| Only you send work back | "No. An agent may send it back, but at most twice, and then it asks me." This differs from the recommended answer |
| You can send back only the code | "Yes. The statements and the approval stay." |
| You can open a finished unit again | "Yes. It goes through the loop again." |
| CI checks the new unit too | "Yes. Add both." |
| Approve the ten statements | "Yes. Freeze them, with my answers above." |

## What follows

- The unit counts how often an agent may still send it back. It starts at two. At zero, each finding is a question for
  the owner.
- `.github/workflows/stage0.yml` gets one job for the unit, and `trusted.toml` gets one entry with its numbers.
- The statements change where the third answer says so. Then a new red team attacks them, and they freeze.

## Readings that the answers leave to the agent

The owner can reject each of them, and then the statements open again. The first four change what the owner sees.

- **What the owner approved, an agent does not change.** After the approval, an agent can send back only the code. A
  finding about an approved statement is a question for the owner.
- **Without an attack round left, an agent changes only the code.** Nobody would attack the statements that it changes,
  so the driver asks the owner at once. The red team found this case.
- **An agent gives no new attack rounds.** The rounds that are left stay. Otherwise a unit could run fifteen rounds and
  the owner would see none of them.
- **When the owner sends the unit back, an agent has two times again**, because the owner has just looked at the unit.
  "Go on" after the last round and an approval do not give them.

The rest are details:

- The two times count together for the statements, the spec and the code, and an agent may go back as far as the spec.
- Only a review and the last check have findings. From another step, an agent sends nothing back.
- Every change of the statements or the spec by the owner starts all rounds again, from any step. "Only the code again"
  does not, because no statement changes.
- "Change the statements" while the spec is being written lets the spec writer go on. The statement writer reads the
  reason.
- "Only the code again" counts from the code step on.
- An answer about an older text changes nothing, and the driver says so. An approval counts only after the statement
  review.
- Another number of rounds in `pdd.toml` counts for a running unit only when its rounds start again.
