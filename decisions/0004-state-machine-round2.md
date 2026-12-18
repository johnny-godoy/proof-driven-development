# Decision 0004: Answers to questionnaire 0004

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-18 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Questionnaire | `questionnaires/0004-state-machine-round2.toml` |
| Unit | 1, the operation state machine (proposal 0002) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above decision 0003,
decision 0002 and the method where they conflict.

## Answers

The owner's pasted answers, word for word. Changed from the recommended answer: none.

- **Planned operations ignore unexpected events:** Yes. The event is ignored, as on a finished operation. Only "all
  predecessors finished" makes it ready.
- **A blocked operation ignores its session's timeout:** Yes. A timeout on a stopped operation is ignored.
- **Late or repeated events are ignored:** Yes. A late or repeated event is ignored. Only an event that no rule could
  explain stops the operation.
- **The count of stops ends at 255:** Yes. The count stays at 255. Every count from 1 up routes the same way, so the
  limit changes nothing else.
- **Fix the source cited by the first rule:** Yes. Reopen it, fix the two header lines, and freeze it again.
- **Approve the other nine rules as final:** Yes, with these answers.

## Clarifications

The answer on late or repeated events needs an exact test. The orchestrator asked two follow-up questions, and the
owner chose the recommended option both times.

- **The test for a late or repeated event.** An event is ignored when a rule could have applied it earlier in the same
  attempt, and the operation could have moved from that state to where it is now. An attempt ends at a redo ("an
  upstream statement reopens" on Done). Example: a second "a gate fails" from the same CI run arrives after the
  operation went back to Ready. The first copy was applied on Gating, and Gating leads to Ready, so the copy is ignored.
- **What still stops an operation.** The first follow-up question gave a wrong example: it said that "all gates pass"
  on a running operation is an error. Under the test it is ignored, because the operation can go from Gating back to
  Ready and then to Running, so the gate result can arrive late. The orchestrator corrected this in a second question,
  and the owner kept the test. Only two cases remain errors:
  1. A failed check: no free capacity (Ready, "the schedule assigns a slot"), an invalid result (Running, "result file
     written"), an undisposed review finding (Gating, "all gates pass"), or an invalid repair (Blocked, "answer or
     repair applied").
  2. "An upstream statement reopens" on an operation that is Ready, Running, Gating or Blocked. Only Done applies this
     event, and an attempt never leaves Done, so no earlier step explains it. The operation stops and the event goes to
     the orchestrator, which decides what to do.

## The machine after this decision

| Case | Before | After |
| --- | --- | --- |
| An event other than "a predecessor finishes" or "a repair removes the node" on Planned | Error: Blocked, routed | Ignored: the operation is unchanged and the driver does nothing |
| A timeout on Blocked | Error: Blocked, block count up by one, routed | Ignored |
| Any other event that no row lists for Ready, Running, Gating or Blocked, except "an upstream statement reopens" | Error | Ignored |
| "An upstream statement reopens" on Ready, Running, Gating or Blocked | Error | The same |
| A failed check (rows 2, 3, 6 and 9) | Error | The same |
| The block count at 255 | Stays at 255 (open choice) | The same, decided |
| Done, Cancelled, and row 1 with its check false | Ignored | The same |

"Ignored" is the existing action `Rejected`: the operation stays exactly as it is and the driver takes no action.

## Statements

- The rule that a planned operation becomes ready when its predecessors are done
  (`planned_becomes_ready_when_predecessors_done`) reopens. Only its `pdd-source` and `pdd-claim` lines change; its
  check stays the same.
- The rule on unlisted events (`unlisted_events_block_except_on_done_and_cancelled`) reopens, because these answers
  change its cases.
- Each other rule becomes final, unless the new spec breaks its proof. In that case it reopens too, and the report says
  so.
