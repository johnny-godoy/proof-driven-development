# Decision 0002: Answers to questionnaire 0002

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-16 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Questionnaire | `questionnaires/0002-ambiguous-rules.toml` |
| Applied by | `decisions/0002-second-questionnaire.toml` with `scripts/apply_decision.py` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Result

The owner kept the default on 34 questions and changed 7: Q2, Q5, Q8, Q10, Q32, Q37 and Q38. All 40 Ambiguous rows of
`spec/coverage.toml` are resolved, each with `answer` and `decision = "0002 Qn"`. R-0502 moved from Excluded to
Formalized (Q39). Every Excluded row now names the decision that approved it: decision 0001 for `v0-scope`, decision
0002 for the rest (Q39 to Q41).

| Disposition | Before | After |
| --- | --- | --- |
| Formalized | 493 | 525 |
| External validator | 252 | 255 |
| Excluded | 130 | 135 |
| Ambiguous | 40 | 0 |

The mapping of each answer to a disposition is the orchestrator's, in the `.toml` file. The owner can reject any row of
it in the audit.

## Answers that differ from the method

`CLAUDE.md` says the method wins when the two disagree. The owner owns the method, so these answers are the source for
their rows now, as a requirement record that the method's section "When no single source exists" allows. The method
text should change to match, in a commit by the owner.

| Q | Answer | Method text it changes | Other rows it touches |
| --- | --- | --- | --- |
| Q2 | Done merges to `main` at once; batch approval only makes the freeze final | "A unit merges to the main branch only after its batch is approved" (R-0123) | With Q10, `main` carries a claim on a provisional statement only when that statement is marked provisional. Reports must show such claims |
| Q5 | A repair may add any gate | Gate files change only through a proposal | R-0486 now covers only changing or removing an existing extension file |
| Q10 | A freeze is final at once unless marked provisional | "The statement freezes provisionally" (R-0091) | R-0107, R-0117 and R-0342 apply to statements marked provisional |
| Q32 | Routing or memory that learns from use is allowed for agents that do not touch the trust root | The rejected idea "Routing and memory that learn from use" (R-0507) | R-0335 still holds: agent files change only through a proposal |

## Answers with work to plan

| Q | Answer | Consequence |
| --- | --- | --- |
| Q8 | Also run a model checker, for example TLA+, on the state machine file | The state machine unit needs a TLA+ model and TLC (a Java tool) in CI. Adding it to CI changes `.github/workflows/`, so it needs a proposal. TLC joins the trusted base |
| Q37 | Split the method into three documents, as HTML with visualizations | The owner splits `docs/method.md`. Stage 0's method-commit gate and the quote check read `docs/method.md` by path, so the split needs a stage 0 proposal first, and every extraction and statement then names its document |
| Q38 | CP-SAT scheduling after v0: yes | No v0 change. Work order item 4 |

## The owner's pasted answer

```text
Answers to Questionnaire 0002: The Ambiguous rows of the source-coverage matrix (docs/method.md at 7836f0c)
Changed from default: Q2, Q5, Q8, Q10, Q32, Q37, Q38

Q1 (default): The driver adds the question to the next questionnaire, marked as a second block. The orchestrator sends it, so only the orchestrator talks to humans.
Q2 (alternative): Done merges to main at once; batch approval only makes the freeze final.
Q3 (default): No. The orchestrator is the only agent that writes repairs to plan/dag.json. The driver, as code, appends events and applies repairs.
Q4 (default): Yes.
Q5 (alternative): A repair may add any gate; a gate only makes checks stricter.
Q6 (default): Yes, if it removes no gate, statement or holdout. Cancelled work stays in history.
Q7 (default): One schema with both lists: status, outputs, events, notes, concerns, deviations, findings, open questions.
Q8 (alternative): No. Also run a model checker (for example TLA+) on the state machine file.
Q9 (default): Yes. It is the method's second option.
Q10 (alternative): No. A freeze is final at once unless it is marked provisional.
Q11 (default): The owner reviews one batch per unit in one sitting and records approve or reject per statement. A rejection reopens only that statement and the work built on it.
Q12 (default): Yes. Final records that the implementation and its proof exist.
Q13 (default): Yes until the first release, while stage 0 is the gate. After it, the owner reviews only what no gate covers.
Q14 (default): The owner. Here one person holds both roles; the driver records the decision with its citation.
Q15 (default): The gate fails above 10; the value is in pdd.toml.
Q16 (default): The gate fails above 400 unless the commit has a Large-Commit trailer with a reason, as CLAUDE.md says.
Q17 (default): The turn spends its retry budget in pdd.toml; the driver then asks for a split.
Q18 (default): Its freeze is blocked, it is marked redundant or too weak, and the report lists it.
Q19 (default): No. It is listed apart as rejected by types. This matches the stage 0 mutant gate, which the owner accepted.
Q20 (default): Not in v0: it is a solver model, like the scheduler. v0 runs every operator that reaches a statement.
Q21 (default): No. The v0 attackers are the mutant writer and the reviewer.
Q22 (default): An exhaustive Rust test over every state of the state machine up to a size in pdd.toml, at level BOUNDED ON CODE.
Q23 (default): Every state of the state machine and every verdict and disposition value in pdd's data files.
Q24 (default): Not in v0. Only "the tool cannot express it" and "the retry budget is spent" apply.
Q25 (default): No. Every report says so. pdd.toml keeps the attention budget per gate.
Q26 (default): A report that asks for one decision starts with it; a status report starts with the blockers.
Q27 (default): No, that waits for the scheduler. pdd.toml records the owner's hours.
Q28 (default): Yes.
Q29 (default): It writes and checks pdd.toml and sets up the driver. Installing the plugin and a Verus skills pack is a documented manual step. No template.
Q30 (default): The table.
Q31 (default): Optional.
Q32 (alternative): Yes, for agents that do not touch the trust root.
Q33 (default): pdd drops nothing on its own. An ablation result goes to the owner as a proposal.
Q34 (default): One source, which may be the written source hierarchy of the area.
Q35 (default): Open. pdd v0 implements one tier: the single-unit loop.
Q36 (default): Open. v0 drops a unit only by the owner's decision, recorded as a cancelling repair (Q6).
Q37 (own answer): Yes. They can be HTML with nice visualizations.
Q38 (own answer): Yes
Q39 (default): Yes, except R-0502 (replay each counterexample of a model on the real code), which is not Lean-specific: move it to Formalized, unit levels.
Q40 (default): Yes.
Q41 (default): Yes.
```
