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

