# Decision 0005: Answers to questionnaire 0005

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-18 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Questionnaire | `questionnaires/0005-state-machine-round3.toml` |
| Unit | 1, the operation state machine (proposal 0002) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above decision 0004,
decision 0003, decision 0002 and the method where they conflict.

## Answers

The owner's pasted answers, word for word. Changed from the recommended answer: none.

- **A reopen on a live operation routes like any other stop:** Yes. A reopen routes like any other stop, by the count
  of stops.
- **The driver drops late copies of events from an old session or CI run:** Yes. The driver drops events from an old
  session or CI run; the state machine stays as it is.
- **Approve the last two rules as final:** Yes, with these answers.

## What follows

- **Routing.** The first answer settles the conflict inside decision 0004: its sentence "the event goes to the
  orchestrator" yields to its table. The spec and the rule on unexpected events already route a reopen on a live
  operation by the count of stops, so nothing changes.
- **A duty of a later unit.** The driver tags each event with the session or CI run it comes from, and drops an event
  from an older session or CI run before it reaches the state machine. Example: after a retry, a late "a gate fails"
  from the first CI run reaches the operation at the gates of the second run; the driver drops it, so it uses no
  retry. The unit that builds the driver's event intake must state and prove this. Until then, the state machine
  applies such a copy as a new event.
- **Statements.** `planned_becomes_ready_when_predecessors_done` and
  `unlisted_events_ignored_except_reopen_on_active_states` become final. With them, all ten rules of the operation
  state machine are final.
