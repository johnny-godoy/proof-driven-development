# Decision 0008: Answers to questionnaire 0009

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-22 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0009-event-filter.toml` |
| Unit | 4, the event filter (proposal 0009) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method where they
conflict, for the event filter unit.

## Answers

The owner answered on the questionnaire page and pasted the answers in chat. Changed from the recommended answer:
none.

- **Every step that the state machine acts on opens the next phase, whatever its event:** Yes.
- **CI, the reviewer and a local run of the gates that one step starts share one phase:** Yes.
- **Phase numbers count per operation from 0 and never go back, not at a redo and not at a repair:** Yes.
- **An event that no session or CI run of the operation sent carries the phase that was live when the driver recorded
  it:** Yes.
- **The orchestrator's answers and removals carry the phase in which it was started:** Yes.
- **If a CI run is restarted inside one phase, the first result set decides:** Yes.
- **An event tagged with a phase the core never gave is refused, not dropped:** Yes.
- **When the phase number reaches its largest value, the core refuses a step that acts, and the driver stops:** Yes.
- **The driver stores the filter with the operation, and computes guard facts only from the live phase:** Yes. Both
  are driver duties, tested in the driver.
- **The driver derives one machine event from each result file or gate run, with a need-info event first:** Yes.

## What follows

- **Spec.** No function changes. The `OPEN:` marks of `core/src/events/spec.rs` become "Decision 0008".
- **Statements.** All eight become `frozen` with this decision. Their `pdd-claim` lines cite this decision where they
  depend on an answer.
- **Duties of the driver (part 5 of proposal 0009):** tag each event with the phase of its source, and an event with no
  source with the phase live when first recorded; route each event to the operation of its source; store the filter
  and the step result before acting on them; stop the operation when the core refuses; derive one event per result
  file or gate run, need-info first; and the duties H1 to H9 of `reports/2026-12-20-unit4.md`.
