# Decision 0003: Answers to questionnaire 0003

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-16 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Questionnaire | `questionnaires/0003-state-machine.toml` |
| Unit | 1, the operation state machine (proposal 0002) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method and above
decision 0002 where they conflict, as decision 0002 does above the method.

## Answers

The owner's pasted answers, word for word. Changed from default: Q1, Q3, Q6.

- Q1 (alternative): The event is an error: the operation goes to Blocked and the event is routed like a need-info event.
- Q2 (default): Cancelled is final: no event leaves it. A second removal is rejected, with no action.
- Q3 (alternative): No. An applied answer or repair resets the block count to zero, so the next block goes to the
  orchestrator again.
- Q4 (default): Like the second: to a human, through the next questionnaire.
- Q5 (default): No. The retry count is kept; a repair that wants more retries must change the plan.
- Q6 (own answer): Block count reset
- Q7 (default): Yes. The driver routes the event and names a split as the first option; the orchestrator may still
  change the plan or ask a human.
- Q8 (default): Yes, with these answers. The statements that these answers reopen go through the loop again; the others
  become final.

## Clarifications

The orchestrator asked three follow-up questions, because a literal reading of Q1 and Q6 left cases open. The owner
chose the recommended option each time.

- **C1, row 1 under Q1.** When "a predecessor finishes" and not all predecessors are Done, the operation stays Planned
  and the driver does nothing. This is the normal case for an operation with several predecessors, not an error. Q1
  applies to every other failed guard and every unlisted event.
- **C2, Done under Q1.** A Done operation is already merged. An event other than "an upstream statement reopens" (row
  10) or "a repair removes the node" (row 11) leaves it Done, with no action. Cancelled stays final (Q2).
- **C3, retries under Q6.** On a redo (Done to Planned), only the block count goes to zero. The retry count is kept,
  as Q5 keeps it on a repair.

## The machine after this decision

| Case | Before | After |
| --- | --- | --- |
| A guard fails (rows 2, 3, 6, 9), or no row lists the event (except on Done and Cancelled) | Rejected, operation unchanged | Blocked, block count up by one, routed like need-info (Q1) |
| Row 1 guard fails | Rejected, operation unchanged | The same (C1) |
| Stray event on Done | Rejected | The same (C2) |
| Any event on Cancelled | Rejected | The same (Q2) |
| Row 9, a valid repair | Counters kept | Block count to zero, retry count kept (Q3, Q5) |
| Row 10, a redo | Counters kept | Block count to zero, retry count kept (Q6, C3) |
| A third or later block | Next questionnaire (OPEN) | Next questionnaire (Q4) |
| Row 8 action | Route and ask for a split (OPEN) | The same (Q7) |

Q3 and Q6 go against the method's sentence "If the same operation is blocked a second time, the driver asks a human
directly": after a repair or a redo, the next block goes to the orchestrator again. The owner chose this; the report
records it as a change the method text should follow.

## Statements

- s01 does not change: row 1 keeps its behavior (C1). Its freeze becomes final (Q8).
- s02 to s10 reopen, because the answers change their rows or close the open choices they left free.
