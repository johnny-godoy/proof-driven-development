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

