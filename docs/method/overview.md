# Proof-Driven Development with Adversarial Mutants

## Summary

Agents write the code; programs check it; humans approve only what no program can check. Every correctness claim has a cited source, a machine-checked obligation, an adversarial attempt to falsify it, and a chain of evidence that a person can review. AI makes implementations cheap to produce, proofs make them strong to check, and adversarial checks make the specs that they are checked against worth trusting.

- **Two principles.** Agents are untrusted producers and small programs are the trusted checkers. A claim counts only after someone has searched for the ways it could be false, and the report states how strong that search was.
- **The spec comes first and is attacked before it freezes.** A researcher cites the source; a spec writer formalizes it; eight checks, a source-coverage gate and omission mutants test the spec itself, not only the code.
- **A small loop inside a longer life cycle.** One statement at a time: red, mutants, kill, freeze, green. Around it, a life cycle runs from provenance of the source to evidence for the shipped artifact.
- **The strongest guarantee first.** Aim each claim at PROVEN ON CODE, and step down the guarantee levels only when a level is not feasible, with the reason on record. Among the tools that reach a level, use the cheapest: types, then SMT contracts (Verus, Dafny), then model checking, then an interactive prover (Lean) for unbounded mathematics.
- **Honest strength.** Each claim has a guarantee level on two axes, what was checked (the shipped code, a linked model or a bare model) and how completely (proved, bounded, sampled or monitored), plus the hypotheses that it rests on. A proof on a model without a link to the code is shown as a gap.
- **Mutants measure the checks.** Mechanical, AI, omission and higher-order mutants attack the statements; archived kills are replayed on every change, and a regression revokes the claim.
- **Positions, not personas.** Each agent holds one job, with fixed read and write paths and its own metric. Its prompt sets that role in one sentence and follows Anthropic's prompting guide. An orchestrator, itself checked, routes typed evidence between them.
- **Work as an optimization problem.** The work is a DAG, scheduled as a job shop around the humans' hours, with risky work first and nightly work picked as a knapsack.
- **Humans see results, not code.** The auditor gets a video, a short report or a precise statement; the owner gets short questionnaires with defaults; the review itself is measured.
- **Every trust-root change is a proposal.** Proposals follow the shape of Python's PEPs, record their rejected ideas, and are superseded, never edited.

The method does not prove that no wrong implementation exists, and it cannot check the meaning of a source that the owner misreads. The section "What this does not guarantee" lists the limits.

**Status.** This is a draft. The method has not yet run end to end on a pilot, so it has no counts of escaped defects and no ablation baseline, and the lessons it cites are other teams' own reports. By its own second principle, it counts as a standard only after one slice has run. This version also assumes Claude Code as the only agent host; support for other hosts is a known gap.

## Assurance map

The method checks twelve separate questions. A gap in any one of them is not closed by strength in the others.

| # | Question | Covered by |
| --- | --- | --- |
| 1 | Source integrity: is this the right, authoritative source? | Provenance phase; the researcher's quote check and two-source rule |
| 2 | Interpretation: did we read the source correctly? | Echo back; known-good and known-bad examples; ambiguous dispositions; owner questionnaires |
| 3 | Completeness: did we capture every rule? | Source-coverage gate with two extractions; omission mutants; the omission search |
| 4 | Consistency: can all requirements hold at once? | Satisfiable hypotheses; small-model check; the consistency gate |
| 5 | Discrimination: do the statements tell right from wrong? | Mutants and kill statements; reachability, boundary and sensitivity checks; higher-order mutants; theorem ablation; property falsification |
| 6 | Implementation: does the code meet the statements? | The loop; the ladder of evidence; guarantee levels; the link from each model to the code |
| 7 | Proof integrity: do the proofs check what we think? | Mechanical gates: axiom audit, banned constructs, statement comparison, separate red and green builds, the trusted-base budget, negative controls for the gates |
| 8 | Execution: does the shipped artifact keep the verified behavior? | Checks at every boundary; the release manifest; artifact hash; independent rebuild |
| 9 | Operation: does it stay correct under real inputs? | A home for every hypothesis; runtime monitors built from the spec |
| 10 | Change: do later changes keep earlier guarantees? | Archived mutants replayed and revoked on regression; frozen hashes; proposals that supersede; self-healing guards |
| 11 | Process: can the process be cheated? | Isolation with holdouts and context manifests; separate attacker contexts; checks on the orchestrator; hash-chained receipts; measured human review |
| 12 | Interaction: do parts that are each correct give the intended system behavior together? | Evidence on each composition edge; interaction properties cited from the source; interaction mutants |

## Why this method

A program is well proved when four separate things hold: the code satisfies its theorems, the theorems pin down the behavior, the theorems match reality, and nobody gamed any of the checks. Ordinary TDD covers only a weak version of the first. This method gives each one its own mechanism.

| Gap | How it fails | What closes it |
| --- | --- | --- |
| Code vs. theorems | Implementation is wrong but tests pass | Machine-checked proofs |
| Theorems vs. behavior | Theorems are true of many wrong programs | Adversarial mutants that must be refuted |
| Theorems vs. reality | The statement formalizes a misreading of the source | External oracles and human audit of statements |
| Honesty of the process | An agent weakens a statement, adds an axiom, or fakes a proof | Role isolation and mechanical gates |

The method works with both families of verifier: interactive proof assistants such as Lean 4, and auto-active verifiers such as Verus. Most projects should start with the second (next section). It assumes AI agents write most of the code, so every check that matters is mechanical, and humans spend their attention only where no machine can: reading theorem statements against the source.

**The core principle: untrusted producer, trusted checker.** Every agent is an untrusted producer. Each artifact it makes carries its own evidence (a proof, a certificate, a kill statement, a receipt), and a small program that a human can audit checks that evidence. Trust goes to the checkers and never to the producers, so the trusted part stays small while the produced part grows. An optimizer returns a solution with its certificate; a prover returns a proof that the kernel checks; a worker returns a diff with the receipts of its gates.

**The second principle: search for the ways each claim could be false.** A claim counts only when someone has actively tried to break it: mutants against the statements, omission mutants against the spec, a red team against the coverage of the source. Report how strong that search was and where it stopped. No finite campaign proves that no wrong implementation exists, so a successful campaign is never reported as absolute correctness.

