# Questionnaire 0002: the Ambiguous rows of the source-coverage matrix

| Header | Value |
| --- | --- |
| For | The owner (also the auditor: this review is not independent) |
| From | Proposal 0001, `spec/coverage.toml` |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |

**How to answer.** Each question has a default. Reply "defaults, except Q…" and give only the answers you change. A
question you do not answer takes its default. Each answer becomes a decision record and resolves its rows.

## Blockers: these shape the operation state machine (next unit)

| # | Rows | Question | Default |
| --- | --- | --- | --- |
| Q1 | R-0259, R-0427, R-0431, R-0438 | When an operation is blocked a second time, does the driver contact you directly, or does the orchestrator do it? The method says both. | The driver adds the question to the next questionnaire, marked as a second block. The orchestrator sends it, so only the orchestrator talks to humans. |
| Q2 | R-0123, R-0429 | When an operation passes all its gates, does it merge to `main` at once, or only after you approve its unit's batch? The method says both. | Done merges into the unit's branch. The unit merges to `main` only after you approve its batch. |
| Q3 | R-0258 | "Only the orchestrator writes the plan." Does that cover `plan/events.jsonl` and `plan/schedule.json`, which the driver writes? | No. The orchestrator is the only agent that writes repairs to `plan/dag.json`. The driver, as code, appends events and applies repairs. |
| Q4 | R-0325 | Does "the orchestrator only proposes" mean a repair takes effect only after the driver validates and applies it? | Yes. |
| Q5 | R-0398 | May a plan repair add a gate without a proposal, although gate files change only through a proposal? | It may attach an existing gate to an operation. A new gate file needs a proposal. |
| Q6 | R-0385 | May a repair cancel the nodes of a unit that is no longer needed without you, although removals need your signed approval? | Yes, if it removes no gate, statement or holdout. Cancelled work stays in history. |
| Q7 | R-0390 | Which fields does a worker's result file hold? The method gives two different lists. | One schema with both lists: status, outputs, events, notes, concerns, deviations, findings, open questions. |
| Q8 | R-0394 | The method wants the state machine model-checked and its transition function in the verified core. Is a Verus proof over the transition function enough? | Yes. In v0 the Verus proof is the model check. No separate model checker. |
| Q9 | R-0407 | The method names a Python driver on the Agent SDK, or a loop over `claude -p --output-format json`. You chose Rust. Is a Rust loop over `claude -p` acceptable? | Yes. It is the method's second option. |

## Freeze, audit and merge

| # | Rows | Question | Default |
| --- | --- | --- | --- |
| Q10 | R-0091 | Is every freeze provisional until you approve the unit's batch? (One of your open questions.) | Yes. A hash locks the statement at once; your batch approval makes the freeze final. |
| Q11 | R-0092, R-0245 | Do you approve a whole batch, or each statement? The method says both. | You review one batch per unit in one sitting and record approve or reject per statement. A rejection reopens only that statement and the work built on it. |
| Q12 | R-0850 | A proposal is Final only once its implementation exists, but statements freeze before that. Is a statement frozen when its proposal is Accepted? | Yes. Final records that the implementation and its proof exist. |
| Q13 | R-0821 | The method rejects human review of every code change. You review and merge each pull request today. Keep that? | Yes until the first release, while stage 0 is the gate. After it, you review only what no gate covers. |
| Q14 | R-0570 | When an agent reports an ambiguous source, who decides: the auditor (one rule) or the owner (other rules)? | The owner. Here you hold both roles; the driver records the decision with its citation. |

## Limits as gates

| # | Rows | Question | Default |
| --- | --- | --- | --- |
| Q15 | R-0120 | "About ten statements" per loop unit: what exact limit should the gate use? | Fails above 10; the value is in `pdd.toml`. |
| Q16 | R-0128 | "About 400 changed lines" per commit: what exact limit? | Fails above 400 unless the commit has a `Large-Commit:` trailer with a reason (as `CLAUDE.md` says). |
| Q17 | R-0121 | What tells pdd that a turn "cannot finish in one sitting", so the statement must be split? | The turn spends its retry budget in `pdd.toml`; the driver then asks for a split. |
| Q18 | R-0116 | A new statement kills no mutant that the others let through. What happens? | Its freeze is blocked, it is marked redundant or too weak, and the report lists it. |

## Mutants and checks before the freeze

| # | Rows | Question | Default |
| --- | --- | --- | --- |
| Q19 | R-0664 | Does a mutant that does not compile count as killed? The method says "killed by types" in one place and "only a refutation kills" in another. | No. It is listed apart as rejected by types. This matches the stage 0 mutant gate that you accepted. |
| Q20 | R-0351 | Is the set cover of mutation operators (each statement faces at least k operators) in v0, and what is k? | Not in v0: it is a solver model, like the scheduler. v0 runs every operator that reaches a statement. |
| Q21 | R-0239 | The method names an "explorer" attacker position but never defines it. Is it in v0? | No. v0 attackers: the mutant writer and the reviewer. |
| Q22 | R-0158 | With Verus only, which tool runs the small-model check before proofs are written? | An exhaustive Rust test over every state of the state machine up to a size in `pdd.toml`, at level BOUNDED ON CODE. |
| Q23 | R-0159 | Which outputs and states are "important" for the reachability check? | Every state of the state machine and every verdict and disposition value in pdd's data files. |
| Q24 | R-0067 | v0 has no scheduler. May a claim step down because its cost exceeds a budget you set? | Not in v0. Only "the tool cannot express it" and "the retry budget is spent" apply. |

## Humans, reports and setup

| # | Rows | Question | Default |
| --- | --- | --- | --- |
| Q25 | R-0528, R-0899 | Seeded review is impossible while you are owner and auditor. Should v0 build the seeded-review channel? | No. Every report says so. `pdd.toml` keeps the attention budget per gate. |
| Q26 | R-0550 | Does a report start with the decision to make, or with the blockers? The method says both. | A report that asks for one decision starts with it; a status report starts with the blockers. |
| Q27 | R-0369 | Must v0 send each questionnaire before the end of your working day? | No, that waits for the scheduler. `pdd.toml` records your hours. |
| Q28 | R-0889 | Should `pdd.toml` in v0 record your hours and time zone, with nothing scheduling by them? | Yes. |
| Q29 | R-0907 | Which setup steps does v0 do itself? | It writes and checks `pdd.toml` and sets up the driver. Installing the plugin and a Verus skills pack is a documented manual step. No template. |
| Q30 | R-0875 | "CI runs every gate on every change" or the table "When each check runs"? | The table. |
| Q31 | R-0809 | Should you write a proof sketch for each statement? | Optional. |
| Q32 | R-0507 | May agents that do not touch the trust root use routing or memory that learns from use? | No, in v0 no agent does. |
| Q33 | R-0749 | What evidence lets pdd drop a part of the method after a pilot with a new model? | pdd drops nothing on its own. An ablation result goes to you as a proposal. |
| Q34 | R-0074 | Must each unit name exactly one source, or several sources in a ranked hierarchy? | One source, which may be the written source hierarchy of the area. |

## Your open questions that the method does not state as rules

These have no row, because no sentence of the method states them. They stay open unless you answer.

| # | Question | Default |
| --- | --- | --- |
| Q35 | Tiers of the method, or a minimal version? | Open. pdd v0 implements one tier: the single-unit loop. |
| Q36 | Criteria to drop a unit? | Open. v0 drops a unit only by your decision, recorded as a cancelling repair (Q6). |
| Q37 | Split the method into three documents? | Open. No effect on v0. |
| Q38 | CP-SAT scheduling after v0? | Open. v0 has none (decision 0001). |

## Exclusions to approve

The matrix excludes 130 rows. The 58 `v0-scope` rows follow decision 0001. The other 72 need your approval. An excluded
rule is not checked by pdd v0. It can still guide how pdd itself is written.

| # | Reason | Rows | Question | Default |
| --- | --- | --- | --- | --- |
| Q39 | `verifier-scope` | 12, for example R-0600 (`lake build`), R-0601 (`#print axioms`), R-0610 (Comparator) | Exclude the Lean, Dafny and Comparator rules from v0? | Yes, except R-0502 (replay each counterexample of a model on the real code), which is not Lean-specific. Move it to Formalized, unit `levels`. |
| Q40 | `project-guidance` | 31, for example R-0776 (integers in the smallest unit), R-0060 (a pure core) | Exclude advice that pdd cannot check? | Yes. |
| Q41 | `restatement` | 29, for example R-0870 (pilot one slice first), each naming the row it repeats | Exclude rows that repeat another row? | Yes. |
