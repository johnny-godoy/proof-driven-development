# Decision 0010: Answers to questionnaire 0011

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-23 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0011-what-may-start.toml` |
| Unit | 6, what may start (proposal 0011) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method and
proposal 0011 where they conflict, for this unit and the driver code that uses it.

## Answers

The owner answered on the questionnaire page and pasted the answers in chat. Four answers differ from the recommended
one; they are marked **changed**. Two answers clashed, or left a direction open, so the owner answered one more question
about each in chat; they are marked **asked again**.

- **The driver finds the order, and the proved check only confirms it:** Yes.
- **Naming the same predecessor twice is harmless:** Yes. Accept it.
- **A limit of 0 sessions is a mistake in pdd.toml:** Yes. Stop with an error.
- **An operation keeps waiting when its predecessor is cancelled:** No, **changed**. "Cancel the operations that wait for
  it too."
- **A reopened predecessor is no longer finished:** Yes, **asked again**. The first answer was "The old merged version is
  enough". It clashed with the next one. Asked with an example, the owner chose: the operations that started drop their
  branch, and all of them wait for the corrected version. This is what the method says.
- **Reopening an operation throws away the unfinished work that was built on it:** Yes. Drop the branch, free the files
  and start again.
- **The promise that the plan never gets stuck needs conditions:** Yes. Use the version with conditions.
- **A predecessor whose state is unclear counts as not finished:** Yes. Wait.
- **A file and a path below it count as the same place:** Yes. The second one waits.
- **Reading a file that another operation changes is allowed:** No, **changed** and **asked again**. "An operation also
  waits when a file in its inputs is held by another one." Asked about the other direction, the owner chose both ways: an
  operation that wants to change a file waits while another operation that reads it is not merged or cancelled.
- **A second attempt does not wait for its own files:** Yes. Its own files are free for it.
- **Names that differ only in upper and lower case are different files:** Yes. Two files, as in git.
- **A cancelled operation holds its files until its session has really ended:** No, **changed**. "Free the files at once."
- **If you change the outputs of an operation that already ran, it keeps the old files and gets the new ones later:** Yes.
- **Deleting the file of a started operation does not free its files:** Yes. Only a merge or a cancel frees them.
- **A merged operation that is reopened holds no files until its new session starts:** No, **changed**. "The reopened
  operation reserves its files at once."

## What follows

- **Files in conflict.** Two operations conflict when one of them may write a path that the other one may write or reads:
  their `outputs` overlap, or the `inputs` of one overlap with the `outputs` of the other. Two operations that only read
  the same file do not conflict. An operation holds its `inputs` as long as its `outputs`.
- **Spec.** `spec_free_capacity` gets the inputs too. The other three checks stay the same. The `OPEN:` marks become
  "Decision 0010".
- **Duties of the driver.**
  - When an operation is cancelled, cancel each unfinished operation that names it in `after`, and do the same for each
    operation that this cancels. An operation that is Done stays as it is, merged or not, and what waits for it stays
    too. If it reopens later, it waits for a Cancelled operation, so the driver cancels it then. Cancelled is final, so
    the driver names all these operations before the owner confirms the cancel.
  - Refuse a plan with a new operation that waits for a Cancelled one, and name both. The new one could never start.
  - A cancelled operation holds nothing. Its session can still write for a moment, but only in its own worktree, and
    that branch is never merged. The session counts under the limit until its process has ended.
  - When an operation reopens, the driver stops the session of each operation behind it that has started, drops the
    branch and frees the files. The state machine blocks such an operation. The driver writes the answer to that block
    itself, because the owner decided it here, so the operation becomes Ready and waits for the new version.
  - The same holds when the owner changes the plan and a started operation now needs a commit that is not in the base
    commit of its worktree. Without a new worktree it would wait for ever.
  - An operation that reopens for its own sake reserves its `inputs` and `outputs` at once, if everything before it is
    finished. If something before it is not finished, it reserves nothing until that is finished, and it gives up its
    reservation when something before it reopens. Otherwise the two could wait for each other.
  - Another operation may already hold a file that a reopened one reserves, because it took the file after the merge. So
    a reservation blocks only operations whose own hold or reservation is newer. The age is the position in the event
    log, then the place in the sorted plan. A hold keeps the age of the reservation that it came from. So two operations
    are never both older than the other.
  - Look for a circle of waits each time nothing can start, whatever caused it, and name its operations.
