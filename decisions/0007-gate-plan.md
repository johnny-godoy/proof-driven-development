# Decision 0007: Answers to questionnaire 0007

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-19 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0007-gate-plan.toml` |
| Unit | 3, the gate plan (proposal 0007) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method where they
conflict, for the gate plan unit.

## Answers

The owner answered on the questionnaire page, then settled two answers in chat. Changed from the recommended answer:
the no-plan rule for one kind, the budget of an unnamed kind, and a table that names a kind twice.

- **Two gates with the same cost rank run in the byte order of their names:** Yes.
- **Two gates of a kind with the same name give no plan, and the driver checks every kind when it starts:** No. The
  schema check of the gate files rejects two files with the same name. Settled in chat with the next answer: the core
  also gives no plan for any kind when two gate files share a name ("Core rejects any repeat"), so the statements fix
  the plan with no assumption.
- **Gate names are unique across all kinds:** Yes. Names are unique across all gate files.
- **A gate that names a kind twice is in its plan once:** Yes.
- **The `when` field of a gate does not filter the plan in this unit:** Yes. A later unit decides.
- **The plan lists every gate of the kind; one fail already gives fail:** Yes.
- **A kind with no gate fails:** Yes. An empty plan gives fail.
- **An unknown result gives fail:** Yes.
- **A gate with no result, or with the result of another gate in its place, gives fail:** Yes.
- **Runs after the last gate of the plan are ignored:** Yes.
- **The self-test results of a gate come with its run:** Yes, in the order of the gate file.
- **Control results come from the current version of the gate:** Yes. The driver reruns the controls on every change
  of a gate and hands over only fresh results.
- **A negative control that gives unknown leaves the gate broken:** Yes.
- **A negative control with no result leaves the gate broken:** Yes.
- **A kind that the retry table does not name has no budget, and the driver stops:** No. The owner asked for a default
  budget, and chose in chat: 0 retries. The operation runs once, and its first failure goes to the orchestrator.
- **If the retry table names a kind twice, the first line counts:** No. The core rejects such a table.

## What follows

- **The spec changes in the pull request of unit 3, before it merges:**
  - `spec_plan` gives `None` when two gates of the input share a name, whatever their kinds.
  - `spec_verdict` gives fail for an empty plan.
  - `spec_retry_budget` gives `None` when two lines of the table name the same kind (the table is rejected), else
    `Some` of the number of the first line that names the kind, else `Some(0)`.
- **Statements.** The statements that read these choices change with the spec, and all ten become `frozen` with this
  decision. Their `pdd-source` lines cite this decision where they depend on an answer.
- **Duties of the driver unit:** check the gate files against their schema, unique names included; stop before any
  agent starts when the core gives no plan or rejects the retry table (ask for the plan of every kind at start); rerun
  the negative controls on every change of a gate and hand over only fresh results, in the order of the gate file.
