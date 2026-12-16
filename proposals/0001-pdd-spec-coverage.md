# Proposal 0001: pdd itself, the source-coverage matrix of the method

| Header | Value |
| --- | --- |
| Status | Draft |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-16), as orchestrator |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Requires | Proposal 0000 (stage 0), decision 0001 |
| Touches the trust root | No. It adds the spec inputs of pdd, which later statements will cite |

## Abstract

The method is the source of truth for pdd. This proposal lists its rules and gives each one a disposition. Two agents
extracted the rules separately: A, the researcher, found 1023 entries, and B, the spec writer, found 1087. A program
grouped the entries whose quotes overlap. Three merger agents then built the matrix `spec/coverage.toml`: 915 rows, one
per rule, each Formalized, External validator, Excluded or Ambiguous. The 40 Ambiguous rows and 3 kinds of exclusion
become questionnaire 0002 for the owner. The owner is also the auditor, so this review is not independent.

## Motivation

`CLAUDE.md`, work order 2, and the method's section "Source coverage": every normative statement gets an identifier and
one disposition, and two isolated agents extract the list.

## Specification

| File | Holds |
| --- | --- |
| `extractions/a.toml`, `extractions/b.toml` | The two extractions, with their self-reported context manifests |
| `spec/coverage.toml` | The matrix: `[[row]]` with `id`, `rule`, `sources`, `disposition` and the field it needs; `[[rejected]]` entries with a reason |
| `questionnaires/0002-ambiguous-rules.toml`, `.html` | The questions for the owner, each with a default: the TOML file is the source, and `scripts/render_questionnaire.py` renders the interactive page that builds the answer to paste |
| `prompts/extract-rules.md`, `prompts/merge-coverage.md` | The briefs, including the disposition policy and the closed lists of units, validators and reasons |
| `scripts/` | `check_extraction.py` (quote check), `match_extractions.py` (grouping), `join_chunks.py`, `check_coverage.py` (the coverage check), and `test_checks.py` (controls for the two checks) |

### Results

| Measure | Value |
| --- | --- |
| Entries | A: 1023, B: 1087. Every quote is a piece of the method at `7836f0c` (`check_extraction.py`) |
| Rows | 915. After decision 0002: Formalized 525, External validator 255, Excluded 135 (each approved by decision 0001 or 0002), Ambiguous 0. Before it: 493, 252, 130 and 40 |
| Rejected entries | 4 (motivation, or the method's own status) |
| Rows found by both extractions | 875 of 915. The 40 one-sided rows each carry a resolution: missed by A, missed by B, or split differently |
| Formalized rows by unit, after decision 0002 | gates 106, machine 93, config 73, statements 62, reports 59, levels 47, proposals 27, plan 26, receipts 19, coverage 13 |
| Excluded rows by reason, after decision 0002 | v0-scope 63, project-guidance 32, restatement 29, verifier-scope 11 |

**Agreement is not completeness.** That both extractions found 875 rows shows they found the same rules, not that they
found every rule. A rule that both missed is in no row, and nothing here can show it. The omission search and the
omission mutants of the method are the later checks for that.

### Guarantee levels

| Claim | Level |
| --- | --- |
| Every quote in both extractions is a piece of the method at `7836f0c` | SAMPLED ON CODE: a program checks each quote; its controls are in `scripts/test_checks.py` |
| Every entry of both extractions is in exactly one row or one rejection, every row has the field its disposition needs, and every one-sided row has a resolution | SAMPLED ON CODE: `check_coverage.py`, with controls |
| The two extractions are independent | MISSING: isolation rests on the briefs. Each agent had only a copy of the method in a folder of its own, but the manifests are self-reported and nothing blocked other reads |
| Each row's `rule` says what its quotes say | MISSING: agent judgment, not checked. The auditor checks it |
| Each disposition is right | MISSING: agent judgment. In a random sample of 24 rows, the orchestrator disagreed with 3 (about 12%). It corrected one (R-0481, now Formalized in `plan`) and left two marked for the audit (R-0233, R-0729) |
| The matrix holds every rule of the method | MISSING: see "Agreement is not completeness" |

## Rationale

- **Quotes, not paraphrases.** Each entry carries an exact quote, so a program can check that it comes from the method.
  The check does not show that the quote supports the rule; the auditor checks that.
- **Group by quote overlap first.** It is mechanical and decides 981 of 1075 groups without judgment. The mergers
  then split and joined groups by judgment.
- **Three mergers, by section.** One context cannot hold 2110 entries. Each merger got one third of the method, split at
  top-level sections. The cost is that a Summary row and the body row it repeats sit in different chunks, so some
  restatements stay as separate rows.
- **Closed lists for units, validators and reasons.** They keep the dispositions comparable across the three mergers, and
  a program can check them.
- **Orchestrator corrections are marked.** Every row that the orchestrator changed after the merge has a `note` that
  starts with "Orchestrator review".

## Backwards Compatibility

Nothing exists yet that cites a rule.

## Security Implications

None for the trust root. The extractions and the matrix are untrusted agent output until the owner audits them.

## How to Teach This

Questionnaire 0002, then a sample of rows per unit for the auditor.

## Reference Implementation

This branch.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| One agent extracts and the orchestrator reviews | The method requires two isolated extractions |
| The orchestrator merges all 2110 entries in its own context | It does not fit in one context, and the merge is judgment that a fresh context can do |
| A "Planned" disposition for Formalized rows that have no statement yet | The method has four dispositions. Finding F8 asks the owner instead |

## Open Issues

1. Questionnaire 0002 is answered (decision 0002). Four answers differ from the method text (Q2, Q5, Q10, Q32); the
   owner changes the method to match.
2. Q37: the owner will split the method into three HTML documents. Stage 0 reads `docs/method.md` by path, so the
   split needs a stage 0 proposal first.
3. Findings F8 to F11 below.
4. Two dispositions that the orchestrator doubts: R-0233 and R-0729.

## Findings against `docs/method.md`

These continue the numbering of the stage 0 report (F1 to F7).

| # | Section | Finding |
| --- | --- | --- |
| F8 | "Source coverage" | Formalized means "a spec definition and at least one statement cover it, with a golden case". At extraction time no statement exists, so a row that is planned for formalization has no correct disposition. This matrix uses Formalized with a `unit` and no statement yet. The gate as written would fail on all 493 such rows |
| F9 | Several | The method contradicts itself in at least 9 places, which both extractions or the mergers found: who talks to humans (Q1), when a unit merges (Q2), who writes the plan (Q3), whether a repair may add a gate (Q5), batch or per-statement approval (Q11), Final against frozen (Q12), who decides an ambiguity (Q14), what counts as a kill (Q19), and seeded review with one person (Q25) |
| F10 | "Summary", "Lessons from teams that ship with agents", "Starting a new project" | These sections restate rules of the body in other words. Each extraction counted them as separate rules, which inflates the counts and makes some restatements disagree slightly with the body. A method that states each rule once is cheaper to extract and to keep consistent |
| F11 | "The loop", "Keep every unit small" | Several limits have no number: "about ten statements", "about 400 changed lines", the k of the operator set cover. A limit that is a gate needs a number (Q15, Q16, Q20) |

## Change History

- 2026-12-16: Decision 0002 applied: the 40 Ambiguous rows resolved, every exclusion approved, R-0502 moved to Formalized.
- 2026-12-16: Draft.
