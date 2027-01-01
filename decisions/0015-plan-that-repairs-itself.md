# Decision 0015: What the plan may change without the owner

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-28 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method/` at `a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34` |
| Questionnaire | `questionnaires/0016-plan-that-repairs-itself.toml` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Answers

The owner wrote in chat: "I agree with all recommended answers". Those are:

| Question | Answer |
| --- | --- |
| A split task comes back as one pull request | "Yes. One pull request, one commit for each part." |
| pdd may use an answer that you already gave | "Yes, with the exact quote. I see it in the pull request." |
| A new task may change a file that you did not name | "Yes. The pull request says so at the top." |
| At most four new tasks for one stuck task | "Yes. Four, and then it asks me." |
| A postponed problem comes back by itself | "Yes. When a session is free, and at the latest a week before." |
| A late problem stops merges of the same files | "Yes. Only the same files." |
| Build it | "Yes. Build it, with my answers above." |

## What follows

- `proposals/0023-plan-that-repairs-itself.md` is accepted, with its list of changes to the trusted base.
- The four of "at most four new tasks" is the value when `pdd.toml` gives none.
- The limit counts the new tasks of one repair. After an answer of the owner, the count starts again, like the count of
  blocks. This is a reading of the answer, and not its words.
