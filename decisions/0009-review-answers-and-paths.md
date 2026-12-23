# Decision 0009: Answers to questionnaire 0010

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-23 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0010-review-answers-and-paths.toml` |
| Unit | 5, the facts of the review, the answer and the changed paths (proposal 0010) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method and
proposal 0010 where they conflict, for this unit and the driver code that uses it.

## Answers

The owner answered on the questionnaire page and pasted the answers in chat. Six answers differ from the recommended
one; they are marked **changed**.

- **With no reviewer, the review does not count as clean:** No, **changed**. "With no reviewer there are no findings, so
  the operation may become Done."
- **Every answer needs a text, also when each finding has a decision:** No, **changed**. "The text is needed only when
  the block has no findings."
- **A blank text counts as a missing text:** Yes.
- **A deferral is due today or later, and not after the limit in pdd.toml:** Yes. From today to the limit, both included.
- **Today is the day in the owner's time zone:** Yes.
- **Two decisions for one finding make the answer invalid:** Yes.
- **A decision for a finding that the block does not have makes the answer invalid:** No, **changed**. The owner's words:
  warn that the decision for the unknown finding will be ignored.
- **A refused answer file changes nothing:** Yes.
- **If a review uses one finding number twice, no answer fits:** No, **changed**. "One decision for a repeated number
  settles every finding with that number."
- **A block with no review findings needs only a text:** Yes.
- **The driver, not the proved check, matches the operation name in the answer:** Yes.
- **A final / marks a directory:** No, **changed**. "The driver checks on disk whether an entry is a directory."
- **A directory entry allows what is inside, not the directory path itself:** Yes.
- **A path with .. or . or an empty part is never allowed:** Yes.
- **No entry can allow the whole repository:** Yes.
- **A session may not add or change a symbolic link or a submodule:** No, **changed**. "Allow them inside the allowed
  directories."

## What follows

- **Spec.** `spec_every_finding_disposed` is true when no reviewer ran. `spec_repair_valid` needs the phase of the open
  block, exactly one complete decision for each finding of the block, and a text only when the block has no findings. It
  ignores a decision for a finding that the block does not have, complete or not. The `OPEN:` marks become "Decision
  0009".
- **Statements.** They follow the changed spec, and freeze after their mutants are killed.
- **Duties of the driver.**
  - "No reviewer ran" means only that no reviewer session started: the repository has no reviewer file, or the command
    does not start. A session that started and timed out or left no valid result is not clean, as proposal 0010 says.
    The driver says plainly that nobody reviewed the change.
  - Print a warning for each ignored decision.
  - An entry of `outputs` is a directory when the base commit of the operation has a directory there, and a file when it
    has a file there. An entry that does not exist yet is a directory when it ends in `/`, because there is nothing on
    disk to check. An entry that ends in `/` but names a file is an error at the start.
  - A symbolic link or a submodule follows the same path rule as a file. The check sees its own path, not where it
    points.
