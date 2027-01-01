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

