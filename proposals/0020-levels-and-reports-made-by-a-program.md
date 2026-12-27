# Proposal 0020: A program works out the guarantee levels and writes the reports

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-27), as orchestrator |
| Method | `docs/method.md` at `3b2667cac305cf2dc1ac3c3b2d0af5a861fcb7f9`, sections "Guarantee levels and traceability" and "Reports for the auditor" |
| Requires | Proposals 0012 and 0014 (accepted) |
| Touches the trust root | Yes: one new schema in `.pdd/schemas/`, one new gate in `.pdd/gates/`, and its negative controls |

## Abstract

Today an agent writes each report and each guarantee level by hand. The method forbids both: a level must come from evidence, and a
report must never rest on an agent's account of its own work. This proposal lets pdd work out the level of each claim from the
proofs, tests and records that exist, and make the report that you read before you approve. You get one card for each statement,
with a wrong version that it rejects.

## What this closes

`scripts/count_checked_rules.py` counts 47 rules about guarantee levels, and 46 have no check. Of 59 rules about reports, 51 have
none. This proposal aims at about 45 of these 97. The rest need the scheduler, the reporter agent or runtime monitors. The count
after each pull request shows the true number.

## What you will see

When a unit waits for your approval, `pdd questions` already asks you. The page then also shows the report, in this order:

1. **What you decide**, and what waits for it.
2. **How strong each claim is**, before the claim itself.
3. **One card for each statement**: its conditions, the claim in at most three lines, its source, one example, and one wrong version
   that it rejects.
4. **What is not covered**: each claim with no evidence, and each place where two parts meet without a proof.
5. **What changed in the trusted base** since your last approval.
6. **The answers**: approve, reject with a reason, or ask a question.

Example, from a statement that you approved on 25 December:

| Part of the card | Text | Where pdd takes it from |
| --- | --- | --- |
| Level | PROVEN ON CODE, with no conditions | The frozen statement, the contract of the code and the verifier |
| Claim | Your approval counts only for the text that you read | The header of the statement |
| Rejected wrong version | You approve text 7. The unit already works on text 8. The wrong version counts your approval | The mutant and its input |

**The plain words come from an agent, and the page says so.** The claim is in the header of the statement, and the idea of the wrong
version is in the header of the mutant. pdd copies them and rewrites nothing. The input, the two results and the level come from the
verifier and the records. When the words and the results disagree, you can see it, because they are next to each other.

## How pdd finds the level

A level has two parts: how completely something was checked, and on what. pdd reads both from the kind of evidence:

| Evidence | Level |
| --- | --- |
| A frozen statement that the code promises, and the verifier passes | PROVEN ON CODE |
| A lemma about the spec only | PROVEN ON MODEL, shown as a gap |
| A test, with planted faults that it finds | SAMPLED ON CODE |
| A test with no planted fault | MISSING, with the reason "nothing shows that this test can fail" |
| Nothing | MISSING, with a reason that somebody must write |

- **A claim with several parts gets the weakest value on each side.** Proved for the core and tested for the driver gives SAMPLED ON
  CODE.
- **Conditions stay visible.** Each one says whether the code checks it, a monitor watches it, or it is only assumed.
- **Old evidence does not count.** Each row holds the hash of the code that its evidence covers. When the code changes, the claim is
  MISSING until the checks ran again.
- **A person can lower a level and never raise it.**

**The rule that combines the levels is a unit of the proved core.** An error there would show a tested claim as proved, and you could
not see it. pdd can build this unit by itself, as its second one.

## Where the claims come from

- **The claims of a unit** need no new file. Each statement has its claim and its source in its header.
- **Claims about the whole program**, such as "two tasks never change the same file at the same time", go into `claims/<name>.toml`.
  Each names its parts, its conditions and the evidence where one part hands over to the next. Without that evidence the report shows
  a gap, and the claim gets no level.

`pdd claims` prints the table: requirement, spec, proof, code, tests, conditions and level, one row for each claim. The new gate
`claims` runs it in CI, and fails when a row names something that is not there.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| A combined claim is never stronger than its weakest part on either side, and no condition gets lost | PROVEN ON CODE, given the list of its parts | A new unit |
| A tested result is never shown as proved | SAMPLED ON CODE | The level comes from the unit. Tests of the page, with a planted fault for each kind of evidence |
| The table names only things that exist, and old evidence does not count | SAMPLED ON CODE | The gate and its negative controls |
| The claim in the header says what the statement says | MISSING | No program can tell. Reading it is your task, and the card puts both next to each other |

## Changes to the trusted base

1. `.pdd/schemas/claims.schema.json`: the format of `claims/<name>.toml`.
2. `.pdd/gates/claims.toml` and `.pdd/controls/claims/`: the gate, and at least one control for each way in which it must fail: a missing
   test, a level raised by hand, a combined claim with no evidence between its parts, and old evidence.

The statements of the new unit come to you for approval before they freeze.

## Order of the pull requests

1. The unit that combines levels, through the interview and `pdd run`. It waits for the first unit, because it needs the same real
   sessions.
2. `pdd claims` with the evidence of units, the schema and the gate.
3. The report on the page of `pdd questions`, with a recording.
4. The claims about the whole program, for the claims that the reports of the first seven units make by hand.

Parts 2 and 3 can start before part 1 is finished. Until then they show each piece of evidence with its own level, and combine none.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Let an agent write the level, and a second agent check it | Two opinions are no evidence. The kind of evidence already decides the level |
| One number for the whole project | The method forbids it: one number hides which claim is weak |
| Show the Verus text of each statement first | You asked for reports that read fast. The text is one click away on the card |
| Count a test with no planted fault as SAMPLED, with a warning | Nobody reads the tenth warning. MISSING shows what to do |
| Measure how well you review, with changes that have a planted fault | You are the owner and the auditor, so you would know about them. The method calls this impossible for one person |

## Open Issues

1. The headers do not name the conditions of a statement. The first seven units have none. When a statement gets one, the header
   needs a new line, and that is a change of the format.
2. Judging which wrong version to show takes the verifier a few seconds for each. The kill step already does it, so its record can
   keep the result.
3. The headers that we have are longer than three lines and hard to read. New units need shorter ones, so the instructions of the
   statement writer and of the red team change with part 3.

## Change History

- 2026-12-27: Draft.
- 2026-12-27: Accepted. The owner merged this text, after the question whether they accept it.
