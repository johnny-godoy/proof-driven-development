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
| Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewers |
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

