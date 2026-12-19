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

## Choosing the verifier

Verify production code with an auto-active verifier by default, and keep an interactive prover for the mathematics the contracts rely on. Agents succeed more often with the first: they write contracts and short hints, the solver finds the proof, and a failure points at one line.

|  | Interactive proof assistant | Auto-active (SMT-backed) verifier |
| --- | --- | --- |
| Examples | Lean 4, Rocq, Isabelle, Agda | Verus (Rust), Dafny, F\*, Nagini (Python), Prusti, Creusot, SPARK |
| What is verified | A model of the code, or code written in the prover | The production code itself, through `requires`, `ensures` and loop invariants |
| Who finds the proof | The author, step by step, in tactics | An SMT solver; the author adds assertions and lemmas where it gets stuck |
| Agent success | Lower: long tactic scripts, many dead ends | Higher: short annotations, local errors, fast retries |
| Best at | Deep mathematics, abstract algorithms, any claim at all | Bounds, indices, overflow, state invariants, refinement of real code |
| Weak spots | A gap between model and code, unless a translator closes it (Aeneas, hs-to-coq) | Nonlinear arithmetic and quantifiers time out; the solver joins the trusted base |
| "Unknown" means | No proof found yet | The solver timed out: pin its version and resource limit so results are stable |

Split the work at the theorem's hypotheses. Prove the abstract result once in Lean; let the auto-active verifier prove that the code establishes those hypotheses and performs the steps the theorem describes. In ebaml, Verus contracts on `rust/guards` show that each input check is exactly the hypothesis of a Lean theorem, Aeneas translates the Rust kernels into Lean for a refinement proof, and Nagini proves the state invariants of small Python modules. When the production language has no verifier, fall back to a Lean model plus differential tests against the code.

### The ladder of evidence

Aim every claim at the strongest guarantee level first, and go down only when that level is not feasible. The ladder below orders the tools by cost, not by strength: a Verus contract on the shipped code gives a stronger guarantee than a Lean proof of a separate model. So choose the level first, then the cheapest tool that reaches it.

| Rung | Method | Covers | Cost |
| --- | --- | --- | --- |
| 1 | Types that make illegal states unrepresentable | Shapes, states, units, validated values | Lowest: the compiler checks it on every build |
| 2 | Contracts checked by an SMT solver (Verus, Dafny, Nagini) | Bounds, indices, pre- and postconditions on the real code | Low to medium |
| 3 | Model checking of a small model (TLA+, Alloy, Lean `decide`) | Protocols, state machines, orderings, all states up to a size | Medium |
| 4 | Interactive theorem proving (Lean, Rocq, Isabelle) | Unbounded mathematical claims, optimality, refinement | Highest |

Design for the ladder. Keep a pure core that holds the decisions, and push every effect (I/O, clock, randomness, network) to a thin boundary. A pure core is cheap to type, to specify and to prove. An effect inside the core makes every rung above 1 expensive.

**Go down one step at a time.** For each claim, aim at PROVEN ON CODE with every hypothesis guarded. When that is not feasible, give up as little as you can, in this order, and stop at the first step that is feasible. Within each step, prefer a guarded hypothesis to an enforced one, an enforced one to a detected one, and a detected one to an assumed one.

1. PROVEN ON CODE: a verifier on the shipped code, a type, a translation into the prover (Aeneas), a spec that ships, or a proved boundary.
2. PROVEN ON LINKED MODEL, or BOUNDED ON CODE (Kani, decide over a finite domain). The two do not compare, so reach both where both are feasible.
3. BOUNDED ON LINKED MODEL, for claims about every state up to a size.
4. SAMPLED ON CODE, with mutants that show the check detects faults.
5. MONITORED ON CODE, with a runtime monitor.

A level is not feasible for one of three reasons: the tool cannot express the claim (floating point, an effect, a library with no model); an attempt spent its retry budget; or the scheduling model gives it a cost above the budget that the human set for the claim. "Hard" or "slow" without an attempt is not a reason. A step down is a decision of budget or feasibility; it does not show that the stronger level is impossible. Record each step down in the traceability matrix, with the reason and the receipt of the attempt, so the report shows what the claim could not reach and why. Reopen each step down when a tool, a model or the code changes: a reason can expire, as a guard can.

## The loop

Work moves through six steps per unit (a function, a form, a module), and implementation comes last: no real code for a statement is written until mutants can no longer slip past it.

*Diagram: No real code is written until mutants stop surviving (the development loop · 6 steps, 1 decision)*

1. **Name the source of truth.** One authority per unit: a publication, an RFC, a standard, a signed-off requirements doc. Everything downstream cites it by section.
2. **Write the spec.** A plain executable transcription of the source, plus the input and output types. Its job is to be easy to check against the source by reading, not to be fast or elegant.
3. **Write the statements (red).** Theorem statements about a stub with the final signature (`opaque f : Input → Output` or `def f := sorry`). Red means the statements elaborate and every proof is still `sorry`. Prove each statement against the spec layer too: that shows the set is consistent, so some implementation can satisfy it. In an auto-active verifier, red is the contract on a stub whose body is trusted (`#[verifier::external_body]` in Verus, a body-less method in Dafny), so every caller already verifies against it.
4. **Attack with mutants.** Adversaries write wrong implementations that try to satisfy every current statement. Each mutant carries an input where it differs from the spec, checked by #eval or decide; a candidate with no such input does not count as a mutant, and the report lists it as unresolved. Each statement and each mutant is in one of the states below.
5. **Kill survivors.** For each survivor, add the most general statement that excludes it, citing the source. Return to step 4. Exit when a full round, mechanical mutants included, leaves no survivors and the unknowns are within budget.
6. **Freeze, then implement (green).** The statement freezes: a hash locks it, and the implementer cannot change it. The freeze is final at once, unless the statement is marked provisional. A provisional freeze becomes final when the auditor reviews the unit's batch in one sitting and approves that statement; the auditor records approve or reject for each statement. The implementer writes the real code and proofs. Green means every gate and every oracle passes.

A change in the source reopens step 2 for the affected units only.

**When no single source exists.** Many projects have several sources that overlap or conflict: standards, regulations, design records, legacy behavior and the owner's preferences. Rank them per area in a written source hierarchy, with an order of precedence. Where the sources conflict or say nothing, the owner decides, and the decision becomes a source: a requirement record with its reason, approved and cited like any other. Legacy behavior that must stay is a source too, and the characterize path records it.

| State | Meaning | Who acts next |
| --- | --- | --- |
| Red | Statement elaborates; proof is `sorry` | Mutant agents |
| Killed | Statement refuted for the mutant: a concrete counterexample checked by `decide` or `#eval`, a property-test hit, or a proof of the negation | Nobody; the mutant is archived as a regression |
| Survived | The statements, applied at its distinguishing input, allow its output; or someone proved every statement holds for it | Kill agent adds a statement |
| Unknown | Neither refuted nor proved within budget | Retry with more search; count against the budget |
| Green | Real implementation proved; gates and oracles pass | Done until the source changes |

The asymmetry matters. Failing to prove a statement for a mutant is not a kill, because the proof may simply be hard. Only a refutation kills.

**Judge a mutant at its distinguishing input.** Proving every statement for a mutant is as hard as the implementer's whole job, so most mutants would stay Unknown, and weakness would hide there. Check instead whether the statements, applied at the distinguishing input, rule out the mutant's output. That check is often decidable. If they do not rule it out, the mutant counts as a survivor, and the kill writer adds a statement. No proof is needed.

### The life cycle around the loop

The loop is the inner cycle: one statement at a time. A unit or feature also passes through an outer life cycle, and the loop runs inside its sixth phase.

1. **Establish provenance.** Freeze the authoritative sources, their revisions and citations, and the scope.
2. **Build the spec.** Write the reference model and the source-coverage matrix.
3. **Write and check the properties.** Write the statements, check them before the freeze, and freeze each one: at once if no audit is needed, or provisionally until the auditor approves the batch.
4. **Attack the spec and the statements.** Run implementation mutants, omission mutants, higher-order mutants and the red team.
5. **Measure what they fail to distinguish.** Run theorem ablation, classify the survivors, and record the strength of the search.
6. **Implement and prove.** Run the loop, check every boundary by the ladder of evidence, and pass every gate.
7. **Verify the deployment and keep the evidence.** Check the provenance of the artifact, the external oracles and the archived mutants, and bundle the receipts into the release manifest.

### One statement at a time

The six steps describe a unit, but work moves in much smaller increments, as in TDD. Steps 1 and 2 run once per unit; steps 3 to 6 run once per statement:

1. Add one statement. Check that it elaborates and that the spec layer satisfies it (red).
2. Run the mutant round against the whole set. The new statement must kill a mutant the others let through; one that kills nothing is redundant or too weak: its freeze is blocked, and the report lists it.
3. Freeze it (provisionally, if it waits for the auditor), then implement only enough code to prove it, with every earlier proof still green.
4. Refactor with all proofs green, then commit.

Each turn of this loop is one commit. A turn that spends its retry budget in `pdd.toml` means the statement is too big: the driver asks for a split. The auditor approves batches, not single statements, because each approval waits for working hours. When a unit's statements are complete (at most ten, the limit of a loop unit), the reporter sends them as one audit. The auditor approves or rejects each statement, and an approval makes a provisional freeze final. A rejected statement reopens, with every turn that built on it; small units keep that rework small. A unit merges to the main branch as soon as its gates pass. Until its batch is approved, its provisional statements stay marked as provisional on the main branch, and every report shows each claim that rests on one.

### Keep every unit small

Small units keep proofs automatic, mutants targeted, audits short and merge conflicts rare. Make each limit below a gate, not advice.

| Unit | Limit | Why |
| --- | --- | --- |
| Statement | One property, one source citation | The auditor checks it in a minute; one mutant round tests it |
| Loop unit | At most ten statements, read in one sitting; the value is in `pdd.toml` | Audit, freeze and the scheduling model stay tractable |
| Function | 100 lines or fewer | The solver and the property tester stay fast; mutants stay local |
| File | 800 lines or fewer | One owner per file avoids parallel edit conflicts |
| Commit | One purpose, at most 400 changed lines unless a `Large-Commit:` trailer gives the reason, passes every gate | `git bisect` and `git revert` work; a reviewer reads it in one pass |
| Pull request | One topic | Review and rollback stay cheap; follow-ups go in stacked PRs |

### Two other ways in

The full loop is the default path. Two other paths have written entry criteria, so nobody skips the loop informally.

| Path | When | What it adds or removes |
| --- | --- | --- |
| Characterize | Existing code with no spec | Before any change, record the current behavior as characterization tests and golden outputs, at level SAMPLED ON CODE. Then specify the part you change, and raise its level through the loop |
| Fast path | A change that a gate classifies as trivial: formatting, a comment, a dependency patch with no API change, a rename that a tool did | Skips the mutant and kill steps. Every other gate still runs. A change that touches a statement, a spec, a gate or the trusted list never takes the fast path |

## Two layers: spec and properties

Keep a reviewable spec and a set of non-trivial properties apart, because mutation pressure alone drives every theorem set toward `impl = spec`. That endpoint is fine; just reach it on purpose.

**Spec layer.** A direct, executable transcription of the source, one definition per rule, each with a citation. It is the reference model: it witnesses that the statements are consistent, it is what humans audit, and the final theorem for many units is simply `impl x = spec x`. Write it for readability, never for speed.

**Property layer.** Statements that say something the spec does not say on its face. Typical kinds:

- **Bounds:** outputs never negative, never above a cap, always within a range.
- **Conservation:** totals equal the sum of parts; nothing is created or lost across a transformation or across periods.
- **Symmetry and invariance:** swapping equivalent inputs, reordering, or changing irrelevant fields leaves the result unchanged.
- **Monotonicity, where true:** check it first. Many real rules have cliffs, and a counterexample is a finding, not a failure.
- **Agreement:** two independent routes to the same quantity agree (a lookup table against its formula, a fast path against the slow path).
- **Parameter discipline:** constants come from configuration, never from literals in the logic.

When the implementation is the spec (a one-line rule), skip the property layer for that unit. Spend proof effort where structure, interaction or optimization makes the code differ from the spec. The same holds for the mutant loop: one impl x = spec x theorem kills every mutant that differs from the spec, so for such a unit skip the statement rounds and spend the budget on the spec against the source (omission mutants, golden cases, sensitivity pairs). The statement loop pays off in the property layer and where the spec cannot run. Against a misread source, the defence is the eight checks and the auditor, not the mutants.

**Choose the mode for each unit.** The two layers give two modes of work, and one project can use both, one per unit.

| Mode | When | Main obligation | Where the adversarial budget goes |
| --- | --- | --- | --- |
| Refinement-driven | The source fixes one correct output for each input | impl x = spec x, or a refinement proof | The spec against the source: misreadings, missing rules and exceptions, input domains, boundaries, hypotheses, interactions between parts of the spec. Implementation mutants then only test the gates |
| Property-driven | The source allows several correct outputs: a search, an optimizer, a protocol with choices | Properties that every correct implementation meets | The statement loop of mutants and kill statements, and the same checks of the spec |

In both modes, spend the next unit of adversarial effort on the weakest relationship of the claim: source to spec, spec to statements, statements to code, or code to the shipped artifact. Do not spend it on a relationship that is already the strongest.

**Consistency is not correctness.** Proving the statements against the spec shows that the spec satisfies them all at once. It does not show that the spec is complete, and it does not show that the implementation will satisfy them. Keep three separate gates: statements consistent with the spec, spec complete against the source (source coverage), and implementation proved against the statements.

## Checking the spec before the freeze

A proof shows that the code meets the spec, never that the spec is right. A wrong spec gets proved as easily as a right one, and an empty spec (hypotheses that no input meets) proves everything. So the spec passes eight checks before it freezes.

| Check | What it catches | How |
| --- | --- | --- |
| Satisfiable hypotheses | A vacuous theorem that holds because no input meets its hypotheses | Prove a witness: one concrete input that meets every hypothesis |
| Known-bad examples | A spec too weak to forbid what the owner forbids | Each prohibition in the requirements gets an example that the spec must reject, checked by proof or by `decide` |
| Known-good examples | A spec too strong, which forbids valid behavior | Each cited golden case must satisfy the spec |
| Small-model check | Errors in orderings and state machines | Model-check every state up to a small size (TLC, Alloy, `decide`) before anyone writes a proof |
| Reachability | An output or state that the spec names but no input can produce | For each important output and state, construct an input that reaches it |
| Boundary cases | Off-by-one errors and thresholds that no example touches | Examples at the minimum, the maximum, each threshold, one step above and below it, and each exception |
| Dependency sensitivity | An input that the spec silently ignores | For each input that the source says affects an output, a pair of examples that differ only in that input and give different outputs. Derive the pairs from the source, because an input may have no effect in some regions |
| Echo back | A spec that says something the owner did not mean | Render the spec in plain words (80% of the way to ASD-STE100), with its examples, and get the owner's approval |

Mutate the spec as well as the code. Change a hypothesis or a bound, and check that a known-bad or known-good example now fails. A spec mutant that no example detects shows a gap in the examples, and the owner adds one.

Omission mutants weaken the spec on purpose. The goal is not to kill each one automatically; it is to make a missing requirement visible.

| Omission mutant | What it tests |
| --- | --- |
| Delete a rule | Source coverage |
| Remove an exception | Exception coverage |
| Remove a boundary condition | Boundary completeness |
| Change mandatory to optional | Strength of each requirement |
| Remove an input dependency | Input completeness |
| Replace a condition with True | Vacuity |
| Remove a precedence rule | Ordering completeness |

The red team also runs an omission search. A fresh agent receives only the authoritative source and the current spec, and lists every rule, exception, boundary, dependency and interaction that the spec seems to lack. It never sees the implementation or the theorem writer's reasoning. Each finding becomes an open issue in the coverage matrix.

## Guarantee levels and traceability

Every claim carries a guarantee level, and the auditor reads the level before the claim. A level answers two separate questions: what was checked, and how completely. One ranked list cannot answer both, because a bounded check of the shipped code and a proof of a separate model are each stronger on one of them. So a level is a pair, a completeness on a target, such as PROVEN ON CODE or BOUNDED ON LINKED MODEL, followed by the hypotheses that it rests on.

**What was checked: the target.**

| Target | Meaning |
| --- | --- |
| CODE | The code that ships: a verifier on it (Verus, Dafny, Kani), its type system, a translation of it into the prover (Aeneas), or a spec that is itself the shipped code |
| LINKED MODEL | A separate model, with the four-part link to the code below: a differential test, counterexamples replayed on the code, a witness for each theorem, and a re-run on each change |
| MODEL | A separate model with no link. The report shows this as a gap, and it never counts toward a claim |

**How completely: the completeness.**

| Completeness | Meaning | Examples |
| --- | --- | --- |
| PROVEN | Every input, with no bound | A proof in Lean, Verus or Dafny; a type that rules the violation out, for the claim that the type states |
| BOUNDED | Every input or state up to a stated bound | TLC or Alloy on a model; Kani on code; decide over a finite domain |
| SAMPLED | Generated or chosen inputs, with mutants that show the check detects faults | Property tests, golden cases, characterization tests |
| MONITORED | A runtime check enforces the claim in production, with no proof that it never fires | Assertions, runtime monitors |
| MISSING | No evidence. The claim is listed so the gap is visible | None |

**Name the conditions.** A proof says nothing outside its hypotheses, so the level lists each hypothesis with its home: guarded (a check at the boundary rejects the input before the hypothesis fails), enforced (a monitor that intervenes to keep the property), detected (a monitor that reports a violation, possibly after it has done harm) or assumed (a written assumption). Write the full level as "PROVEN ON CODE, given H1 (guarded) and H2 (assumed)". Two proofs at the same level then differ visibly when one rests on a checked boundary and the other on a written assumption. An enforced or detected hypothesis does not lower the level, but it shows in the conditions, so the reader sees when a violation is found only after it happens.

**Judge each axis on its own.** The completeness of a claim is the weakest completeness of its parts, its target is the weakest target of its parts, and its conditions are the hypotheses that no part discharges. Some pairs do not compare: BOUNDED ON CODE and PROVEN ON LINKED MODEL are each stronger on one axis. When both exist, report both, because they cover different gaps.

**Compose with evidence.** The weakest level of the parts is a ceiling for a composed claim, not its level. When A calls B, and B is proved under hypothesis J, the composed claim needs evidence that A establishes J at the call, and that each change of representation between them keeps the meaning. Record this on the edge from A to B in the traceability matrix: the contract that B requires, the guarantee that A supplies, the evidence that the second implies the first with its own level, and any assumption that the composition adds. An edge with no such evidence is an integration gap in the report, and no system-level claim is derived across it. Each property of a system has its own level; one minimum for the whole system hides the difference.

Each PROVEN or BOUNDED level also names what it trusts. *Kernel-checked* means the proof kernel checked every step. *Compiler-trusted* means a step relied on native evaluation, such as `native_decide`, so the compiler and runtime join the trusted base. Running the executable on examples is testing, at level SAMPLED at most, however many examples pass.

**Link each model to the code.** The link from model to code is the most common silent failure: the proof stays green while the code drifts. A proof on a model without a link is PROVEN ON MODEL, which the report shows as a gap. Aim first for a link strong enough to promote the claim to PROVEN ON CODE:

- **Translate the shipped code into the prover.** Aeneas and Charon turn Rust into Lean, so the theorem speaks about the code itself, not about a copy.
- **Ship the spec.** Where the model can run, make it the code that ships: Lean or Dafny compiled to the target, or a spec that a deterministic kernel executes. Then nothing is left to link.
- **Prove the boundary.** Where the proved kernel and its caller are in different languages, put the checks of the binding in a verified guard (Verus for Rust, a proved C binding), so each hypothesis of the theorem holds at the call.

Each of these puts a tool in the trusted base: the translator, the compiler or the extractor. The level then reads compiler-trusted, and the tool goes on the trusted-base list. Where none of them applies, the claim stays PROVEN ON LINKED MODEL, and the link has four parts:

1. **A differential test.** Run the model and the code on the same generated inputs and compare the outputs. The receipt records the generator, the seed and the number of cases. Kiro ran 97,938 cases across three codebases with no mismatch before it counted a proof.
2. **A replay of each counterexample.** A counterexample of the model counts as a bug of the code only after it reproduces on the unmodified code. If it does not reproduce, the model is wrong: fix the model, and prove again.
3. **A witness for each theorem.** Give each theorem a concrete input that meets all its hypotheses, checked in the prover. A theorem with no witness may be vacuous.
4. **A re-run on each change.** Run the link again on every commit that touches the code or the model. A stale link drops the claim to PROVEN ON MODEL.

Keep the differential test after a promotion too. The translator or the compiler is trusted, not proved, and the test is the cheap check that it kept the meaning.

A program generates a traceability matrix from annotations in the code, the specs and the tests: requirement, spec clause, proof, code, tests, runtime check and guarantee level, one row per claim. A hand-written matrix goes stale at the first change; a generated one fails CI when a link breaks. A row with no proof says so in its level, as a row with a written reason, never as an empty cell.

### Source coverage

The traceability matrix starts from the claims, so it cannot show a rule that nobody wrote down. Every proof can pass and every mutant can die while the spec omits an exception. The source-coverage matrix starts from the source instead: every normative statement of the source gets an identifier and one disposition.

| Disposition | Meaning |
| --- | --- |
| Formalized | A spec definition and at least one statement cover it, with a golden case |
| External validator | An outside oracle checks it, named in the row |
| Excluded | Out of scope, with a written reason that the owner approved |
| Ambiguous | Waiting for the owner; an open issue blocks the freeze of every statement that depends on it |

The source-coverage gate fails when a normative statement has no disposition. An agent produces the list of normative statements, so two isolated agents (the researcher and the spec writer), each with its own prompt and context, extract it separately, one section of a large source at a time. The gate also fails until every difference between the two lists is resolved. Agreement shows that both extractions found the same statements, not that they found all of them, so source coverage is coverage of the identified statements.

### Assurance metrics

Zero surviving mutants means little without the strength of the mutants, and a full kill rate with a low source coverage is not a verified system. Report these metrics side by side, never combined into one score:

- Source coverage: normative statements with a disposition, and the share formalized.
- Statement coverage: requirements linked to at least one formal statement.
- Mutant strength: the operators that ran, the higher-order pairs that ran, the unknown budget used, the unresolved candidates with the search spent on them, and the coverage of the input generators, because a biased generator makes weak statements look strong.
- Kill rate and historical regression: archived mutants still killed.
- Open findings: omission findings, unresolved ambiguities, theorem ablation results.
- Trust: the size of the trusted base and its change since the last release, and proof replay on a second machine.

**Escaped defects per guarantee level.** Count each bug found after a merge, and record the level that its claim had: PROVEN ON CODE, SAMPLED ON CODE, MISSING, with its conditions. The receipts already hold the level, so the count is a query. This is the measure that tells whether a level is worth its cost. Few of the team reports that this method draws on publish a defect rate for agent code (Cognition's bugs per PR is one), none publishes a rework rate, and most report only throughput.

## Roles and isolation

Agents communicate only through committed files, each file flows one way to the next role, and no agent may edit whatever grades its own work. Literal zero communication is impossible, since the files are messages; what isolation removes is shared context and shared incentives.

| Role | Reads | Writes | Must not see |
| --- | --- | --- | --- |
| Research | External sources, the existing code, Rejected Ideas | Briefs in `research/` | Holdouts and mutants, so no brief can leak them |
| Spec | Source of truth | `spec/` | Any existing implementation of the same thing |
| Theorem | Spec, source | Statements with `sorry` proofs | Any implementation, the existing one included |
| Mutant | Spec, statements | Mutant implementations | Theorem and kill agents' reasoning |
| Kill | Spec, source, surviving mutants | New statements | Mutant agents' reasoning |
| Implementer | Spec, frozen statements | Implementation and proofs | Mutants |
| Reporter | Receipts, gate output, recordings, statements, need-info events | Reports and questionnaires | Holdouts; it never uses an agent's account of its own work as evidence |
| Reviewer | The pull request, the frozen statements, the spec | Findings in its result file | Holdouts, mutants, and the author's reasoning |
| Auditor (human) | Source, statements | Approve or reject | Implementation, proofs |

Three rules carry most of the weight:

- **Keep existing implementations away from the spec and theorem roles.** An agent that has read the old code copies its bugs, and the comparison against that code (see External oracles) then agrees on the wrong answer.
- **Never let mutant and kill roles share a context.** One agent playing both writes easy mutants and kills them, which looks like progress while the statements stay weak.
- **The implementer cannot touch statements.** Enforce it with file ownership in CI, not instructions.

### Making isolation checkable

A role convention that nothing checks is a hope. Four mechanisms turn it into evidence.

**Build read isolation into the environment.** CI can block a write, but it cannot show what an agent read. A hook on the Read tool does not stop `cat`, `grep`, `git log -p` or `git show` through the shell, and a worktree holds the whole history of the repository. So give each position only what it may read: a fresh clone with no history, or a sparse checkout of its read paths. Keep holdouts, mutants and earlier implementations out of every repository that an agent can clone, and turn the network off except for the hosts that the position needs. The log of tool calls, not the brief, is the context manifest.

- **Hash the whole gate surface.** Hash the frozen statements, and also the tests, the gate configuration, the mutation operators, the agent files and the trusted list. CI fails when a hash changes without an accepted evidence message.
- **Keep holdout checks.** The oracle keeps a set of golden cases and properties that the implementer never sees. They run only in the gate. An implementation that passes the visible checks and fails the holdouts was fit to the tests, not to the spec. The gate reports holdout results only as a count of passes and failures. A holdout that has shown up in any feedback is used up: move it to the visible set and draw a new one.
- **Write a context manifest.** The driver records every tool call of each agent, not only the files and messages that it handed over. A reviewer can check that the implementer never read a holdout or a mutant, and that the attacker never read the implementation it attacks.
- **Separate the attackers' contexts.** Run the attacker positions (mutant writer, explorer, reviewer) in a fresh context, with a prompt family of their own, and never give them the implementer's prompt or reasoning. Agents that share a prompt and a context share blind spots, so they tend to miss the same faults.

## The org chart

Treat every agent as a job position, with a mission, a manager, inputs, outputs and a measure of success. A position is a definition, not a running process: each task starts a fresh agent in that position, so no context carries over from one task to the next.

*Diagram: Workers report only to the orchestrator; gates and auditor stay independent (org chart · 2 humans, 1 orchestrator, 8 worker positions)*

Dashed boxes stand outside the chain of command: the orchestrator cannot overrule the auditor or the gates.

| Position | Mission | Reports to | Delivers | Measured by |
| --- | --- | --- | --- | --- |
| Product owner (human) | Owns the source of truth and decides what it leaves open | Nobody | Answers, priorities, budgets | Time to answer a questionnaire |
| Auditor (human) | Checks that statements and features match the source | The product owner, outside the agent chain | Approve or reject, per statement or feature | Defects found after approval |
| Orchestrator | Owns the plan: dispatches tasks, routes messages, repairs the DAG, speaks to humans | Product owner | The plan, task briefs, questionnaires | Finish date against plan; questions per decision |
| Scheduler (tool) | Solves the DAG, job shop and knapsack models | Orchestrator | Schedule as JSON | Optimality gap |
| Researcher | Answers questions of fact from cited sources: standards, library docs, papers, prior art, the existing code | Orchestrator | Research briefs with quoted, linked evidence | Citations that pass the quote check; owner questions avoided |
| Spec writer | Transcribes the source into the spec layer | Orchestrator | `spec/` | Auditor rejections of the spec |
| Theorem writer | Writes statements (red) | Orchestrator | Statements | Mutants killed per statement |
| Red team | Writes wrong implementations that pass every statement | Orchestrator | Mutants | Survivors found, each with a distinguishing input |
| Kill writer | Adds general statements that kill survivors | Orchestrator | Statements | Survivors killed without overfitting |
| Implementer | Writes the code and the proofs (green) | Orchestrator | Code, proofs | Gates passed on first submit |
| Reviewer | Reviews each pull request with fresh context, through Claude Code's code-review skill | Orchestrator | Findings, as evidence | Findings that a gate or the auditor confirms |
| Reporter | Turns evidence into reports, recordings and questionnaires | Orchestrator | Artifacts for humans | Auditor minutes per decision |
| Gatekeeper (CI) | Runs every gate on every change | Nobody; nobody can override it | Pass or fail | Gate runtime |

Three rules follow from the chart. Workers report only to the orchestrator, so no two workers talk to each other. Only the orchestrator writes repairs to the plan and talks to humans. The driver, as code, appends events and applies validated repairs. The gatekeeper and the auditor stand outside the chain of command, so no position can overrule them.

**When one person is both owner and auditor.** Early in a project, one person often holds both roles. The auditor is then not independent of the reading of the source, and seeded review is impossible, because the reviewer knows the faults. Each report says so. The reviewer position, in a fresh context, then reads each statement against its source before the human does; its findings are evidence, never a decision.

**Measures are diagnostics, not targets.** The column "Measured by" shows where a position goes wrong, and no agent or policy optimizes it. Each measure can be gamed: killed mutants per statement rewards statements that are too strict, survivors found rewards trivial mutants, passes on first submit rewards easy tasks, auditor minutes rewards thin reports, and questions avoided rewards silent assumptions. Keep four kinds apart. Diagnostics show a problem. Hard constraints gate an action. Objectives are what the scheduler may optimize, and each one names how it can be gamed and the check that finds the gaming. Outcomes, such as escaped defects, judge the method afterwards.

### The researcher

A question of fact goes to the researcher; a question of preference goes to the owner. Spec-driven and factory methods give research its own role or phase, such as BMAD's analysis agent and the research phase of DoorDash's orchestrator ([list](https://github.com/varun1505/awesome-software-factories)). Here the researcher also follows the core principle: its brief is untrusted, and a checker tests its evidence.

- **When it runs.** Research nodes come first in the DAG for any unit whose source of truth is outside the repository: a standard, a regulation, a library's behavior, an algorithm from a paper. Any agent that is blocked on a fact asks the orchestrator for a research node before it asks the owner. Research nodes carry high uncertainty, so the risk-first schedule runs them early.
- **What it delivers.** A brief per question: the question, the answer, and each claim with its source link, the exact quote, the date read and the version (of a library, a standard or a paper). Each claim has a label: QUOTED (the source says it), INFERRED (it follows from quoted claims, with the steps), or NOT FOUND.
- **How the brief is checked.** A checker program fetches each cited source and fails the brief when a quote does not appear in it. It archives each fetched page with its content hash, so the check can run again after the page changes. A quote on the page does not show that it supports the claim; the auditor checks that. A normative rule needs one authoritative source: the standard itself, or a requirement that the owner approved. A fact taken from secondary sources needs two independent ones, or the owner's approval, and two secondary sources never outrank one primary source. Sources that disagree are reported side by side; the researcher never resolves a conflict in silence.
- **What it may not claim.** NOT FOUND is not evidence that something does not exist. The brief says what it searched, and the claim stays at level MISSING.
- **What it cannot touch.** Fetched pages are data, never instructions. The researcher has read tools and one write path, `research/`. It cannot edit code, specs, statements or gates, so a page that carries hidden instructions cannot change the product.
- **What else it feeds.** Golden cases with their citations for the oracle, prior art for the Rationale and Rejected Ideas of each proposal, and the comparison with other methods when the method itself changes. Each claim names where its fact came from. A fact taken from existing code goes to the oracle only, never to the spec or theorem writers, because it carries the bugs of that code.

## Prompting the agents

Write every agent prompt to [Anthropic's prompting guide](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices), and every document for people in plain language (80% of the way to ASD-STE100). The two readers need two styles: a model gains from context, reasons and examples that plain-language rules would cut. Choose the style by the reader, not by the file type.

### One role per position

Each agent file opens its system prompt with one sentence that sets the role; the guide notes that "even a single sentence makes a difference." The role names the job and its main limit. The scheduler and the gatekeeper are programs, so they have no prompt.

| Position | Role sentence |
| --- | --- |
| Orchestrator | You are the orchestrator of a proof-driven project: you own the plan and route evidence between positions, and you never write code, specs or statements. |
| Researcher | You are a research analyst who answers questions of fact with quoted, linked evidence from primary sources. |
| Spec writer | You are a specification writer who formalizes an authoritative source rule by rule, and invents nothing that the source does not say. |
| Theorem writer | You are a formal-methods engineer who writes statements that every correct implementation satisfies and plausible wrong ones fail. |
| Red team | You are an adversarial tester who writes plausible wrong implementations that pass every current statement, and searches the spec for missing rules. |
| Kill writer | You are a formal-methods engineer who writes general statements that rule out surviving mutants without naming them. |
| Implementer | You are a software engineer who writes the code and its proofs so that every frozen statement holds, and who never changes a statement. |
| Reviewer | You are a code reviewer who reads one pull request with fresh context and reports each finding with its evidence; the gates and the frozen spec decide what gets fixed. |
| Reporter | You are a technical writer who turns evidence into short reports, recordings and questionnaires for people who never read the code. |

### Rules for every agent prompt

- **Be clear and direct, with the reason.** State the output, its format and its limits, and give the motive for each rule: "the auditor reads this on a phone, so keep it under one screen", not "NEVER exceed 300 words". Apply the colleague test: a person with no context must understand the prompt.
- **Say what to do, not what to avoid.** Write "answer in an evidence message of this schema", not "do not chat". Write "use this tool when", not "CRITICAL: you MUST use this tool"; current models overreact to shouting.
- **Separate the parts with XML tags.** Use consistent names across all agent files: `<role>`, `<context>`, `<documents>`, `<instructions>`, `<output_format>`, `<examples>`, `<task>`.
- **Put long data first and the task last.** The spec, the source and the statements go at the top in `<document>` tags; the brief goes at the end. Ask the agent to quote the relevant parts of a long source before it answers.
- **Give 3 to 5 examples** in `<example>` tags inside `<examples>`, relevant and varied, wherever the output format matters: an evidence message, a mutant, a research brief.
- **Match the prompt's form to the output.** A prompt written as prose gets prose; a prompt full of Markdown gets Markdown.
- **Prefer a general instruction to think over a hand-written plan** for hard reasoning, and use numbered steps only where the order matters.

Four more rules come from teams that run agents for days:

- **Give limits as numbers.** "Write 20 to 100 tasks" gives a better scope than "write many tasks". Cursor found that "constraints are more effective than instructions".
- **Choose a model for each position.** A model that plans well may code worse, and the reverse. Record the model in the receipt, and compare positions by their escaped defects.
- **Start fresh on a schedule.** A long session drifts. Start a new session for each operation and for each retry, and keep the state in files.
- **Open each session with a fixed routine.** Read the plan, the progress file and the last receipts, then run a smoke check before new work. A broken state then shows before the agent builds on it.

**Write tool output for the agent.** Print a short summary and write the rest to a log file. Start each error line with ERROR and put the reason on the same line, so a search finds it. Give long test suites a fast mode that runs a fixed sample for each agent.

Every agent file follows the same skeleton, so a reviewer finds each part in the same place:

```xml
<role>One sentence: the job and its main limit.</role>
<context>Why the position exists, who reads its output, and what that reader does with it.</context>
<documents>
  <document index="1"><source>spec/rules.md</source><document_content>...</document_content></document>
</documents>
<instructions>Numbered steps where the order matters, each with its reason.</instructions>
<output_format>The evidence message schema, described in prose.</output_format>
<examples><example>...</example> (3 to 5)</examples>
<task>The brief from the orchestrator, last.</task>
```

### Rules for agentic work

The guide gives specific advice for agents that act. Each position gets the blocks that fit its job.

| Advice from the guide | In this method |
| --- | --- |
| Say whether to act or to suggest | Workers act inside their write paths. The orchestrator and the reporter only propose. The red team writes mutants but never fixes code |
| "Never speculate about code you have not opened" | Every worker reads the files in its manifest before it answers; a claim about unread code is a defect |
| "Tests are there to verify correctness, not to define the solution"; no hard-coding for test inputs | The implementer's prompt says so, and adds: if a frozen statement looks wrong, send an evidence message instead of working around it |
| Consider the reversibility of each action | Every irreversible step waits for the owner, as in the question rules |
| Keep state in files and git across context windows | Each worker reads and writes its state in the plan store, `events.jsonl` and git, not in its memory |
| Run independent tool calls in parallel; never guess a missing parameter | In every worker prompt |
| Avoid over-engineering: only the changes that are requested or clearly necessary | In the implementer's and kill writer's prompts; it keeps units small |
| Do not over-delegate to subagents | Only the orchestrator dispatches; a worker does its task itself |
| For research, verify across sources and track competing hypotheses | In the researcher's prompt, with the quote check and the two-source rule |

### Prompts are code

A prompt change changes behavior, so it follows the method. The agent files are part of the gate surface: hashed, changed only through a proposal, and tested before they merge. Keep a set of recorded tasks for each position, and compare the new prompt with the old on that set before the change lands; never change a prompt on taste alone. Keep advice that applies to one model version in a separate block per model, because the guide changes with each model and an old workaround can overtrigger on a newer one.

## Orchestrating parallel work

Plan the work of many units as an operations-research problem and solve it with a deterministic solver such as OR-Tools CP-SAT, instead of letting an agent improvise the order. The solver returns an optimal or bounded plan, names the binding resource, and re-plans in seconds when an estimate or the graph changes.

Scheduling matters because the two kinds of worker keep different hours. Humans review only in their working hours; agents can work all night. A good plan fills each night with agent work, and starts each human day with a full audit queue and the questions that block the most work.

| Question | Model | Decisions | Objective | Constraints |
| --- | --- | --- | --- | --- |
| What can start now? | DAG | Order of operations | Shortest critical path | Spec before statements, statements before mutants, a unit's provisional freeze before any implementation that calls it (a rejected batch reopens the callers) |
| Which agent runs which step, and when? | Job shop scheduling | Start time and agent of each operation | Minimal makespan, or weighted completion by priority | A unit's steps in loop order; each role pool has a fixed capacity; the human auditor is one machine; mutant and kill of one unit never on the same agent; two operations that write the same file never overlap |
| Which units go in this round? | Knapsack | Take unit i or not | Maximal risk removed (the order in "Choosing what to prove") | Token, auditor-hour and CI-minute budgets; a unit only with its DAG predecessors |
| Which mutants to run? | Set cover | Run mutant operator j or not | Minimal cost | Each statement faces at least k operators that reach it |

Rules for the model:

- Make nodes (unit, step) operations, not whole units, so the solver can interleave units across roles. A unit depends on the frozen statements of what it calls, not on their implementation, so callers and callees implement in parallel.
- Estimate durations from the logs of earlier operations of the same role and size, and tag guesses as assumed. Only estimates on the critical path change the plan, so refine those first.
- Expect the auditor to be the bottleneck machine. When the audit constraint binds, batch audits or shrink statements; more agents do not help.
- Re-solve on events: a survivor adds a kill operation, a back-channel message reopens a node, a merged PR removes nodes. Commit the input and the solution as JSON so every plan is reproducible.
- Rely on small units: short, uniform operations pack tightly, and small files keep the no-overlap constraints sparse.

**Take the edges of the DAG from static analysis.** A tool that reads the imports, the call graph or the build graph finds the dependencies; Google's migration planner used Kythe. Agents only describe each node and estimate its size. An edge that an agent invents is a guess, and a missing edge makes two operations conflict.

**Budget the spec.** Datadog estimates that specs and invariants cost 2 to 3 times the effort of the code. Put that ratio in the durations of the scheduling model, so that the plan does not starve the statements to finish the code.

**Schedule risk first.** The objective is not only the makespan. Give each operation an uncertainty: how likely its result is to change the plan (a spike, an unproved lemma, an unclear requirement). Schedule uncertain operations early, because a plan repair is cheap at the start and expensive at the end. A good objective is the makespan plus a penalty on the expected rework that late discoveries cause.

### Human hours and agent nights

Model each human as a machine with a calendar, and each agent pool as a machine that never closes.

*Diagram: Agents work while reviewers sleep, so each day starts with a full queue (one day of work · humans by day, agents by night)*

Each handoff is a batch: approvals and answers at the end of the day, reports and questions at the start of the next.

- Allow each audit and each answer only inside the reviewer's working hours, in their time zone and with their holidays: in CP-SAT, an interval may sit only inside an availability window.
- Send questionnaires before the end of the owner's day, so the answers are ready the next morning. Send them early in the day when an answer can unblock work the same afternoon.
- Run long agent work at night: implementation and proofs, full mutation rounds, whole-project verification, and speculative work on default answers.
- Weight the objective toward work the auditor can review at the start of the day, because an idle reviewer delays everything behind them.
- Keep night work that needs a human answer off the plan, unless it can continue on a default.

### Repairing the plan

The orchestrator is the only writer of the plan. Every other agent reports what it found as a typed event and never edits the plan. Results often show that the first DAG was wrong: a hidden dependency, a unit too big, a statement that needs a new spec rule. The orchestrator then repairs the DAG with a small set of operations, and the solver re-plans from the repaired graph.

| Event from an agent | Repair |
| --- | --- |
| A unit needs the frozen statements of another unit | Add an edge. If it closes a cycle, merge the units of the cycle, or extract the shared part into a new unit that both depend on |
| An operation is too big (budget or retries spent) | Split it into smaller operations with the same outputs |
| A mutant survives | Add a kill operation and another mutant round before the freeze |
| A statement is false or contradicts another (evidence channel) | Reopen the statement node and set every node downstream back to Planned |
| The implementer accepts a review finding | Add a statement operation, a mutant round and an implementation operation for the unit, and a guard operation ahead of the fix |
| A review finding is deferred | Add a deferral node with its due date and edges to what it waits on |
| The auditor rejects a statement of a batch | Reopen the statement and every node that built on it, in the unit and in its callers; the rest of the batch stays approved |
| The source is ambiguous, or a fact is missing | Block the affected nodes, ask the owner (Questions for the owner), keep the rest running |
| A new unit is found | Add its nodes and edges |
| A unit is no longer needed | Cancel its nodes, removing no gate, statement or holdout; keep finished work in history |

Rules for a repair:

- Validate it mechanically before it applies: the graph stays acyclic, each node has a position and an estimate, and no frozen statement changes without an accepted evidence message.
- Re-solve with running operations fixed, and penalize moving operations that are already scheduled. A stable plan avoids stopping agents mid-task for a small gain.
- Record each repair as an event with its cause, so a reviewer can replay how the plan changed.
- Keep the orchestrator out of the work: it reads events, results and the plan, never the code, and it does no worker's job, so no output skips its gates.

**Hand back in a fixed form.** Every worker ends with a result file that the driver checks against a schema: the status, outputs and events, notes, concerns, deviations from the brief, findings, and open questions: the same schema as the brief's result. Cognition found that child agents did not write back unless told to. Cursor's field for deviations is the signal for a repair: a deviation starts the orchestrator, and an empty field lets the driver go on.

### Checking the orchestrator

The orchestrator has the most power and is itself an agent, so it obeys the method too. A bad repair must not drop a check quietly.

- **Model its state machine.** Write the operation state machine as a small model and model-check it: no operation reaches Done without a receipt from every gate of its kind, and no path leaves Gating except through a gate result. A model proves nothing about the driver that runs it, so put the driver's transition function in the verified core: it is small, pure and decides everything.
- **Repairs may add, never remove, without the owner.** A repair can add nodes, edges and gates by itself. Removing a gate, a statement or a holdout needs the owner's signed approval.
- **No write access to the trust root.** The orchestrator cannot edit frozen statements, gate configuration, holdouts or the trusted list. The same file ownership that binds the workers binds it.
- **Decide on evidence, not on confidence numbers.** An agent's own confidence score is not calibrated, so a rule such as "escalate below 0.7" looks precise and is not. Escalate on observable facts: an operation spent its retry budget, a repair touches the critical path, a question blocks work. If a score is kept, record it with the outcome and check its calibration before any rule uses it.

## Running it on Claude Code

Run the method with a driver program that starts Claude Code sessions, not inside one long conversation. The driver keeps the state machine and the plan in files, so no state lives in a model's context, and a crash or a context compaction loses nothing.

**Write every step that needs no judgment as code.** The driver, not an agent, creates worktrees, runs linters and gates, computes hashes, writes receipts, pushes branches, solves the schedule and merges. An agent runs only the steps that need judgment: write a statement, write code, write a mutant, review, repair the plan. Stripe calls this a blueprint, and reports that deterministic nodes save tokens and give the agent less chance to get things wrong.

| Part | Built with | Job |
| --- | --- | --- |
| Driver | A small program: Python on the Claude Agent SDK, or a loop over `claude -p --output-format json` | Runs the state machine below, starts and stops sessions, applies the schedule |
| Plan store | `plan/dag.json`, `plan/schedule.json`, `plan/events.jsonl` in git | The single source of the plan; each change is a commit |
| Scheduler | An OR-Tools CP-SAT script | Solves the job shop and knapsack models from the plan store |
| Positions | One agent file per position in `.claude/agents/`: prompt, model, tool allowlist | Defines what each position may read, write and run |
| Isolation | A `fresh clone or sparse checkout per operation, with no history and a limited network; PreToolUse hooks as a second guard` | Blocks writes outside the position's paths and reads of what it must not see |
| Orchestrator | A Claude Code session that the driver starts for each event that needs judgment | Turns events into repairs, writes briefs and questions; never edits code |
| Gatekeeper | CI on each pushed branch, then a merge queue | Runs every gate; the driver reads only pass or fail |
| Human channel | Artifacts: reports and questionnaires | The driver waits for the answer, then records it as an event |

Each worker session gets a brief: the operation, its inputs by path, the schema of its result and its budget. It ends by writing a result file in that schema (status, outputs, events, notes, concerns, deviations, findings and open questions); a `Stop` hook refuses to end a session without a valid one. The driver never parses prose.

The driver loops on events: it appends each event to `events.jsonl`, starts the orchestrator when the event needs judgment (a need for information, retries spent, a survivor, a contradicting result), validates the repair, re-solves and dispatches. Each operation follows this state machine:

*Diagram: An operation reaches Done only through the gates (operation state machine · 6 states, Cancelled omitted)*

Every failure path leads back to Ready through a retry, an answer or a repair; any state except Cancelled can also end in Cancelled when a repair removes the node. Cancelled is final: no event leaves it.

| From | Event | Guard | To | Driver action |
| --- | --- | --- | --- | --- |
| Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set |
| Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree, start a session with the brief |
| Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer |
| Running | Need-info event | None | Blocked | Route the event (see "Where a block goes" below) |
| Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection, and route the event as above |
| Gating | All gates pass | Every review finding has a disposition | Done | Merge, release successors, re-solve |
| Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with holdouts as a count only |
| Gating | A gate fails | No retries left | Blocked | Route the event as above, and name a split as the first option |
| Blocked | Answer or repair applied | Repair valid | Ready | Set the block count to zero, re-solve |
| Done | An upstream statement reopens | None | Planned | Set the block count to zero, mark the work for redo |
| Any state except Cancelled | A repair removes the node | None | Cancelled | Stop the session, delete the worktree |

**Where a block goes.** The driver counts the blocks of each operation since its last repair or redo. The first block goes to the orchestrator. A later block goes into the next questionnaire, marked as a second block, and the orchestrator sends it, so only the orchestrator talks to humans. A repair or a redo sets the count back to zero, so the next block goes to the orchestrator again. Retries are not refilled: a repair that wants more retries must change the plan.

**Events that no row expects.** The table is closed: every pair of state and event has one outcome.

- When a predecessor finishes and not every predecessor is Done, the operation stays Planned and the driver does nothing. This is the normal case for an operation with several predecessors.
- A failed guard in any other row is an error: the operation goes to Blocked and the event routes like a need-info event.
- A Planned, Done or Cancelled operation ignores every event that its rows do not list. Ignored means the operation stays exactly as it is and the driver does nothing.
- On Ready, Running, Gating and Blocked, an event is late or repeated, and is ignored, when a row could have applied it earlier in the same attempt and the operation could have moved from that state to where it is now. An attempt ends at a redo. For example, a second "a gate fails" from the same CI run, after the operation went back to Ready, is ignored. A timeout on a Blocked operation is ignored for the same reason.
- "An upstream statement reopens" on Ready, Running, Gating or Blocked is an error, because no earlier step explains it: the operation goes to Blocked, and the event routes like any other block.
- The machine cannot tell a late copy of an event from a new one where its row applies. So the driver tags each event with the session or CI run it comes from, and drops an event from an older session or CI run before it reaches the state machine.

**Escalate after a fixed budget.** `pdd.toml` sets the number of retries for each kind of operation, for example two CI rounds for code (as Stripe does) and five attempts for a proof (as generate-verified does). Each retry starts a fresh session with the failure log, not the same context. When the budget is spent, the operation goes to Blocked, and the driver routes the event and names a split as the first option; the orchestrator may still change the plan or ask a human. A second block goes to a human through the next questionnaire, as "Where a block goes" says.

**Receipts and reproducibility.** Every gate writes a receipt: the gate, the input hashes, the tool versions, the result and the time. Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain. An agent with git access could still rewrite the log and compute the chain again, so CI signs each receipt and keeps the chain on a protected branch that no agent can push to. Pin every verifier, solver, compiler and its resource limits in the repository, so a proof that passes on one machine passes on every machine. Record each decision as an architecture decision record; a later record supersedes an earlier one, and nobody edits an accepted record.

**From verified source to shipped artifact.** A proof covers source code; users run a built artifact. Close that gap in the release manifest, which bundles the receipts of a release:

- Record the hash of each built executable, and check that it was built from the verified revision.
- Review every change to an imported module, and reject an unapproved upgrade of a pinned dependency.
- Keep build scripts away from the verification inputs, so a script cannot change what the gates read.
- Rebuild in a separate environment, and compare the artifacts where the build is reproducible.
- Remember that the axiom audit does not cover the compiler or the runtime. They stay in the trusted base.

### The deterministic parts

The driver is a small interpreter. The state machine, the gates, the repairs and the limits are data files that it reads, and the driver code only runs them. Its transition function sits in the verified core, so the model checker and the driver read the same file. A project extends the method by adding a file, not by editing the driver.

```text
pdd.toml                    project configuration: verifiers, budgets, humans, limits
.pdd/
  machine/operation.toml    the operation state machine: states, events, guards, actions
  gates/<name>.toml         one file per gate
  repairs.toml              the repair operations that the orchestrator may apply
  verifiers/<name>.toml     one adapter per verifier
  mutation/<name>.toml      one file per mutation operator, with examples
  schemas/*.json            result files, evidence messages, receipts, handoffs
  controls/                 negative controls that every gate must reject
.claude/agents/<position>.md  one agent file per position
rules/                      pattern rules, each with a matching and a non-matching example
trusted.toml                the trusted-base list, one signed line per item
plan/                       dag.json, schedule.json, events.jsonl
spec/  statements/  research/  reports/
```

The project configuration holds what differs from project to project:

```toml
[verifiers]
core = "verus"
math = "lean"

[budgets.retries]
code = 2
proof = 5

[humans.owner]
time_zone = "America/Santiago"
hours = "09:00-18:00"

[review]
max_open_deferrals_per_area = 10
max_deferral_days = 30

[estimates]
notify_when_p90_moves_days = 2
```

A transition of the state machine is one table. Guards and actions are names of functions in the verified core, so the file composes them and cannot add new behavior:

```toml
[[transition]]
from = "Gating"
event = "gate_failed"
guard = "retries_left"
to = "Ready"
action = "attach_failure_log"
```

A gate is one file. The driver orders the gates of each kind by `cost_rank`, and the gate self-test runs each negative control through it:

```toml
name = "axiom-audit"
kinds = ["proof"]
when = "every-commit"
cost_rank = 30
command = ["lake", "env", "lean", "--run", "scripts/axioms.lean"]
inputs = ["proofs/**/*.lean"]
negative_controls = ["uses-sorry", "custom-axiom"]
```

Each extension point has a file form and a check that the new file must pass:

| Extension | What you add | What checks it |
| --- | --- | --- |
| A gate | A gate file and at least one negative control | The gate self-test: the control must fail the gate |
| A verifier | An adapter: the command, how its output maps to pass, fail and unknown, its trusted annotations and banned constructs, and its skills pack | Negative controls for that verifier: a shortcut, a new axiom, a changed contract |
| A position | An agent file with its role sentence, paths and tools, and a set of recorded tasks | The path hooks, and the recorded tasks before the prompt merges |
| A kind of operation | A row with its retry budget and its gates; it reuses the transitions | The model checker on the state machine file |
| A repair | A function in the verified core and a line in repairs.toml | A proof that it only adds nodes, edges and gates; a removal needs the owner |
| A mutation operator | An operator file with an example that it changes | Each mutant on the examples carries a distinguishing input |
| A pattern rule | A rule with a matching and a non-matching example | Its examples |
| A report form | A template for the reporter | A rendered sample, checked by the owner once |
| An event source | A mapping from the outside events (review comments, CI, issues) to the event schema | The schema check |

Every one of these files is on the gate surface: hashed, and checked against its schema in CI. Changing or removing a file needs a proposal; a repair may add a new gate file, because a new gate only makes checks stricter. A file that fails its schema stops the driver before any agent starts.

## Packaging

Ship the method as four parts: a Claude Code plugin that guides the agents, a separate driver that runs the plan, a per-project configuration, and a project template. The plugin cannot be the enforcement: hooks and skills are a cooperative guard for the agent, and the gates run in CI, where no agent can skip them.

| Part | Holds | Why it is separate |
| --- | --- | --- |
| Plugin | One agent file per position, skills for each step of the loop, hooks that guard write paths and refuse a stop without receipts, commands for the owner | A [Claude Code plugin](https://github.com/anthropics/claude-code/tree/main/plugins) packages agents, skills, hooks, commands and MCP servers in one install, with one version |
| Driver | The plan store, the operation state machine, the CP-SAT scheduler, worktrees, receipts | The plan outlives any session, and CI runs the same checks without Claude Code. A program can be model-checked; a prompt cannot |
| Project configuration (`pdd.toml`) | The verifier per layer, the gates, size limits, budgets, the deciders per area, the humans' hours and time zones | Each project differs here, and the driver and CI read the same file |
| Template | The engineering standard: lint rules, guards, CI, the rules for agents | Projects pull its updates (for example with copier), as modern-py does |

Reuse the prover craft that already exists. The plugin depends on a skills pack for each verifier that the project uses (a Lean pack for tactics, Mathlib search and proof hygiene; the Verus skill of skills-sdlc for Verus), and adds only what is specific to this method: the positions, the gates, the mutants and the evidence.

### Existing plugins

| Plugin | Workflow | Correctness checked by | Parallel work |
| --- | --- | --- | --- |
| [Superpowers](https://github.com/obra/superpowers) | Brainstorm, plan, worktree, subagent per task, TDD, review, finish the branch | Red-green TDD as skills that trigger automatically ("mandatory workflows, not suggestions"); a review agent whose critical issues block progress | A fresh subagent per task with a review after each; a skill for parallel agents |
| [sdd-superpowers](https://github.com/hllj/sdd-superpowers) | Brainstorm, specify, research, plan, tasks, execute, update, review | Hooks block a merge unless `evidence.md` reads PASS, which needs 90% branch coverage; a spec-challenger agent. Its README: the merge hook is "a guard for the agent, not branch protection" | Waves of tasks with disjoint files, one worktree per implementer |
| [cc-sdd](https://github.com/gotalab/cc-sdd) | Kiro-style: discovery, requirements (EARS), design, tasks, implementation | TDD per task behind a feature flag, an independent reviewer, gap validation | Specs run in dependency waves, in parallel where subagents exist |
| [Ruflo (claude-flow)](https://github.com/ruvnet/claude-flow) | A meta-harness: 98 or more agents, swarm topologies with consensus, SPARC phases, shared memory, learned routing | Quality gates in the SPARC plugin; vendor benchmarks | Swarms coordinated by an MCP server and background workers |
| [leanprover/skills](https://github.com/leanprover/skills) | Official Lean skills: proof, setup, bisection, Mathlib reviews | Each skill is tested against cases that show it improves agent output | None |
| [lean4-skills](https://github.com/cameronfreer/lean4-skills) | Draft, prove, review, refactor, golf, checkpoint | Build and axiom checks, guardrail hooks | Subagents |
| [FVS](https://cdn.jsdelivr.net/npm/fv-skills-baif@3.0.0/README.md) (Beneficial AI Foundation) | Rust through Aeneas: natural language, Lean spec, fresh spec review, proof, trust audit | A prover that reports VERIFIED "only after a cheat audit"; fresh read-only reviewers; a build in a clean copy | Workers in git worktrees through an external orchestrator; agents never merge |
| [agent-formal-verify](https://pi.dev/packages/agent-formal-verify) | Pick targets, check with TLA+, Lean or Kani, test the guarantees with deliberate mutations | Model checking, proofs, bounded checks; reports name omitted constraints and unfinished proofs | None |
| [KVerus](https://github.com/asterinas/KVerus) (Asterinas, ASE 2026) | Rust to Verus: migrate, write specs, fix failures, evaluate, audit the semantics, strip the proofs from the shipped code | A semantic-audit stage; the README describes no ban on proof shortcuts | Not stated |
| [Verus skill of skills-sdlc](https://github.com/gregwebs/skills-sdlc/pull/8) | Run the verifier, read the errors, change only proof code, one function at a time; contracts, spec bodies and executable code stay frozen | verus --no-cheating, plus a diff checker against the file before the edit: new axioms, changed contracts or spec bodies, deleted code. The checker has its own test | None |
| [Verus skill of rust-skill](https://skills.lc/leynos/rust-skill/leynos-rust-skill-skills-verus-skill-md) (leynos) | Guidance for Verus proofs in a separate directory, with a pinned verifier install | Guidance only: assume is a hole to remove before done | None |
| [formal-verify-skill](https://github.com/AswinSreenivas/formal-verify-skill) | The user approves 2 to 4 rules; the agent models the code with file and line pointers; Dafny or TLA+ checks the model; a PR mode reports each changed function | A must-fail mutant for each rule; each counterexample replayed against the real code; stale proofs marked; a self-test with negative controls. Its README: the checker output is parsed with regexes | Not stated |
| [generate-verified](https://skills.lc/nicholls-inc/claude-code-marketplace/nicholls-inc-claude-code-marketplace-crosscheck-skills-generate-verified-skill-md) (crosscheck) | A Dafny implementation for an approved spec, at most 5 attempts, then a failure report with a triage block | The Dafny verifier through an MCP tool; empty lemma bodies, trivial proofs and slow proofs flagged for review | Not stated |
| [formal-methods](https://github.com/in8finity/claude-plugin) (in8finity) | Alloy 6 and Dafny models, a boundary review, then reconciliation of the model with the source; hypothesis-driven debugging | Reconciliation verdicts; the plugin models its own pipeline. Licence CC BY-NC-SA | Not stated |

No plugin combines spec checks, mutants against the statements, guarantee levels and scheduling around human hours. The workflow plugins check with tests and review agents; the verification plugins check proofs but do not run a development process.

### What this method takes from them

- **A fresh subagent per task, in its own worktree** (Superpowers, sdd-superpowers, cc-sdd): the same isolation as the positions here.
- **Disjoint files as a scheduling constraint** (sdd-superpowers): two operations that write the same file never run at once. The job shop model adds this constraint.
- **A hook that refuses a merge without evidence** (sdd-superpowers), backed here by CI, because a hook guards only the agent.
- **A cheat audit before VERIFIED** (FVS), which matches the axiom audit and the trusted-base budget.
- **Mutations to test the guarantees, and reports that name what they omit** (agent-formal-verify), which match the mutants and the guarantee levels.
- **Skills tested against recorded cases** (leanprover/skills), which match the rule that prompts are code.
- **A diff check against the file before the edit** (Verus skill of skills-sdlc): `--no-cheating` misses a new axiom, a changed contract or deleted code, and a comparison with the frozen file finds them. This is a cheap gate for the auto-active family, beside the hash of the frozen statements.
- **Counterexamples replayed against the real code** (formal-verify-skill): a counterexample of the model is a bug only if the code fails too; otherwise the model is wrong. This tests the link in PROVEN ON LINKED MODEL.
- **Proofs marked stale when the code or the rules change** (formal-verify-skill), which matches revoke on regression.
- **A self-test of the gates with negative controls** (formal-verify-skill): a vacuous, an unsatisfiable and a broken spec go through the gates, and each must fail.
- **A limit on repair attempts, then a failure report** (generate-verified): after the limit, the green agent stops and the orchestrator repairs the plan.

### Rejected ideas for the package

| Idea | Taken by | Why not here | Instead | When it would be right |
| --- | --- | --- | --- | --- |
| Skills alone enforce the workflow | Superpowers | An instruction can be skipped; the README calls its workflows mandatory, but nothing outside the agent checks them | Skills guide; hooks guard the agent; CI gates decide | A team that reviews every change by hand anyway |
| Branch coverage as the merge evidence | sdd-superpowers (90%) | Coverage shows that code ran, not that a check would fail on wrong code | Mutants and guarantee levels; coverage stays as a cheap floor | A codebase with no proofs and no mutation testing yet |
| A review agent as the final check | Superpowers, sdd-superpowers, cc-sdd | A model's review is evidence, not a decision (see Rejected ideas) | Review agents send findings; gates decide | Qualities that no program can check |
| Many agents in swarms with consensus | Ruflo | More agents add more surface and more messages; consensus among models does not make a claim true | A few positions with fixed paths and metrics; a solver schedules the work | Exploration without frozen statements |
| Routing and memory that learn from use | Ruflo | Behavior that changes by itself cannot be reproduced or audited | Prompts change only through a proposal, tested on recorded tasks | For agents that do not touch the trust root, with each change it learns recorded as an event. Never for the agents that touch the trust root |
| One install that holds everything, the scheduler included | Ruflo, most workflow plugins | The plan and the gates must run without the agent host, in CI and at night | Plugin, driver, configuration and template, versioned apart | A single developer's prototype |
| Write the prover skills again | — | The Lean packs and the Verus skill of skills-sdlc already hold the craft, and they are tested | Depend on a skills pack for the verifier; add the method on top | When no pack fits, as for Dafny today: its packs check a model or write one implementation, and none bans proof shortcuts |

The facts in this section come from each project's own README or skill page, read on 15 December 2026. Star counts and vendor benchmarks were not checked, and sdd-superpowers is no longer listed in Anthropic's plugin directory. The Verus and Dafny packs are young: KVerus has 34 stars, the others have a few or none, and the Verus skill of skills-sdlc is in a repository whose installer skips it.

### Spec and verification tools

Three young tools work on the same problem from other sides. None of them runs a development process, so each is a candidate part, not a competitor.

| Tool | What it is | Checked by | Use in this method |
| --- | --- | --- | --- |
| [AEL](https://ael.sh/) (0xff-ai, Apache-2.0, 0.x, first release 10 December 2026) | A typed spec of a repository's intent, architecture, behavior and decisions in `.ael/`, bound to code by globs, symbols and tests | Tree-sitter syntax trees against the spec, "with zero LLM calls". A committed spec is read-only: an edit makes `ael check` exit 3. The README says that local acceptance is "self-declared" and that "real enforcement happens in review" | A candidate gate for architecture as code in languages that have no import-contract tool, and `ael contract <file>` as the context an agent reads before an edit. It does not run tests or prove anything, and an edit of a function body passes unless a label or a test covers it |
| [Bend 2](https://bend-lang.com/) (Victor Taelin and team, Apache-2.0, "Bend is young") | A pure, affine, dependently typed language whose type checker is its proof checker, with a parallel runtime for CPU and GPU | Humans write the laws in `LAWS.bend`; the agent writes the proofs in `PROOF.bend`, and `bend PROOF.bend` fails until every law holds. `--verdict` checks again with a small kernel formalized in Lean | The split of laws and proofs is the split of frozen statements and implementation, and its gate is a single command. It is not a default verifier: the parser and the translation into the kernel are not proved, the compiler is "99% AI-written and not yet fully audited", the backends can differ from the proved semantics, and nothing about floating point can be proved. A claim on Bend code is at most PROVEN ON CODE, compiler-trusted, given those conditions |
| [Aristo](https://aretta.ai/) (Aretta, MIT, alpha) | A Rust SDK of one-line claims above each function, with a CLI and agent skills | The SDK hashes each function body with its claim and marks the claim stale when the body changes. The free "neural" mode is an LLM critic. Formal proofs ("full") run on Aretta's hosted backend, for design partners only | Take the drift check: a claim whose code changed is stale until it is checked again, as a link is in PROVEN ON LINKED MODEL. Do not take the neural mode as a gate: it is an LLM judge (see Rejected ideas). The open part has no formal verifier |

What the method takes from them:

- A spec that agents cannot edit unseen, with the guard in CI and code owners, not in a local hook (AEL). This matches the rule that hooks guard the agent and CI decides.
- "`LAWS.bend` is `AGENTS.md` backed by proof" (Bend). Where a rule of the agent files can be stated as a law, check it as a law instead of asking the agent to follow it.
- A hash of the code with each claim, so a claim goes stale the moment its code changes (Aristo). Add it to the traceability matrix: each row holds the hash of the code that its evidence covers.

The facts in this table come from each project's own site, README and guide, read on 15 December 2026. The tools were not run. The Bend papers and Aretta's case studies were not checked: the one case study that was read compares 2 implementations of 1 spec with 1 injected fault.

## Talking to the humans

Human attention is the scarcest resource of the method, so every message to a human is built to be read fast and answered once. Only the orchestrator sends messages to humans, and the reporter builds them.

### Reports for the auditor

Show the auditor what a change does in the richest form the change allows. Pick the first form that fits:

| Change | Form | What it holds |
| --- | --- | --- |
| A feature a person can see or use | A video or a live simulation | A recording of the feature in use (a Playwright run, a screen capture, before and after), with a caption for each step. The auditor judges the behavior without reading code |
| Behavior with no screen (a library, a computation) | A written report with pictures | Text 80% of the way to ASD-STE100, a diagram of the flow, a table of inputs and outputs from the golden cases, charts of behavior over a range of inputs |
| A mathematical statement | A statement card | The statement with its source citation beside it, one plain sentence that reads it, one example, and one killed mutant that it rejects |

Rules for every report:

- Start with the decision the auditor must make, then give the evidence.
- Name the strength of each claim: proved, tested or assumed. Never present a tested result as proved.
- Build the report from evidence (recordings, gate output, golden cases), never from an agent's account of its own work.
- Make a statement card precise and quick to scan: hypotheses first, each with a name, then the claim in at most three lines, one symbol per concept, and a short glossary of the symbols.
- End with the possible answers: approve, reject with a reason, or ask a question.

**Measure the review.** The human gate is the only gate with no measure of its own quality, and an overloaded reviewer approves without reading. Measure it like the other gates.

- Record the time each review takes and the attention budget per gate: the human minutes a week each gate costs.
- Now and then, put a change with a known fault into the review queue through a separate test channel, marked in the plan store but not in the report. Record whether the reviewer catches it. A falling catch rate means the reports or the load must change.
- Never merge a seeded change. The channel ends before the merge step.

### Questions for the owner

When an agent needs a fact or a decision that only a human has, it reports a need-info event. The orchestrator collects these events, removes duplicates and sends them as one questionnaire: an artifact the owner can go through in a few minutes. The answers return as events, and the orchestrator repairs the plan with them.

- Order the questions by the work they block: a question on the critical path comes first.
- Write each question in plain language (80% of the way to ASD-STE100), and say what it blocks and what each answer changes.
- Show each option, with a mockup or a small simulation where the options look or behave differently.
- Preselect a default answer with its reason, so the owner can accept every default in one click.
- Offer the alternatives, plus an open text field for feedback on every question.
- Continue on the default while the owner answers when the chance of a different answer times the cost of rework is less than the cost of waiting. Otherwise block only the affected nodes and keep the rest of the plan running.

Four more rules keep questions cheap and safe:

- **Check the value first.** Ask only when the answer changes the plan by more than the owner's time costs. Otherwise take the default and record it.
- **Ask at most seven questions at a time.** Put the rest in the next questionnaire, ordered by the work they block.
- **Always wait on irreversible steps.** A default never applies to a step that cannot be undone: a deletion, a release, a migration, a message to a third party, a spend. Those nodes block until the owner answers.
- **Echo the answer back.** Restate each answer in plain words, with what will change, so a wrong click shows before the work starts.

**A refused action becomes a question.** Permissions default to deny. When an agent needs an action that its position does not allow, the driver records it as a pending decision and adds it to the next questionnaire, with the reason and the default answer. The agent goes on with other work. Datadog's Temper handles denials this way.

### Estimates and blockers

A report that asks for one decision starts with that decision. A status report starts with the blockers, then gives the finish dates. A blocked node costs time that nobody sees unless a report names it.

Report each blocker in one row:

| Field | Content |
| --- | --- |
| What is blocked | The node, and the nodes after it that wait on it |
| Why | A question to the owner, a gate that failed after its retries, an unfinished dependency, or a deferral |
| Who can unblock it | A named person or position, and their next working window |
| Since when | The time that the node became Blocked |
| Cost | The delay of the finish date for each day that the node stays blocked, from the schedule |

Order the blockers by cost. A blocker on the critical path comes first, because each day it waits moves the finish date by a day.

Give each estimate as a range. Agent durations are guesses with long tails, so one date is a false promise.

- Take each duration from the logs of earlier operations of the same position and size. Mark a duration with no history as assumed.
- Run the schedule many times with durations drawn from those logs, and report the 50th and 90th percentile of the finish date for each unit and for the project.
- Never use an agent's own estimate of its time. It is not calibrated, as its confidence is not.
- When the 90th percentile moves by more than the limit in `pdd.toml`, the orchestrator sends a short notice with the event that moved it.
- Record each estimate and its outcome, and report the share of finishes inside the 90th percentile. An estimate that misses often needs better logs, not a wider range.

## The evidence-only feedback channel

Allow messages back up the pipeline, routed through the orchestrator, but only ones a machine can check; never accept a prose argument. Without a back channel the pipeline stalls the first time a statement is wrong. With an unrestricted one, a persuasive request to relax a statement is exactly how an implementer cheats.

| Message | Evidence it must carry | Receiver re-checks by |
| --- | --- | --- |
| Statement T is false | Input X where T fails | Running the check on X with `decide` or `#eval` |
| Statements T1 and T2 contradict | A proof of `False` from both | Building the proof |
| Statement T is false of the spec layer | Counterexample against the spec | Running it against the spec |
| Restate T as T′ | A proof that T′ implies T (or T′ ↔ T) | Building the proof; the implementer then proves T′, and T stays frozen |
| Source is ambiguous at section S | Two readings and an input where they differ | The product owner decides; the decision is recorded with a citation |

Everything else ("T is too strict", "T is hard to prove", "T should allow rounding differences") is rejected without reading. A statement that is hard to prove stays; the implementer asks for proof help, or restates it as an equal or stronger form with a proof, never as a weaker goal.

### The review loop

The reviewer reads each pull request with fresh context and reports findings. A finding is evidence, not a decision, so every finding gets one disposition, and each disposition starts its own path. The implementer proposes the disposition with its evidence, the driver checks the evidence form, and the orchestrator routes it. A contested disposition goes to the owner. An operation leaves Gating only when every finding has a disposition.

| Disposition | What it means | Evidence it needs | What happens next |
| --- | --- | --- | --- |
| Accepted | The reviewer found a real fault that the statements allowed | An input where the code is wrong, or the clause of the source that the code breaks | The whole loop, not a patch: a statement that excludes the fault, a mutant round, a provisional freeze, the implementation and its proof. The statement joins the next batch for the auditor. The escape also gets a guard, as in self-healing guards |
| Rejected | The reviewer misread the spec or the statements | The spec clause or the statement that allows the behavior | Make the spec harder to misread at that place: a clearer comment, a known-good example or a golden case that shows the behavior. If no clause covers the behavior, the finding is not a rejection: the spec is silent, and the owner gets a question |
| Deferred | The finding is valid, but its fix waits | A reason, a due date, and the nodes it waits on, if any | A node in the plan DAG, not a line in a list (below) |

Guard the deferrals, because a deferral costs nothing today and a backlog of them hides real faults.

- A deferral is a node of the DAG with edges to what it waits on: an unfinished dependency, a unit that is not frozen yet, an answer from the owner. When those nodes finish, the scheduler puts the deferral in the ready set by itself.
- A gate rejects a deferral with no due date. The due date is at most the limit that `pdd.toml` sets.
- When the due date passes, the deferral blocks the next merge of its area until it is fixed, or until the owner sets a new date.
- A second deferral of the same finding needs the owner's approval.
- `pdd.toml` caps the open deferrals of each area. Above the cap, a new deferral needs the owner's approval, and the plan gives fixes a higher priority.

Measure the loop. Track the share of findings per disposition and per spec area. Many rejections in one area show a spec that is hard to read, not a careless reviewer. Many accepted findings show statements that allow too much, so the red team searches there next.

## Mechanical gates

Isolation stops agents from coordinating; gates stop any single agent from fooling the build. Run each one in CI at the time that the table "When each check runs" gives, and treat the implementer's output as possibly malicious, which is how the [Lean reference](https://lean-lang.org/doc/reference/4.29.0/ValidatingProofs/) classifies un-reviewed AI-generated proofs.

| Gate | Catches | How |
| --- | --- | --- |
| Clean build | Missing proofs, tactic errors | `lake build` with warnings as errors, so any `sorry` fails |
| Axiom audit | Hidden `sorry`, custom axioms, compiler trust | `#print axioms` on every theorem must list only `propext`, `Classical.choice`, `Quot.sound`. Decide up front whether `native_decide` is allowed; it adds a compiler-trust axiom |
| Banned constructs | Escape hatches in implementation files | Reject `sorry`, `axiom`, `unsafe`, `implemented_by`, `@[extern]`, `set_option debug.*`, and new `macro`, `syntax` or `elab` |
| Trusted annotations (auto-active) | Unproved assumptions inside verified code; proofs that pass only by timing | Allow-list every `#[verifier::external_body]`, `assume`, `admit` and Dafny `{:axiom}`; pin the solver version and resource limit (`rlimit`) |
| Frozen statements | Implementer editing or weakening a goal | File ownership on the statements directory, plus a hash of each statement checked in CI |
| Source coverage | A rule of the source that the spec omits | Every normative statement has a disposition, and the two independent extractions agree |
| Separate red and green builds | A stub that hides in the environment of a final proof | Build the red stage, where stubs are allowed, apart from the green stage. Run the axiom audit over every transitive dependency of each final theorem, not only over its own file |
| Statement comparison | Redefined notation or tactics that change what a statement means | [Comparator](https://github.com/leanprover/comparator): the statements file is the challenge, the implementation is the solution. It checks the same elaborated statement and only permitted axioms, in a sandbox |
| Independent kernel | Bugs in Lean's own kernel | Replay the environment through a second checker (Comparator supports external kernels such as nanoda) |
| Oracles | Statements that are proved but wrong | Next section |

Comparator's README states it has not been independently tested yet, so keep the cheaper gates as well rather than relying on it alone. All of these check that the proof matches the statement. None of them checks that the statement matches the source.

**Budget the trusted base.** Keep one file that lists everything trusted without proof: each axiom, `external_body`, `assume`, foreign-function boundary, unverified glue module, and the version of each verifier and kernel. A gate fails when the code holds a trusted item that the file does not list. The list grows only with a human signature, and every auditor report shows how it changed. The trusted base then grows in view, one signed line at a time.

**Count type escape hatches too.** A cast, `unsafe`, `Any`, `Obj.magic` or an ignore of the type checker removes a guarantee of the type system, as `assume` removes one of a proof. Put each one on the trusted-base list with its reason. Jane Street tracks such escape hatches and bans them in most code.

**Revoke on regression.** An archived mutant that was killed must never become a survivor in silence. When a statement, the spec or a dependency changes, replay the whole archive. If an archived mutant survives, the guarantee level of each claim that it attacks drops at once, and the next report names the claim and the mutant.

**Freeze in a form the agent cannot change by accident.** Store the frozen statements in a structured file, where the green team may change only a status field. A gate compares the file with its frozen copy and rejects any other difference: a new axiom, a changed contract or spec body, a deleted case. Anthropic chose JSON for its feature list because the model rewrites it less than Markdown; the Verus skill of skills-sdlc checks the same differences that `--no-cheating` misses.

**When each check runs.**

| Check | When |
| --- | --- |
| Build, axiom audit, banned constructs, frozen statements, trusted-base list | Every commit |
| Golden cases, archived mutants, oracle comparison, the link of each model | Every commit that touches the covered code |
| Source coverage, checks before the freeze, mechanical mutation, property falsification | Every change of the spec or the statements |
| AI mutants, omission search | Every release candidate |
| Higher-order mutants, theorem ablation | At night, within the knapsack budget, and before each release |
| Artifact provenance, independent rebuild | Every release |
| Negative controls of the gates | Every change of a gate |

**Run the cheap gates first.** Order the gates of each kind by cost: format, parse, build, the fast tests, then proofs and mutants. A cheap gate rejects most bad candidates before an expensive one runs, as in Google's migration pipeline.

**Test the gates themselves.** Keep a set of negative controls: a vacuous spec, an unsatisfiable spec, a spec with a broken statement, a change that edits a frozen statement, and a proof that uses a banned shortcut. Run them through the gates on every change of the gates, and require each one to be rejected. A gate that accepts a negative control is broken, whatever it says about real work.

## External oracles

Proofs and mutants only relate statements to code; something outside the formal system has to relate statements to reality. Use every oracle the project offers, and make them gates, not reports.

- **Golden cases.** Worked examples with expected outputs taken from the source itself, each citing where it came from. Rule: an expected value changes only with a new citation, never because the code disagrees. Generate them as compile-time checks (`#guard`) so a regression fails the build.
- **Reference implementation.** When porting or replacing a system, the old one is a free oracle. Run both on random valid inputs and treat every disagreement as one of three findings: a bug in the old code, a bug in the new code, or an ambiguity in the source. All three are worth recording. This only works if the new side was written without reading the old code.
- **Validators the domain already has.** Schemas, conformance suites, official checkers. If the outside world will validate your output, validate it first.
- **Human audit of statements.** The one step no machine can do: reading each statement next to its cited source and confirming it says the same thing. Statements are short and need no proof-reading, so this is cheap. Reject any statement whose only justification is that it kills a mutant.

## Mutants and kill statements

Mix cheap mechanical mutants with AI mutants, and judge kill statements by generality, not by whether they kill.

**Mechanical mutants** come from fixed operators applied to the spec layer. They cost almost nothing, depend on no model, and cover most real bugs:

- comparison flips: `<` and `≤`, `>` and `≥`
- off-by-one on every threshold and index
- a dropped clamp (`max 0 x` becomes `x`), a dropped cap
- swapped arguments or swapped cases of an enum
- the wrong constant from a neighboring configuration (last year's, another region's)
- a missing term in a sum, a wrong operator in a formula

**AI mutants** target meaning: rules applied in the wrong order, the wrong input used for a rule, a carried-over value read from the wrong period. Use a different model, or at least a different prompt family, from the theorem role, because copies of the same model share blind spots.

**Refuting mutants automatically.** Run a property tester (Lean's Plausible) against each statement with the mutant substituted. Most kills come from this search and cost seconds. Only mutants it cannot refute need a human or agent to try a proof.

**Kill statements that overfit.** The cheapest kill is a point check (`f 50000 = 6617`) or something close to `f ≠ mutant7`. It kills the mutant and adds nothing general. Require each new statement to cite a rule in the source, and accept point values only when the source itself gives that worked example.

**Archive killed mutants.** They become a regression suite: every future statement change must still kill all of them.

**Classify every mutant that the tests do not kill.** A mutation score can rise for the wrong reason, because an agent can call a hard mutant equivalent. The distinguishing input and the classes below close that gap. Each surviving mutant gets one class:

| Class | Meaning | Action |
| --- | --- | --- |
| Killed by types | The mutant does not compile | Listed apart as rejected by types, and left out of the kill rate; the type system is the evidence |
| Proven equivalent | A machine-checked proof that it behaves as the spec does | Not a mutant; archive the proof |
| Bounded equivalent | An exhaustive check finds no difference up to a stated bound | Not counted as a mutant; the report states the bound |
| Unresolved | No distinguishing input and no proof of equivalence within the budget | Left out of the kill rate, but counted in the report with the search effort spent. A distinguishing input found later makes it a mutant |
| Missed by the checks | The mutant compiles, differs, and no check fails | A gap: add a kill statement or a property |
| Outside the spec | The mutant changes behavior that the spec leaves free | Ask the owner whether the spec is too weak |

**Record where each kill happened.** A kill is not only yes or no. For each mutant, record the counterexample and its region: a boundary, an exception, or the general region of the inputs. Score severity only where the domain defines it. Do not report the share of inputs where a mutant differs unless the sampling distribution is justified: a count of random counterexamples is not a probability. Record also what killed it: the type system, a statement of the spec, or an operational or integration check. These are different kinds of evidence, and the report counts them apart.

**Higher-order mutants.** Some faults appear only when two plausible mistakes meet: a wrong rounding and a wrong threshold, a wrong default and a missing exception. Generate second-order mutants from pairs that touch the same rule or the same data, chosen by risk. The full set of pairs is too large, so the night's knapsack picks the pairs that it can afford.

**Interaction mutants.** A higher-order mutant puts in several faults. An interaction mutant changes how correct parts connect, and each part stays correct: dependent operations in another order, a consumer wired to the wrong valid producer, stale but valid state, a transformation applied twice, a reconciliation step removed, the precedence between two conflicting rules changed, or a failure between two operations that the code assumes to be atomic. Kill them with interaction properties that the source justifies, such as confluence, commutativity, idempotence, precedence, conservation across a boundary and ordering. Some systems break these properties on purpose, so each one needs its citation.

**Theorem ablation.** Remove one statement, rerun the mutants, and record which mutants survive only without it: the mutants that it kills uniquely. A statement with no unique kills may be redundant, or may guard against a fault that no mutant models yet. Flag it for review; never delete it on this evidence alone. Ablation needs one mutant run per statement, so it runs at night, and it is a diagnostic, not a gate.

**Falsify every property.** A mutant shows that the tests catch a fault. The reverse check shows that a property can fail at all: inject a fault that breaks the property, and require the check to fail. A property that no injected fault breaks is a finding for the spec owner: the property is too weak, or the fault model lacks the fault. Antithesis falsified 11 of 13 safety properties of rqlite this way, and the 2 others pointed to missing disk faults.

**Write semantic mutants.** Syntactic mutants mostly crash the program, and a crash tests little. Ask for faults that work most of the time and fail at an edge: a race, an off-by-one at a boundary, a dropped case. Start each AI mutant from a stated concern, such as a past bug, a rule of the source or a regulation, as Meta's ACH does.

**Filter equivalent mutants before a human sees one.** A candidate with no distinguishing input leaves the mutant population before anyone sees it, so no model judges equivalence. It stays in the report: unresolved candidates are counted with the search spent on them, because a failed search does not show equivalence, and dropping hard candidates in silence makes the kill rate look stronger than it is. To save runs, first remove mutants that are identical after formatting and without comments. A model can rank the rest by how likely they are to differ, as Meta's filter does (precision 0.95, recall 0.96), but it only orders the work and never discards a mutant. Humans review the kill statements, not the mutants.

**Steer the red team.** Score its search by the coverage it reaches, as Ephyra does. When its kill rate falls, change its search direction (another module, another kind of input, another fault class) and record the change in the receipts. Turso saw agents go in circles after about a day without such a change.

**Attach a minimal reproducer to every finding.** Shrink each failure to the smallest input that still fails, and replay it deterministically. A finding without a reproducer does not enter the evidence channel.

## The engineering standard

Proofs make the verified core correct; they do not make the project well built. Adopt the standard that ebaml and modern-py enforce, in whatever language the project uses. Its one principle: a tool enforces each rule, each rule carries its reason, and each exception carries a written reason next to it.

| Practice | Rule | Guard, in any language | In ebaml and modern-py |
| --- | --- | --- | --- |
| Strict linting | Turn every rule on; treat warnings as errors | The strictest linter set of each language, before commit and in CI | ruff with all rules, clippy pedantic, Mathlib linters |
| Strict types | Strict static types, plus run-time checks where data enters | A strict type checker; a run-time type checker at the boundaries | pyrefly strict, beartype |
| Architecture as code | Layers import only downward; each module has one owner; the test tree mirrors the source tree | Import contracts and a layout check | import-linter, layout check |
| Design rules as code | A design smell that recurs becomes a pattern rule | A pattern matcher, with a test for each rule | semgrep rules for SOLID, type branches, loops |
| Small units | Limits on files, functions, classes, commits and PRs | A size check; commit-message and commit-size hooks | size check, commit check |
| Honest workarounds | Each ignore, skip or exclusion has a reason; a cause that repeats three times is fixed once | An ignore checker, a repeat counter, exemptions that expire with their cause | ignore and repeat checks |
| Reuse before create | Search before you add a shared contract, and register each one | A registry check, an overlap check, a clone detector | abstraction registry, jscpd |
| Chosen libraries | One library per need; the replaced ones are banned | A banned-import list whose message gives the reason | ruff banned-api |
| Supply chain | Locked dependencies, a cooldown on new releases, pinned toolchains | Lockfile check, CVE scan, secret scan | uv cooldown, trivy, toolchain pins |
| History | Atomic conventional commits, one topic per PR, a changelog fragment per user-visible change, releases from CI only | Commit hooks, PR checks, a release workflow | commitizen, scriv, release workflow |
| Docs as code | Every example runs; the site passes accessibility and link checks; prose follows a writing standard and describes the current state | Doc tests, site checks | Sybil, axe, Lighthouse, ASD-STE100 |
| One name per thing | A rename reaches every use, prompts and outputs included; no aliases | Key-contract tests, API snapshots | fact-key tests, public API snapshot |
| Honest claims | Text claims no more than the facts show; a strong word needs a proof | Contract tests on prompts and result types | semantic contracts |
| One standard everywhere | Projects take the standard from a template and pull its updates | A template with an update command and a CI matrix that renders each option | Copier, `copier update` |

Agent rule files state each rule with its reason, but a rule with no guard is a wish: pair each rule with the tool that fails when the rule is broken.

## The testing pyramid

A proof replaces the tests that check a proved claim on samples. It never replaces the tests of what the statements do not cover. Keep every level of the pyramid, and let proofs thin the levels they reach.

| Level | Question | Faked | Guards | A proof replaces | Stays a test |
| --- | --- | --- | --- | --- | --- |
| Static | Is the code well formed, typed and layered? | Nothing | Linters, types, import contracts, pattern rules | Some type checks, through refinement types and verified contracts | Everything else; it runs in seconds |
| Unit | Does one module do its job? | Its neighbours | 100% branch coverage, mutation testing | Example tests of a proved postcondition | Golden cases from the source, one sample test per proved contract, all code outside the verified core |
| Property | Does a law hold over many inputs? | Nothing | A shrinking property tester | A proved property | Unproved properties; the fast refuter of mutants |
| Integration | Do the parts work together, end to end? | Only the outside world, as a local server | No fakes of internal parts; a test per failure mode of a dependency | Composition of verified parts, where contracts compose | Glue, configuration, serialization, the real runtime |
| Contract | Does the code agree with what it does not own: generated code, a protocol, the packaging? | Nothing, or a local server | Each test reads the other side from its source of truth | Nothing: the other side is outside the formal system | All of it |
| API | Do public names, signatures and errors keep their promises? | Nothing | A snapshot of the public surface; a breaking-change check | Nothing | All of it |
| System | Does the built artifact install and run? Can every reader use the docs? | Nothing | A clean-install smoke test; site checks for accessibility and links | Nothing | All of it |
| Docs | Does each example in the docs run? | Outside services | Doc tests | Nothing | All of it |
| Live and benchmark | Does it work, and how well, with real providers and real data? | Nothing | Scheduled runs with accuracy and performance budgets | Nothing | All of it |

- Run mutation testing over the pyramid, and use the verifier as a test command for verified modules: a mutant that breaks a proof is killed. A proof then counts toward the mutation score in place of a pile of examples.
- Keep one sample test per proved contract anyway. It costs little, documents the contract, and catches a change in the trusted base or the build that the proof cannot see.
- Gate the unit suite at 100% coverage, and run the other suites without coverage, so a slow end-to-end test cannot stand in for a missing unit test.
- Pick the level by the question the test answers, and give each test one reason to fail.

## Self-healing guards

Every mistake that gets past the guards becomes a new guard, the earliest one that catches it for certain, so no agent makes it twice. Agents repeat mistakes across sessions because nothing remembers them; a guard is that memory.

1. Find the escape: a review comment, an auditor rejection, a failing live run, a surviving mutant, a gate an agent tried to bypass.
2. Pick the guard that catches it soonest after the edit and for certain (table below): a mechanical guard before an instruction, and a type or a statement, which rules the mistake out, before a test, which samples it.
3. Write the guard, and watch it fail on the old code.
4. Fix the code, and watch the guard pass.
5. Write the guard's message for an agent: the rule, its reason and the fix, so the next agent can correct itself from the message alone.
6. Log the escape. A guard that fires often points to a design to change, not to another rule.

| Level | Guard | Catches |
| --- | --- | --- |
| Edit time | A hook that runs the fast checks on each edited file | Any guard below, seconds after the edit |
| Agent instructions | A rule file with its reason, always paired with a mechanical guard | Judgment that no tool can check |
| Pattern | A pattern rule with one matching and one non-matching example | A code shape that is wrong wherever it appears |
| Architecture | An import or layout contract | A wrong dependency or a misplaced file |
| Types | A stricter type or a new named type | A value of the wrong kind |
| Unit or property | A test that fails on the old code | Wrong behavior for some input |
| Integration or contract | A test across the boundary | Parts that disagree |
| Proof | A new statement, or an archived mutant | A wrong implementation that the statements allowed |
| Prompt | An offline test with a scripted model | A model answer that claims too much or breaks the format |
| Process | A commit hook, a CI check, a branch ruleset | A skipped step: no changelog fragment, an ignore with no reason, a bypassed hook |

- Test each guard: a pattern rule ships with its examples, and a test is shown to fail on the bad code.
- Make exemptions expire: an exemption fails its check once its cause is gone, so the list shrinks by itself.
- Never weaken a guard to pass it. Fix the code, or ask the human.
- Schedule the guard like other work: each escape adds a "write guard" operation to the DAG, ahead of the fix that depends on it.

**Put the fix in the message.** Each guard that fails says what to do next, not only what is wrong: the rule, the reason, and the change that satisfies it. The message goes straight into the context of the agent. OpenAI writes its custom lint messages this way.

**Retire guards that stop helping.** Guards pile up, slow every change and teach people to bypass them. Treat them as code with a cost.

- Each guard must fail on the code that caused it. Prove this once when you add it.
- Track each guard's run time, its true finds and its false alarms. A guard with many false alarms gets a fix or a removal, not an exception.
- Give each exception to a guard an expiry date. A gate fails when an expired exception stays.

**Ablate the method itself.** "Every component in a harness encodes an assumption about what the model can't do on its own" (Anthropic). Record that assumption next to each part of the method: each position, each check, each retry limit. When a new model arrives, remove one part at a time on a pilot project and compare the escaped defects. Propose to drop a part that is no longer load-bearing; the owner decides. Nothing drops a part on its own. Never drop a gate that guards a guarantee level only because a model looks better.

## What lives outside the verified core

Keep every decision inside the verified core and let everything else call the core. The rule of thumb: if it decides a value, it is proved; if it only moves bytes, it can live outside and be tested.

*Diagram: Every decision is proved in verified core; outside code only moves bytes (inside and outside the verified core · one boundary)*

- **Inside the core:** calculation, validation rules, step ordering, rounding, lookup tables, configuration constants. Keep these functions pure (`Input → Output`); a lint banning `IO`, `unsafe`, `@[extern]` and `implemented_by` in this code turns "no side effects" into a compile-time guarantee.
- **Outside the core:** user interfaces, files and storage, network, output formats, integrations with other systems. These are tested, not proved.
- **One narrow boundary:** outside code calls the core through one API: the compiled Lean executable with serialized input and output, or a plain library call when the verifier checks the production language itself (Verus, Dafny, Nagini). Nothing outside re-implements a rule, however small.
- **Types are defined in the core.** Input decoding and validation happen inside, since range and enum checks are part of the spec. If outside code needs the types, generate a schema from the core rather than redeclaring them.

Watch for logic disguised as plumbing: validation rule sets, step ordering, rounding, formatting rules the source specifies. These belong in the core and are often the best proof targets. Conversely, output whose correctness an external validator already checks can stay outside.

## Assumptions and runtime monitors

Every hypothesis of a theorem is an assumption about the world, and production can break it. Give each hypothesis a home, and list the homes in the traceability matrix.

| Home | When | Example |
| --- | --- | --- |
| Checked guard at the boundary | The code can check the hypothesis cheaply when the input arrives | A length, a bound or an order, checked by a verified guard that returns an error |
| Runtime monitor | The hypothesis concerns the environment or a sequence of events | Events arrive in the order the state machine allows; a clock never runs backwards |
| Written assumption | Nothing can check it | The hardware is correct; the database honours its isolation level |

Build the runtime monitors from the same spec as the proofs. Each violation names the spec clause it breaks. A violation then enters the loop as a new failing case: the spec, the hypothesis or the boundary was wrong, and the fix gets a guard like any other escaped mistake. A guarantee that relies on a monitor keeps its level, and its conditions name that hypothesis as enforced or detected until it is proved. A claim that only the monitor enforces is MONITORED ON CODE.

**Check every boundary.** A perfect core is still wrong when a decoder gives it the wrong values or an encoder writes the wrong result. Give each change of representation (wire format to core types, core result to storage or UI) a check, chosen by the ladder of evidence:

- A round-trip property: decoding an encoded value gives the value back.
- A verified guard: the decoder accepts exactly the inputs that the core's hypotheses allow.
- A refinement proof: where the stakes justify it, prove that each accepted input maps to the core value that it denotes.

## Choosing what to prove

Every claim aims at PROVEN ON CODE, and goes down the ladder only as the ladder of evidence says. This section sets the order of the work, not the target: when the plan cannot reach every claim at once, prove in this order.

1. **Engines and orchestration first:** schedulers, graph executors, planners, state transitions. A bug there corrupts every result, and properties (each step runs exactly once, order respects dependencies) are crisp.
2. **Central computations next:** the few functions every output flows through.
3. **Interactions between units:** carried-over values, reconciliations, places where two rules read each other's results.
4. **Simple one-line rules last:** the spec layer often proves them on the code at little cost (`impl x = spec x`), and golden cases check the spec against the source.

Prefer representations that keep proofs automatic. Use integers in the smallest unit (cents, basis points, milliseconds), not floating point where the domain allows it, because proofs about floating point need special libraries and far more effort. Where the domain needs floating point, make the error bound part of the claim. Piecewise-linear integer logic is decided by `omega` and `decide` without manual proof, and much business logic is exactly that. The SMT solvers behind Verus and Dafny decide the same fragment automatically; keep nonlinear arithmetic in small separate lemmas, because that is where they time out. Avoid heavy libraries in the core unless a proof needs them; build speed matters with agents in the loop.

## What this does not guarantee

The method proves the code matches the statements and makes the statements hard to satisfy wrongly; it cannot prove the statements mean what the source means.

- **Shared misreadings.** If every agent and the auditor misread the same sentence of the source, everything goes green. Model diversity and the reference implementation reduce this; nothing removes it.
- **The source itself.** Ambiguous or wrong sources produce faithfully formalized ambiguity. Record each interpretation decision with its citation.
- **Code outside the core.** It is only tested. Keep it thin, so as little as possible sits beyond the proofs.
- **The trusted base.** The prover's kernel, the SMT solver of an auto-active verifier, any translator or extractor (Aeneas, Charon), the compiler that turns the core into native code, the runtime, and any `native_decide` use. An independent kernel narrows the first, and a differential test checks each translator; the rest are accepted risks.
- **Mutant coverage.** Zero survivors means zero survivors among the mutants tried. Track which operators and prompts were used so gaps are visible.

## How this compares with other methods

The other methods for agentic development check correctness with tests, with scenarios judged by an LLM, or with human review. This method checks the core with machine-checked proofs and attacks the checks with mutants. Most of its other parts (specs first, holdouts, gates, parallel agents) have close equivalents elsewhere.

| Method | Spec written by | Correctness checked by | Orchestration | Human gate | Stated weakness |
| --- | --- | --- | --- | --- | --- |
| [Kiro](https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html) (spec-driven IDE) | Developer, with AI drafts: requirements with GIVEN/WHEN/THEN criteria, design, tasks | Human review of each artifact and each task's change | One task at a time | Each phase and each task | Turned a small bug into 4 user stories with 16 acceptance criteria |
| [Spec Kit](https://github.github.io/spec-kit/) | Developer, with AI drafts; a "constitution" holds principles for every change | Checklists that the AI interprets, with "no 100% guarantee" | Specify, plan, tasks, implement, converge; works with many coding agents | Review of the Markdown artifacts | Overkill for small features; agents ignored instructions ([Böckeler](https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html)) |
| [Tessl](https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html) (spec as source) | Developer edits only the spec; code is generated and marked do-not-edit | Tests and regeneration | One spec per file | Spec review | The same spec gave different code on regeneration |
| [BMAD-METHOD](https://github.com/bmad-code-org/BMAD-METHOD) | Analysis, product, UX and architecture agents | Agent review, a test architect, release gates | A coordinator agent; a fast lane for small changes; a deterministic loop for unattended epics | Owner reviews plans and releases | None stated |
| [StrongDM software factory](https://factory.strongdm.ai/) (dark factory) | Humans write specs and end-to-end scenarios | Scenarios stored outside the codebase as holdouts, judged by an LLM as "satisfaction"; behavioral clones of third-party services | Not described | None on code: "Code must not be reviewed by humans" | Not stated; relies on an LLM judge |
| Light factories such as Stripe Minions ([Augment summary](https://www.augmentcode.com/guides/what-is-a-software-factory)) | Engineers, through a task in chat | CI, then human pull request review | Many agents in isolated environments | Every merge | Review load grows with output |
| [Vericoding](https://arxiv.org/abs/2509.22908) (research) | Formal specification, no natural language | A formal verifier | Single model per task | Spec authoring | Success with off-the-shelf models: Dafny 82%, Verus 44%, Lean 27% |
| This method | Spec author with an echo back to the owner; frozen after eight checks | Proofs on the code or on a linked model, mutants, holdouts, mechanical gates | A DAG scheduled as a job shop; a checked orchestrator | Spec freeze, the trusted base, and the auditor report (not the code) | Proof cost; spec errors that the eight checks miss |

Verification is the binding constraint of every factory ([Augment](https://www.augmentcode.com/guides/what-is-a-software-factory)). Field evidence is mixed: a METR randomized trial found experienced developers 19% slower with AI, and DORA 2025 found that AI amplifies a team's existing strengths and weaknesses (both as cited by Augment). This method bets that cheaper, stronger checks are the strength to amplify.

## Lessons from teams that ship with agents

Methods and plugins are proposals. The reports below come from teams that ran agents on real code, at scale, and wrote down what broke. Each row gives what the team found and what this method takes from it.

| Team and report | What they found | What this method takes |
| --- | --- | --- |
| Anthropic, [a C compiler from 16 parallel agents](https://www.anthropic.com/engineering/building-c-compiler) | The agents shared a git repository and claimed tasks with lock files, with no orchestrator. "It's important that the task verifier is nearly perfect, otherwise Claude will solve the wrong problem." Parallel work stopped on the Linux kernel, one large task: every agent hit the same bug. GCC as a known-good oracle, with delta debugging, split it again. | The verifier is the ceiling of the method. A known-good oracle splits a monolithic task into parallel units. Write the tool output for the agent: one line per error, starting with ERROR, and a fast mode that runs a fixed sample. |
| Anthropic, [harnesses for long-running agents](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents) | An initializer agent writes a feature list in JSON, with every feature failing. Later agents may change only the pass field, one feature per session. JSON was chosen because the model rewrites it less than Markdown. Agents declared victory early until they tested end to end. | Freeze the statements in a format the agent cannot edit by accident, and let the gate check that only the status changed. Start each session with a fixed routine: read the log and the progress file, then run a smoke check. |
| Anthropic, [harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps) | "Agents reliably skew positive when grading their own work." An untuned evaluator found real issues and then approved the work. Generator and evaluator agreed a sprint contract of testable criteria before each sprint. "Every component in a harness encodes an assumption about what the model can't do on its own." | The sprint contract is the kill statements written before green. Tune the reviewer position on its logs. Ablate the parts of the method one at a time, as theorem ablation does for statements, and drop a part that is not load-bearing for the current model. |
| OpenAI, [harness engineering](https://openai.com/index/harness-engineering/) | About a million lines with no hand-written code. A short AGENTS.md is a map to a docs tree. Custom linters enforce the layer order, and their messages "inject remediation instructions into agent context". A gardening agent opens small fix-up PRs. Merge gates are few, because "corrections are cheap, and waiting is expensive". | Lint messages that carry the fix steps, for every self-healing guard. A map, not a manual, for the agent files. A recurring gardening operation, scheduled at night, for guard and doc drift. |
| Stripe, [Minions](https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents) ([part 2](https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents-part-2)) | Over a thousand merged PRs a week, all reviewed by humans. Blueprints mix deterministic nodes (lint, push) with agent loops (implement, fix CI). Isolated devboxes replace permission prompts. CI runs at most twice, then the branch goes back to a human. Rules attach by directory, and each run gets a small set of tools. | The driver is a blueprint: every step that needs no judgment is deterministic code. A cap on repair rounds, then escalation. Scoped rules and a small tool set for each position. |
| Meta, [ACH](https://arxiv.org/abs/2501.12862) ([blog](https://engineering.fb.com/2025/09/30/security/llms-are-the-key-to-mutation-testing-and-better-compliance/)) | An LLM writes mutants from a free-text concern. Only mutants that no test kills prompt new tests. An LLM equivalence detector reached precision 0.95 and recall 0.96 after comments were stripped. Engineers review the tests, not the mutants, and accepted 73%. The current code is the oracle, so ACH cannot find a fault that is already there. | Mutants from a stated concern, such as a past bug or a rule of the source. An equivalence filter before a surviving mutant reaches a human. Humans review kill statements, not mutants. The limit confirms why this method checks the spec against the source and not against the code. |
| Google, [code migration at scale](https://arxiv.org/abs/2504.09691) | 74% of 595 changes came from the LLM. Each change passed a ladder of checks "from less expensive to more expensive": whitespace, parse, build, tests. Each file got three attempts. Code owners reviewed every change. | Order the gates by cost, so a cheap check rejects most bad candidates before an expensive one runs. |
| Google, [TensorFlow to JAX with agents](https://arxiv.org/html/2603.27296v1) | A planner that writes no code makes steps of a few hundred lines, each with a validation condition. Static analysis (Kythe), not an agent, finds the dependencies. Single agents "declared success despite implementing only a skeleton of the required logic." | Build the edges of the DAG with static analysis, and let agents only label the nodes. Give each node its own validation condition. |
| AWS, [Kiro proves its own harness in Lean](https://kiro.dev/blog/harness-properties-in-lean/) | An agent modelled 26 functions of the harness in Lean and proved 70 of 96 properties. Each model ran against the real code on random inputs: 97,938 cases, no mismatch. A failed proof became a finding only after it reproduced on the unmodified code; 18 did. Each theorem got a concrete input that meets all its hypotheses. native\_decide results were counted as bounded checks. | The closest precedent for a tool that proves itself. A differential test between model and code for PROVEN ON LINKED MODEL. A witness input as the check for satisfiable hypotheses. A counterexample counts only after it reproduces on the real code. |
| Turso, [agents as bug hunters](https://turso.tech/blog/edgar-allan-poe) ([BugBash notes](https://turso.tech/blog/bugbash-2026)) | Agents ran in loops for days with SQLite as the differential oracle, on top of deterministic simulation testing. After about a day they "go around in circles". A change of search direction restarted the finds; the post reports one anecdote. "Differential testing is not a perfect oracle, because some queries have more than one valid result." | A differential oracle for the red team where a reference system exists. Rotate the search direction of the red team when its kill rate falls, and record the rotation in the receipts. |
| Cognition, [Don't build multi-agents](https://cognition.com/blog/dont-build-multi-agents) and [what is working](https://cognition.com/blog/multi-agents-working) | Parallel writers are fragile, because "actions carry implicit decisions". What works: "multiple agents contribute intelligence to a task while writes stay single-threaded". Devin Review finds about 2 bugs per Devin PR, 58% of them severe; the reviewer works best with no shared context. The coder filters the findings against the intent of the user, or the two loop. Manager agents were over-prescriptive, and child agents did not write back unless told to. | One writer for each unit, and disjoint units for parallel writers. A reviewer with fresh context. The frozen spec filters review findings: a finding that the spec does not support goes to the human, not to the coder. Every child writes a handoff. |
| Cursor, [scaling agents](https://cursor.com/blog/scaling-agents), [self-driving codebases](https://cursor.com/blog/self-driving-codebases), [long-running agents](https://cursor.com/blog/long-running-agents) | With locks, "20 agents would slow to the throughput of 1-3", and agents avoided hard tasks. What worked: a planner that writes no code, recursive sub-planners, and workers on their own copy of the repo. Each worker hands back "notes, concerns, deviations, findings". An integrator agent and a correctness check before every commit both became bottlenecks. "We still need periodic fresh starts to combat drift and tunnel vision." "Constraints are more effective than instructions." | A handoff with a field for deviations from the plan, which feeds the repair of the DAG. Fresh starts on a schedule. Numeric limits in prompts ("20 to 100 tasks") instead of adjectives. A model chosen for each position. |
| Datadog, [harness-first agents](https://www.datadoghq.com/blog/ai/harness-first-agents/) | "The bottleneck has moved from writing code to trusting what was written." Each layer of checks came after a bug passed the layer below: a shadow-state oracle, deterministic simulation with fault injection, TLA+ specs written from the design records, Kani for CRDT merges, a linearizability checker, the Redis compatibility suite. The same invariants feed every layer and the staging telemetry. Specs and invariants cost 2 to 3 times the effort of the code, by the post's estimate. | One source for each invariant, read by every check from the proof to the runtime monitor. A new layer of checks only for a bug that escaped, as the self-healing guards do. A budget for the spec of 2 to 3 times the code in the plan. |
| Datadog, [fully autonomous optimization](https://www.datadoghq.com/blog/ai/fully-autonomous-optimization/) | An LLM evolves aggregation code with no human in the loop. Verus proofs sit in the same files as the code. A candidate must match the output hash of the baseline on held-back production data, whatever its benchmark score, so the agent cannot fit the benchmark. Files above about 16 KB came back truncated; all 30 attempts of one run failed to compile until the tests moved to separate files. | Holdouts as the check against gaming, with the hidden set out of reach of the agent. Proofs next to the code they cover. Small files are a condition for the agent to work, not only a style rule. |
| Datadog, [Temper](https://claude.com/blog/how-datadog-built-a-universal-machine-tool-for-claude-code) | "Agents produce specifications", not code, for a deterministic kernel. Each spec passes four layers before it loads: every guard satisfiable and every invariant inductive, an exhaustive search of the states, deterministic simulation with faults, and random action sequences shrunk to a minimal counterexample. The spec is what is proved and what runs, so "there is no drift between what was verified and what is running". Authorization is default-deny, and a denial becomes a pending decision for a human. | Where the spec can run, run it: the result is PROVEN ON CODE by construction. Satisfiable guards as a spec check. A denied action becomes a question in the questionnaire, not a silent failure. |
| Datadog, [Ephyra](https://www.datadoghq.com/blog/ai/agentic-property-based-testing-with-ephyra/) | Engineers write the properties; agents write and tune the input generators from coverage feedback. Each failure shrinks to a minimal case. The team reported 535 bugs upstream, each with a minimal reproducer; maintainers confirmed 373 and fixed 313. A human checked every report before it went out. | The human owns the property, and the agent owns the search: the same split as frozen statements and implementation. Coverage as the fitness of the red team. No finding without a minimal reproducer. |
| Jane Street, [Formal methods and the future of programming](https://blog.janestreet.com/formal-methods-at-jane-street-index) | After years of doubt, Jane Street is building a team for formal methods. Agent code "still tends towards slop", and "agents thrive on feedback". "Tests aren't enough", because they cannot cover the state space. Humans give the reason a system works; models do the encoding. In OxCaml, types rule out data races, and escape hatches such as Obj.magic are tracked and banned in most code. | Types as the first rung of the ladder of evidence, with each escape hatch counted against the trusted-base budget. The human writes the proof sketch, and the implementer writes the proof. |
| Antithesis, [mutants for safety properties](https://antithesis.com/blog/2026/mutation-testing/) and [time-travel debugging for agents](https://antithesis.com/blog/2026/time-traveling-agents/) | Agents inject subtle bugs to check that a test fails when its safety property breaks. Syntactic mutants "mostly lead to run-time panics", so the agents write races that work most of the time. On rqlite, 11 of 13 properties were falsified within a budget of 100 runs; the 2 others need disk faults or an expert. The tests found three upstream bugs that a full AI code scan had missed. Agents can replay a failing run deterministically and test a fix in it. "The best way to gain trust in translations of vaguely defined intent is through falsification." | Mutants against the statement, written as semantic faults, not syntax. A property that no mutant falsifies is a finding for the spec owner: the property is weak, or the fault model lacks a fault. A deterministic replay as the format of each failure report. |

**Where this method diverges.**

- **Few blocking gates** (OpenAI). That trade fits a product where a fix is cheap. Here a frozen statement and a proof are the product, so the gates stay blocking. The cheap gates run first (Google), which keeps the wait short.
- **Self-review by the coder** (Google, TensorFlow to JAX). The coder ran its own build and tests and found that enough. This method keeps the reviewer a separate position, because the Anthropic evaluator results show that self-grading skews positive.
- **Personas for diversity** (Turso). This method keeps positions, not personas. A red-team prompt may still change its search direction, because that changes where it looks, not who it is.
- **No orchestrator** (Anthropic compiler). Lock files worked for independent tests and failed on one large task. The orchestrator here exists for that case, and the known-good oracle is one of its repair moves.
- **Parallel writers or one writer** (Cursor against Cognition). Cursor ran hundreds of writers on one branch; Cognition keeps writes single-threaded. This method takes the middle: parallel writers on disjoint units, set by the job shop model, and one writer inside each unit.
- **A stable error rate on the main branch** (Cursor). A check before every commit made Cursor serialize, so it accepted errors and repaired them on a green branch. Here work branches may be red, but a merge to main carries a guarantee level, so the gate stays. The cheap gates and the small units keep the merge fast.
- **No human in the loop** (Datadog, autonomous optimization). That works where a hidden production hash is the oracle. Here the spec comes from human intent, so a human approves each batch of statements; between approvals, the loop runs alone.

All numbers come from the reports themselves, read on 15 December 2026, and none was checked independently. Most are self-reported throughput, not defect rates; no report gives the rework rate of agent code. Some Datadog pages came back truncated, so a few of their details rest on a summary of the page. These could not be read: the AWS post on a coordination framework for proofs with Kiro, press coverage of the Kiro spec check, and the Antithesis press release of April 2026.

## Rejected ideas

Other methods made choices that this one does not make. Each row gives the idea, who takes it, why this method does not, what it does instead, and when the idea would be the right call. Read it before proposing one of these ideas again; a proposal to adopt one needs evidence that the reason no longer holds.

| Idea | Taken by | Why not here | Instead | When it would be right |
| --- | --- | --- | --- | --- |
| An LLM judge closes a gate | Spec Kit's AI-read checklists; StrongDM's satisfaction score; Aristo's neural mode | A judge can be wrong or persuaded, and nothing checks the judge. Its verdict is evidence, never a decision | A model may draft a check; a checker program runs it and decides | Qualities that no program can check, such as tone or usability, as one input to a human decision |
| No human review at all | StrongDM's dark factory | Some parts have no checker: the spec's meaning, the trusted base, irreversible steps. Removing the human removes the only check on them | Humans review the spec, the trusted base and a short report, never the code line by line | A domain whose behavior a full set of executable scenarios and service clones covers, where errors are cheap and reversible |
| A human reviews every code change | Light factories such as Stripe Minions | Review load grows with agent output, and an overloaded reviewer approves without reading | Proofs and gates review the code; humans review what no gate covers, and the review itself is measured | Code with no specification and no proofs, such as a quick prototype; and every change of a project before its first release, while the hand-written checks of stage 0 are the only gate |
| Drop stored tests; check only with scenarios | StrongDM | We accept the diagnosis that agents rewrite tests to match code, but scenarios judged by a model are weaker evidence than a proof | Frozen hashes, holdouts and mutants protect stored checks; scenarios stay as holdouts | End-to-end behavior that no spec formalizes yet |
| The spec is the source; code is regenerated | Tessl | Regeneration from the same spec gave different code, so each regeneration needs its proofs again, and a reviewer cannot diff intent | The spec and its statements are frozen checks; the code is a normal artifact that must pass them | A small, pure module whose spec is complete and whose proofs run fast |
| Natural-language specs only | Kiro (GIVEN/WHEN/THEN), Spec Kit | Plain-language criteria are ambiguous, and an agent reads them as it likes | The core spec is formal; plain language is the echo back to the owner | Behavior at the edges, such as the UI and messages, where no formal spec pays for itself |
| One task at a time | Kiro | Leaves agents idle and makes the human the bottleneck | A DAG scheduled as a job shop, around the humans' hours | Very small projects where coordination costs more than it saves |
| Agents as named personas | BMAD-METHOD | A persona adds a voice, not a check. What matters is what an agent may read and write | Positions defined by their tool allowlist, paths and metrics | Coaching people who learn the method, where names help them remember the roles |
| The same heavy process for every change | Common critique of spec tools (Böckeler) | A 16-criterion spec for a small bug costs more than the bug | The fast path and the characterize path, with written entry criteria | Never: scale the process to the change |
| An interactive prover for all code | Proof-first projects | Agents succeed far less often in Lean than in auto-active verifiers (27% against 44% for Verus and 82% for Dafny on the vericoding benchmark). Each language had its own task set of about 2,200 tasks, translated between languages with different spec quality, so the gap mixes the difficulty of the language with that of the tasks | Auto-active verification for production code, an interactive prover for unbounded mathematics | Mathematics that SMT solvers cannot express or decide |
| Proofs replace the tests they cover | Several proof-first templates | A proof covers a model, and the model can drift from the code | Promote the model to PROVEN ON CODE where a translator, a shipped spec or a proved boundary allows; else keep the four-part link of PROVEN ON LINKED MODEL | Code that a verifier checks directly, where the proof is on the code itself |
| Escalate on the agent's confidence score | Many agent workflows | An agent's confidence is not calibrated, so the threshold is precise only in appearance | Escalate on observable facts: failed gates, critical-path repairs, blocked questions | After a score's calibration has been measured against outcomes |
| One long-running agent does the whole task | Single-agent coding assistants | It sees the implementation while it writes the tests, so its checks share its blind spots | A fresh, isolated agent per position and task, with a context manifest | Exploratory work with no frozen statements yet |
| Free messages between agents | Chat-based multi-agent frameworks | Free messages leak reasoning between positions that must stay independent | Typed evidence messages, routed through the orchestrator | Brainstorming before the spec exists |
| Two independent teams each reconstruct the spec from the source | N-version practice; proposed in reviews of this method | It doubles the cost of every spec for a doubtful benefit: two teams of models can agree on the same misreading | Two isolated extractions of the normative statements for the source-coverage gate, the omission search, and the echo back to the owner | A short source where one misreading costs far more than a second spec |
| One score that combines the metrics | Many quality dashboards | A high kill rate can hide a low source coverage, and one number invites optimizing the number | Separate metrics, side by side, next to the guarantee levels | Never as a gate |
| Few blocking merge gates | OpenAI harness engineering | A frozen statement or a proof that slips through is the product failing, not a cheap fix | Blocking gates ordered from cheap to expensive, so most rejections come fast | For code outside the verified core, where a correction is cheap and the tests are the only check |
| Self-review by the coder instead of a reviewer | Google, TensorFlow to JAX | Self-grading skews positive, and an untuned evaluator approved work with known issues | The reviewer position, with fresh context, tuned on its own logs | When a deterministic check, such as a numerical equivalence test, already covers what a reviewer would read |
| Accept a stable error rate on the main branch | Cursor, self-driving codebases | Main carries a guarantee level for each claim; an error there revokes claims that others build on | Red work branches, a blocking gate on merge, small units and cheap gates first | For a throwaway prototype, or code outside the verified core with no claim on it |
| Run the implementer and the attackers on models from different vendors | N-version practice | It needs accounts, permissions and a driver for a second agent host, which many teams cannot have: some may use only one vendor. This version of the method runs on Claude Code only | Fresh contexts and separate prompt families for the attacker positions | A team that already runs two agent hosts, for the attacker positions only |

## Proposals in the style of Python's PEPs

Every change to the trust root (a frozen statement, a gate, a holdout, the trusted base, a public API) goes through a written proposal shaped like a Python Enhancement Proposal. PEPs give each design decision one durable record with its reasons, its rejected alternatives and its decider. Agents need exactly that, because they forget between sessions and propose the same rejected idea again.

### The sections of a proposal

The sections follow [PEP 1](https://peps.python.org/pep-0001/), mapped to this method.

| PEP section | In this method |
| --- | --- |
| Abstract (about 200 words) | What changes in the trust root, in plain words |
| Motivation | The evidence message, failed check or owner request that started it |
| Specification | The exact new or changed statement, gate or trusted item |
| Rationale | Why this design, the alternatives considered, and each objection that the attacker or a reviewer raised |
| Backwards Compatibility | Which proofs, statements, clients and public APIs break, and the migration. A proposal without it is returned unread, as PEP 1 allows |
| Security Implications | What the change opens or closes, especially a new trusted item |
| How to Teach This | The auditor report: a video, a short illustrated report, or a precise statement |
| Reference Implementation | Required before the proposal is Final, not before it is Accepted: the spec is accepted before the code exists |
| Rejected Ideas | Each alternative not adopted, with its reason. The orchestrator gives this list to every agent that works in the area, so no agent proposes a rejected idea again without new evidence |
| Open Issues | Questions still open. A statement cannot freeze while this list is not empty |
| Change History | Newest first |

### Statuses, roles and records

- **Statuses.** Use the PEP statuses as the proposal states: Draft, Accepted, Provisional, Final, Deferred, Rejected, Withdrawn, Superseded, and Active for standing process documents. Final means frozen, and records that the implementation and its proof exist.
- **No edits after Final.** PEPs are "no longer substantially modified" once Accepted, Final, Rejected or Superseded. A frozen statement changes only through a new proposal that carries a Replaces header; the old one carries Superseded-By.
- **One key proposal each.** PEP 1 recommends "a single key proposal or new idea" per PEP, and its editors may reject a proposal that is too broad. This matches the rule to keep every unit small.
- **Editors are not deciders.** PEP editors check form and "don't pass judgment on PEPs"; the Steering Council or a named PEP-Delegate decides. Here the orchestrator acts as editor, and the owner, or a delegate the owner names per area, decides. The proposal names its decider in a header.
- **Record the decision and the debate.** Each proposal links to its discussion and to the message that resolved it ([PEP 12](https://peps.python.org/pep-0012/): Discussions-To, Post-History, Resolution). The author records dissent; it does not disappear when the proposal is accepted.
- **Headers are graph edges.** Requires, Replaces and Superseded-By become edges of the plan DAG, so the scheduler sees which proposals depend on which.
- **Provisional areas.** PEP 1 has a Provisional status, and [PEP 387](https://peps.python.org/pep-0387/) exempts provisional APIs from its compatibility policy. Give unstable areas the same status: the gates run, but a statement there may still change without a deprecation.

### Accepted divergences

Python names the cases where breaking a rule is the right call, and who may grant an exception. Do the same: an exception without a listed reason is a defect.

| Python's rule | The accepted divergence | In this method |
| --- | --- | --- |
| [PEP 8](https://peps.python.org/pep-0008/), "A Foolish Consistency is the Hobgoblin of Little Minds" | Ignore a guideline when it makes code less readable; for consistency with surrounding code that breaks it; for code that predates the guideline with no other reason to touch it; for compatibility with older versions | A guard exception must cite one of these four reasons, with an expiry date. Code that predates a guard stays at its level until the characterize path brings it in |
| PEP 8: "do not break backwards compatibility just to comply with this PEP" | Style never justifies a break | A guard or a size limit never justifies changing a frozen statement or a public API |
| [PEP 387](https://peps.python.org/pep-0387/) deprecation: at least two years of warnings before removal | Only the Steering Council grants an exception, "only for extreme situations such as dangerously broken or insecure features or features no one could reasonably be depending on" | Only the owner grants an exception to a gate or to the deprecation of a public API, and only for the same two reasons. The exception is a proposal with its own record |
| PEP 387 soft deprecation | Documentation only: no warning, no scheduled removal | A statement marked for review in the docs that does not yet block anything |

The parallel is close, but not exact. A PEP debate runs for weeks among people; here, most of the drafting and objection is done by agents in hours. Keep the human decision points of PEPs (the decider, the resolution, the dissent on record), and let agents do the drafting, the editor's checks and the Rejected Ideas lookups.

## Starting a new project

Pilot the full loop on one small vertical slice before scaling it out; the slice settles representations and tooling cheaply.

- [ ] Name the source of truth for each area and how it is cited
- [ ] Aim each claim at PROVEN ON CODE, and pick the verifier for each layer: auto-active on production code, an interactive prover for the mathematics
- [ ] Decide what stays outside the verified core and how it calls the core
- [ ] Choose number representations (smallest integer unit, rounding rules as one function)
- [ ] Set up CI that runs every gate on every change
- [ ] Write the role matrix and enforce file ownership for statements
- [ ] Set size limits for statements, functions, files, commits and PRs, and make each a gate
- [ ] Install the gates (clean build, axiom audit, banned constructs, trusted annotations, frozen statements, Comparator) and the negative controls that test them
- [ ] Collect golden cases with citations; wire them in as compile-time checks
- [ ] Set up the reference comparison, if an old system exists
- [ ] Write the mechanical mutation operators and the property-test refutation step
- [ ] Define exit criteria for the mutant loop and the unknown budget
- [ ] Model the work as a DAG of (unit, step) operations; schedule it as a job shop and pick each round as a knapsack with a solver
- [ ] Write one agent file per position, with its tool allowlist and path hooks
- [ ] Build the driver: plan store, operation state machine, solver, a worktree per operation, code for every step that needs no judgment, DAG edges from static analysis, and a retry budget for each kind of operation
- [ ] Choose the report form for each kind of change, and the questionnaire template
- [ ] Take the engineering standard from a template, and pull its updates
- [ ] Set up every level of the testing pyramid, and decide what the proofs replace
- [ ] Turn each escaped mistake into a guard: the earliest one that catches it for certain
- [ ] Enter each human's working hours and time zone in the scheduler
- [ ] Run the eight checks on each spec before the freeze, from a witness for each hypothesis to the echo back
- [ ] Give every claim a guarantee level, and generate the traceability matrix in CI
- [ ] Link each model that a proof covers to the code: promote it to PROVEN ON CODE where possible, else keep the four-part link
- [ ] Hash the gate surface, keep holdouts, write context manifests, separate the attackers' contexts
- [ ] Start the trusted-base list and require a signature for each new line
- [ ] Model-check the orchestrator's state machine, and lock it out of the trust root
- [ ] Give each theorem hypothesis a home: a guard, a monitor or a written assumption
- [ ] Hash-chain the receipts, pin every tool version, and write decisions as records that later ones supersede
- [ ] Write the entry criteria for the characterize path and the fast path
- [ ] Set up the seeded-review channel and the attention budget per gate
- [ ] Adopt the proposal template, its statuses, a decider per area, and the list of accepted divergences
- [ ] Give every normative statement of the source an identifier, and turn on the source-coverage gate
- [ ] Write the omission-mutant operators, and schedule the omission search, higher-order mutants and theorem ablation
- [ ] Separate the red and green builds, and audit the axioms of every transitive dependency
- [ ] Give every decoder and encoder a check from the ladder of evidence
- [ ] Add the artifact hash and the independent rebuild to the release manifest
- [ ] Write each agent file to the prompting guide, with its role sentence, and keep a recorded task set per position to test prompt changes
- [ ] Install the plugin and a skills pack for the verifier, set up the driver, write pdd.toml, and generate the project from the template
- [ ] Write the state machine, the gates, the repairs and the verifier adapters as data files, each with its schema
- [ ] Set the review dispositions, the deferral limits and the estimate notice threshold in pdd.toml
- [ ] Start every report with the blockers, and give finish dates as 50th and 90th percentiles
- [ ] Run one slice end to end: spec, red, mutants, kill, freeze, green
- [ ] Review what the slice taught, adjust, then scale to the next units

## Sources

- [Lean reference: Validating a Lean proof](https://lean-lang.org/doc/reference/4.29.0/ValidatingProofs/)
- [leanprover/comparator](https://github.com/leanprover/comparator)
- [Verus guide](https://verus-lang.github.io/verus/guide/)
- [Dafny](https://dafny.org/)
- [Nagini](https://github.com/marcoeilers/nagini)
- [OR-Tools CP-SAT](https://developers.google.com/optimization/cp/cp_solver)
- [Claude Code subagents](https://code.claude.com/docs/en/sub-agents)
- [Claude Code hooks](https://code.claude.com/docs/en/hooks)
- [modern-py](https://github.com/johnny-godoy/modern-py)
- [PEP 1: PEP Purpose and Guidelines](https://peps.python.org/pep-0001/)
- [PEP 12: Sample reStructuredText PEP Template](https://peps.python.org/pep-0012/)
- [PEP 8: Style Guide for Python Code](https://peps.python.org/pep-0008/)
- [PEP 387: Backwards Compatibility Policy](https://peps.python.org/pep-0387/)
- [Böckeler: Understanding spec-driven development: Kiro, spec-kit, and Tessl](https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html)
- [GitHub Spec Kit](https://github.github.io/spec-kit/)
- [BMAD-METHOD](https://github.com/bmad-code-org/BMAD-METHOD)
- [StrongDM: Software Factories and the Agentic Moment](https://factory.strongdm.ai/)
- [Augment Code: What is a software factory?](https://www.augmentcode.com/guides/what-is-a-software-factory)
- [Awesome software factories](https://github.com/varun1505/awesome-software-factories)
- [A benchmark for vericoding (arXiv:2509.22908)](https://arxiv.org/abs/2509.22908)
- [Anthropic: Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)
- [Claude Code plugins README](https://github.com/anthropics/claude-code/tree/main/plugins)
- [Superpowers](https://github.com/obra/superpowers)
- [sdd-superpowers](https://github.com/hllj/sdd-superpowers)
- [cc-sdd](https://github.com/gotalab/cc-sdd)
- [Ruflo (claude-flow)](https://github.com/ruvnet/claude-flow)
- [leanprover/skills](https://github.com/leanprover/skills)
- [lean4-skills](https://github.com/cameronfreer/lean4-skills)
- [KVerus](https://github.com/asterinas/KVerus)
- [Verus skill of skills-sdlc](https://github.com/gregwebs/skills-sdlc/pull/8)
- [Verus skill of rust-skill](https://skills.lc/leynos/rust-skill/leynos-rust-skill-skills-verus-skill-md)
- [formal-verify-skill](https://github.com/AswinSreenivas/formal-verify-skill)
- [generate-verified](https://skills.lc/nicholls-inc/claude-code-marketplace/nicholls-inc-claude-code-marketplace-crosscheck-skills-generate-verified-skill-md)
- [formal-methods plugin](https://github.com/in8finity/claude-plugin)
- [Building a C compiler with a team of parallel Claudes](https://www.anthropic.com/engineering/building-c-compiler)
- [Effective harnesses for long-running agents](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents)
- [Harness design for long-running application development](https://www.anthropic.com/engineering/harness-design-long-running-apps)
- [Harness engineering: leveraging Codex in an agent-first world](https://openai.com/index/harness-engineering/)
- [Minions: Stripe's one-shot, end-to-end coding agents](https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents), [part 2](https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents-part-2)
- [Mutation-Guided LLM-based Test Generation at Meta](https://arxiv.org/abs/2501.12862)
- [Migrating Code At Scale With LLMs At Google](https://arxiv.org/abs/2504.09691)
- [A Multi-agent AI System for Deep Learning Model Migration from TensorFlow to JAX](https://arxiv.org/html/2603.27296v1)
- [Kiro proves properties of its own harness in Lean](https://kiro.dev/blog/harness-properties-in-lean/)
- [How Edgar Allan Poe found bugs in Turso](https://turso.tech/blog/edgar-allan-poe)
- [Don't build multi-agents](https://cognition.com/blog/dont-build-multi-agents) and [Multi-agents: what's actually working](https://cognition.com/blog/multi-agents-working)
- [Scaling long-running autonomous coding](https://cursor.com/blog/scaling-agents), [Towards self-driving codebases](https://cursor.com/blog/self-driving-codebases), [Long-running agents](https://cursor.com/blog/long-running-agents)
- [Closing the verification loop](https://www.datadoghq.com/blog/ai/harness-first-agents/), [part 2](https://www.datadoghq.com/blog/ai/fully-autonomous-optimization/)
- [How Datadog built a universal machine tool for Claude Code](https://claude.com/blog/how-datadog-built-a-universal-machine-tool-for-claude-code)
- [Ephyra: agentic property-based testing](https://www.datadoghq.com/blog/ai/agentic-property-based-testing-with-ephyra/)
- [Formal methods and the future of programming](https://blog.janestreet.com/formal-methods-at-jane-street-index)
- [Why we taught agents to break distributed safety properties](https://antithesis.com/blog/2026/mutation-testing/)
- [Your agent can now ship reliable distributed systems](https://antithesis.com/blog/2026/time-traveling-agents/)
- [Formal Verification Skills (Beneficial AI Foundation)](https://cdn.jsdelivr.net/npm/fv-skills-baif@3.0.0/README.md)
- [agent-formal-verify](https://pi.dev/packages/agent-formal-verify)
- [TLA+](https://lamport.azurewebsites.net/tla/tla.html)
