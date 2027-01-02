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

Each pull request gets one review. Several reviewers with fresh context read it at the same time, each for one kind of fault. A finding is evidence, not a decision, so every finding gets one disposition, and each disposition starts its own path. The reviewer says whether a finding is serious or small, and a small one is noted. For a serious one, the implementer proposes the disposition with its evidence, the driver checks the evidence form, and the orchestrator routes it. A contested disposition goes to the owner. An operation leaves Gating only when every finding has a disposition.

Do not review the whole change again after a fix. A reviewer that is asked to find problems always finds some, so a loop that ends at zero findings does not end. One reviewer checks each accepted finding and what the fix changed. What is still open goes to the owner, and no round starts by itself.

| Disposition | What it means | Evidence it needs | What happens next |
| --- | --- | --- | --- |
| Accepted | The reviewer found a real fault that the statements allowed | An input where the code is wrong, or the clause of the source that the code breaks | The whole loop, not a patch: a statement that excludes the fault, a mutant round, a provisional freeze, the implementation and its proof. The statement joins the next batch for the auditor. The escape also gets a guard, as in self-healing guards |
| Rejected | The reviewer misread the spec or the statements | The spec clause or the statement that allows the behavior | Make the spec harder to misread at that place: a clearer comment, a known-good example or a golden case that shows the behavior. If no clause covers the behavior, the finding is not a rejection: the spec is silent, and the owner gets a question |
| Deferred | The finding is valid, but its fix waits | A reason, a due date, and the nodes it waits on, if any | A node in the plan DAG, not a line in a list (below) |
| Noted | The finding is true and small | The case, and why it is small | The report lists it. The owner can turn it into a deferral until the merge |

Guard the deferrals, because a deferral costs nothing today and a backlog of them hides real faults.

- A deferral is a node of the DAG with edges to what it waits on: an unfinished dependency, a unit that is not frozen yet, an answer from the owner. When those nodes finish, the scheduler puts the deferral in the ready set by itself.
- A gate rejects a deferral with no due date. The due date is at most the limit that `pdd.toml` sets.
- When the due date passes, the deferral blocks the next merge of its area until it is fixed, or until the owner sets a new date.
- A second deferral of the same finding needs the owner's approval.
- `pdd.toml` caps the open deferrals of each area. Above the cap, a new deferral needs the owner's approval, and the plan gives fixes a higher priority.

Measure the loop. Track the share of findings per disposition and per spec area. Many rejections in one area show a spec that is hard to read, not a careless reviewer. Many accepted findings show statements that allow too much, so the red team searches there next.

