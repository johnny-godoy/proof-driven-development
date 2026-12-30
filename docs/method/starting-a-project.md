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

