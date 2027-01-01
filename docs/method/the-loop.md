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

