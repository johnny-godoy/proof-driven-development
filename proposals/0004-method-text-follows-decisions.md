# Proposal 0004: The method text follows decisions 0002 to 0005

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-18), as orchestrator |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Requires | Decisions 0002, 0003, 0004 and 0005 |
| Touches the trust root | Yes: `docs/method.md`, which only the owner changes, in a commit of its own |

## Abstract

The owner's answers in decisions 0002 to 0005 overrule or sharpen 20 places in `docs/method.md`. Today the method and
the decisions disagree, and a reader must know the precedence rule (a later decision ranks above an earlier one and
above the method) to know what holds. This proposal gives, for each place, the current text, the new text and the
answer that requires it, so the owner can apply them in one commit. It changes no rule: every new text says what a
decision already says.

## Motivation

`CLAUDE.md` says the method is the source of truth, and that a disagreement between the method and other text is a
finding for the owner. Decisions 0002 to 0005 created such disagreements on purpose: decision 0002 says "The method
text should change to match, in a commit by the owner", and the report of unit 1 lists the same need in its "Next"
section. Until the text changes:

- A new extraction of the method would bring back rules that the owner has overruled, for example "If the same
  operation is blocked a second time, the driver asks a human directly".
- Every agent brief must carry the decisions next to the method excerpt, and every agent must apply the precedence
  rule. Round 1 of unit 1 shows the cost: the excerpt and the decisions disagreed, and 19 of 20 red team mutants used
  the gap.

## Specification

Each change below names the section of the method, the line at `7836f0c`, the text to replace, the new text and the
answer that requires it. Answers are named by their question in the decision, so a reader can find them by a text
search in `decisions/`. Apply the changes in one commit that changes only `docs/method.md` and the `pdd-stale` lines
that the gate requires (see "How the change lands").

### A. Text that a decision overrules

These places say the opposite of an answer. Each must change.

**A1. The loop, step 6 (line 108).** Decision 0002, Q10 (a freeze is final at once unless it is marked provisional)
and Q11 (approve or reject per statement).

- Now: "The statement freezes provisionally: a hash locks it, and the implementer cannot change it. When the unit's
  batch of statements is complete, the auditor approves the batch in one sitting, and the freeze becomes final."
- New: "The statement freezes: a hash locks it, and the implementer cannot change it. The freeze is final at once,
  unless the statement is marked provisional. A provisional freeze becomes final when the auditor reviews the unit's
  batch in one sitting and approves that statement; the auditor records approve or reject for each statement."

**A2. Phase 3 of a new project (line 132).** Decision 0002, Q10.

- Now: "Write the statements, check them before the freeze, and freeze each one provisionally, and freeze them finally
  as a batch after the auditor's approval."
- New: "Write the statements, check them before the freeze, and freeze each one: at once if no audit is needed, or
  provisionally until the auditor approves the batch."

**A3. One statement at a time, step 3 (line 145).** Decision 0002, Q10.

- Now: "Freeze it provisionally, then implement only enough code to prove it, with every earlier proof still green."
- New: "Freeze it (provisionally, if it waits for the auditor), then implement only enough code to prove it, with every
  earlier proof still green."

**A4. One statement at a time, the paragraph after the steps (line 147).** Decision 0002, Q2 (Done merges at once),
Q11, Q15 (at most ten statements, a gate) and Q17 (a turn spends its retry budget, then the driver asks for a split).

- Now: "A turn that cannot finish in one sitting means the statement is too big: split it." and, later in the same
  paragraph, "When a unit's statements are complete (about ten, the limit of a loop unit), the reporter sends them as
  one audit, and the approval makes the freeze final." and "A unit merges to the main branch only after its batch is
  approved, so the main branch never carries a claim on a provisional statement."
- New, in the same places: "A turn that spends its retry budget in `pdd.toml` means the statement is too big: the
  driver asks for a split." / "When a unit's statements are complete (at most ten, the limit of a loop unit), the
  reporter sends them as one audit. The auditor approves or rejects each statement, and an approval makes a
  provisional freeze final." / "A unit merges to the main branch as soon as its gates pass. Until its batch is
  approved, its provisional statements stay marked as provisional on the main branch, and every report shows each
  claim that rests on one."

**A5. The state table and its paragraphs (lines 547 to 565).** Decision 0002, Q1 (a second block goes into the next
questionnaire, which the orchestrator sends) and Q17; decision 0003, all answers and its clarifications on row 1, on
Done and on retries after a redo; decision 0004, all answers and its two clarifications; decision 0005, the answers on
routing and on late copies.

- Line 547, now: "Every failure path leads back to Ready through a retry, an answer or a repair; any state can also
  end in Cancelled when a repair removes the node."
- New: "Every failure path leads back to Ready through a retry, an answer or a repair; any state except Cancelled can
  also end in Cancelled when a repair removes the node. Cancelled is final: no event leaves it."
- In the table, change four "Driver action" cells and one "From" cell:

  | Row | Cell now | Cell new |
  | --- | --- | --- |
  | Running, need-info event | "Route the event: to the orchestrator on the first block of this operation, to a human on the second" | "Route the event (see "Where a block goes" below)" |
  | Gating, a gate fails, no retries left | "Route the event: to the orchestrator on the first block of this operation, to a human on the second" | "Route the event as above, and name a split as the first option" |
  | Blocked, answer or repair applied | "Re-solve" | "Set the block count to zero, re-solve" |
  | Done, an upstream statement reopens | "Mark the work for redo" | "Set the block count to zero, mark the work for redo" |
  | A repair removes the node | From: "Any state" | From: "Any state except Cancelled" |

- After the table, add two paragraphs:

  "**Where a block goes.** The driver counts the blocks of each operation since its last repair or redo. The first
  block goes to the orchestrator. A later block goes into the next questionnaire, marked as a second block, and the
  orchestrator sends it, so only the orchestrator talks to humans. A repair or a redo sets the count back to zero, so
  the next block goes to the orchestrator again. Retries are not refilled: a repair that wants more retries must change
  the plan."

  "**Events that no row expects.** The table is closed: every pair of state and event has one outcome.
  - When a predecessor finishes and not every predecessor is Done, the operation stays Planned and the driver does
    nothing. This is the normal case for an operation with several predecessors.
  - A failed guard in any other row is an error: the operation goes to Blocked and the event routes like a need-info
    event.
  - A Planned, Done or Cancelled operation ignores every event that its rows do not list. Ignored means the operation
    stays exactly as it is and the driver does nothing.
  - On Ready, Running, Gating and Blocked, an event is late or repeated, and is ignored, when a row could have applied
    it earlier in the same attempt and the operation could have moved from that state to where it is now. An attempt
    ends at a redo. For example, a second "a gate fails" from the same CI run, after the operation went back to Ready,
    is ignored. A timeout on a Blocked operation is ignored for the same reason.
  - "An upstream statement reopens" on Ready, Running, Gating or Blocked is an error, because no earlier step explains
    it: the operation goes to Blocked, and the event routes like any other block.
  - The machine cannot tell a late copy of an event from a new one where its row applies. So the driver tags each event
    with the session or CI run it comes from, and drops an event from an older session or CI run before it reaches the
    state machine."

- Line 565, "Escalate after a fixed budget", now: "When the budget is spent, the operation goes to Blocked and the
  orchestrator decides: split the unit, change the plan, or ask a human. If the same operation is blocked a second
  time, the driver asks a human directly."
- New: "When the budget is spent, the operation goes to Blocked, and the driver routes the event and names a split as
  the first option; the orchestrator may still change the plan or ask a human. A second block goes to a human through
  the next questionnaire, as "Where a block goes" says."

**A6. Checking the orchestrator (line 522) and the extension files (line 658).** Decision 0002, Q5 (a repair may add
any gate; a gate only makes checks stricter).

- Line 522 stays as it is: "A repair can add nodes, edges and gates by itself." It already agrees.
- Line 658, now: "Every one of these files is on the gate surface: hashed, checked against its schema in CI, and
  changed only through a proposal."
- New: "Every one of these files is on the gate surface: hashed, and checked against its schema in CI. Changing or
  removing a file needs a proposal; a repair may add a new gate file, because a new gate only makes checks stricter."

**A7. Rejected ideas for the package (line 716).** Decision 0002, Q32 (routing or memory that learns from use is
allowed for agents that do not touch the trust root).

- Now, in the column "When it would be right": "Never for the agents that touch the trust root"
- New: "For agents that do not touch the trust root, with each change it learns recorded as an event. Never for the
  agents that touch the trust root"

**A8. Reports, estimates and blockers (line 789).** Decision 0002, Q26.

- Now: "Every report to a human starts with the blockers, then gives the finish dates."
- New: "A report that asks for one decision starts with that decision. A status report starts with the blockers, then
  gives the finish dates."

**A9. Classifying mutants (line 923).** Decision 0002, Q19 (a mutant that does not compile is listed apart).

- Now, the row "Killed by types": "Counts as killed; the type system is the evidence"
- New: "Listed apart as rejected by types, and left out of the kill rate; the type system is the evidence"

**A10. Ablating the method (line 1029).** Decision 0002, Q33 (pdd drops nothing on its own).

- Now: "Drop a part that is no longer load-bearing."
- New: "Propose to drop a part that is no longer load-bearing; the owner decides. Nothing drops a part on its own."

### B. Text that a decision makes exact

These places leave a choice open. The answer fills it, and the text should say so.

| # | Section, line | Now | New | Answer |
| --- | --- | --- | --- | --- |
| B1 | One statement at a time, step 2 (line 143) | "one that kills nothing is redundant or too weak" | "one that kills nothing is redundant or too weak: its freeze is blocked, and the report lists it" | Decision 0002, Q18 |
| B2 | Keep every unit small, row "Loop unit" (line 156) | "About ten statements, read in one sitting" | "At most ten statements, read in one sitting; the value is in `pdd.toml`" | Decision 0002, Q15 |
| B3 | Keep every unit small, row "Commit" (line 159) | "One purpose, about 400 changed lines, passes every gate" | "One purpose, at most 400 changed lines unless a `Large-Commit:` trailer gives the reason, passes every gate" | Decision 0002, Q16 |
| B4 | The org chart, the rules (line 360) | "Only the orchestrator writes the plan and talks to humans." | "Only the orchestrator writes repairs to the plan and talks to humans. The driver, as code, appends events and applies validated repairs." | Decision 0002, Q3 |
| B5 | Repairing the plan, row "A unit is no longer needed" (line 506) | "Cancel its nodes; keep finished work in history" | "Cancel its nodes, removing no gate, statement or holdout; keep finished work in history" | Decision 0002, Q6 |
| B6 | Running it on Claude Code, the brief (line 543) | "(status, outputs, events)" | "(status, outputs, events, notes, concerns, deviations, findings and open questions)" | Decision 0002, Q7 |
| B7 | Hand back in a fixed form (line 515) | "the result, notes, concerns, deviations from the brief, findings, and open questions" | "the status, outputs and events, notes, concerns, deviations from the brief, findings, and open questions: the same schema as the brief's result" | Decision 0002, Q7 |
| B8 | The evidence-only feedback channel, row "Source is ambiguous" (line 822) | "Human auditor decides; the decision is recorded with a citation" | "The product owner decides; the decision is recorded with a citation" | Decision 0002, Q14 |
| B9 | Rejected ideas, row "A human reviews every code change" (line 1145), column "When it would be right" | "Code with no specification and no proofs, such as a quick prototype" | "Code with no specification and no proofs, such as a quick prototype; and every change of a project before its first release, while the hand-written checks of stage 0 are the only gate" | Decision 0002, Q13 |
| B10 | Statuses, roles and records (line 1188) | "Final means frozen." | "Final means frozen, and records that the implementation and its proof exist." | Decision 0002, Q12 |

### C. Answers that need no change in the method text

These answers agree with the method, or choose what pdd v0 builds from options that the method leaves open. pdd's own
records (`spec/coverage.toml`, the decisions and `pdd.toml`) hold them, not the method.

| Answer | Why the text stays |
| --- | --- |
| Decision 0002, Q4 (the orchestrator and the reporter only propose) | The method says the same (line 436) |
| Decision 0002, Q8 (also a model checker on the state machine file) | The method already asks for both (line 521); the TLA+ model is planned work |
| Decision 0002, Q9 (the driver is a loop over `claude -p`) | It picks the second of the method's two options (line 534) |
| Decision 0002, Q20, Q21, Q24, Q27, Q28, Q29, Q30, Q31, Q35, Q36 and Q38 | Each limits pdd v0, not the method: no set cover for mutants, two attacker positions, no scheduler costs, no time-of-day sending, no template, an optional proof sketch, open research questions, CP-SAT after v0 |
| Decision 0002, Q22 and Q23 (an exhaustive Rust test; the states and values that need a reachability check) | They say how pdd meets the method's checks before the freeze (lines 208 and 209) |
| Decision 0002, Q25 (seeded review stays off) | The method already says seeded review is impossible when one person is owner and auditor (line 362) |
| Decision 0002, Q34 (one source, which may be a written source hierarchy) | It reads "one authority per unit" (line 103); the method's section "When no single source exists" allows a requirement record |
| Decision 0002, Q37 (split the method into three HTML documents) | A separate change, which needs a stage 0 proposal first (see Open Issues) |
| Decision 0002, Q39 to Q41 | They approve dispositions in the coverage matrix |
| Decision 0004, "The count of stops ends at 255" | A limit of pdd's code, not of the method |

## How the change lands

1. The owner applies sections A and B to `docs/method.md` and commits only that file and the `pdd-stale` lines below.
   The stage 0 method-commit gate requires that every file under `statements/` and `extractions/` says
   `pdd-stale: true` once `docs/method.md` differs from the commit it names. `pdd-stale` is a field that may change
   on a frozen statement, so the frozen gate accepts it. A commit with the method alone fails the gate, so the stale
   lines belong in the same commit; `CLAUDE.md` asks for the method "in a commit of its own", and this keeps the
   commit to the method and what the gate requires of it. A one-line command sets them:

   ```bash
   sed -i 's/^\(\/\/\|#\) pdd-stale: false$/\1 pdd-stale: true/' statements/machine/*.rs extractions/*
   ```

2. Then every statement of unit 1 and both extractions are stale. Their content is still right, because they already
   follow the decisions that this change writes into the method. A stale statement stays frozen. To make it current,
   the auditor reopens it, an agent moves its `pdd-method-commit` and its source citations to the new commit, and it
   freezes again with a new hash. The `pdd-method-commit` line is part of the hash, so this is the only way.
3. I propose to leave the ten statements and the two extractions stale until the next change to unit 1 or to the
   coverage matrix needs them current. The report of unit 1 lists them as stale with this reason.

A rehearsal in a scratch worktree on 2026-12-18 applied one change of section B with the command above: the frozen
and method-commit gates of stage 0, the stage 0 self-test, `scripts/test_checks.py`, `scripts/test_loop.py` and
`scripts/check_extraction.py` all pass. Without the command, the method-commit gate fails on all four extraction
files and all ten statements. The extraction check reads `docs/method.md` at the commit each extraction names, so the
quotes of the old text still check.

## Rationale

- The owner's answers are already the source for their rows, as decision 0002 says. Writing them into the method
  makes the method the single source again, which is what `CLAUDE.md` asks of it.
- One commit for all changes keeps one method version per set of decisions, so each later extraction and statement
  names a version in which the decisions and the text agree.
- Section B is optional for correctness, but cheap: each change replaces a few words, and each removes a question that
  the next project would ask again.

## Security Implications

`docs/method.md` is in the trust root: an agent that changed it could change the rules it is checked against. This
proposal only drafts text; the owner reviews each change and makes the commit. Nothing in this proposal weakens a gate.
Two changes widen what an agent may do, both decided by the owner: a repair may add a gate file (A6), and agents that
do not touch the trust root may learn from use (A7).

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| The agent applies the changes to `docs/method.md` | Only the owner changes the method (`CLAUDE.md`, trust boundaries) |
| Wait for the split of the method into three documents (decision 0002, Q37) | The split needs a stage 0 proposal first. Until then, every new brief would still carry overruled text |
| Add the findings of the report of unit 1 (F12 to F27) | They are proposals for new method rules, not answers that the owner already gave. One key proposal each (method, PEP section); they get a proposal of their own |
| Mark the statements current by editing their `pdd-method-commit` | It is part of the hash, so the frozen gate rejects it, as it should |

## Open Issues

1. Whether to keep the statements and extractions stale (How the change lands, step 3) or to reopen and re-freeze them
   now.
2. When to write the stage 0 proposal for the split of the method (decision 0002, Q37). Every extraction and statement
   then names a document, not only a commit.
3. A proposal for the findings F12 to F27 of the report of unit 1, after this one.

## Change History

- 2026-12-18: Draft.
- 2026-12-19: Accepted by the owner (merge of the pull request that added it, and the instruction in chat that the
  agent makes every commit). Applied to `docs/method.md` by the agent, with the statements and extractions marked stale.
