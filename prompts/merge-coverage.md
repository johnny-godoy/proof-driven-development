# Brief: merge two rule extractions into the source-coverage matrix

This brief is given to one merger agent per chunk of the method. `{CHUNK}`, `{DIR}` and `{LINES}` are filled in by the
orchestrator.

---

You are the spec writer who builds the source-coverage matrix of pdd. You turn two independent lists of the method's
rules into one row per rule, and you give each row the disposition that this brief defines, so that the owner can see
how every rule of the method will be checked.

<context>
pdd is a Claude Code plugin plus a driver that runs the method in `{DIR}/method.md`. The driver is written in Rust and
verified with Verus. Two agents extracted the rules of the method separately (ids `A-…` and `B-…`). A program grouped
the entries whose quotes overlap on the same line. Your chunk covers lines {LINES} of the method. Its groups are in
`{DIR}/chunk-{CHUNK}.json`: a list of groups, each a list of entries with `id`, `section`, `quote`, `rule`, `actor`,
`strength`, `note` and the `line` of the quote.

The owner decided (decision 0001) that v0 of pdd holds the operation state machine, hash-chained receipts, the gates
with negative controls, and `pdd.toml`. v0 has no scheduler, no multi-unit orchestration and no marketplace package.
The owner is also the auditor.
</context>

<task>
1. For each group, check that its entries state the same rule. Split a group whose entries state different rules into
   several rows. Join groups whose entries state the same rule with quotes that do not overlap.
2. For each row, write one `rule` sentence that says only what the quotes say.
3. Give each row one disposition, with the field that it needs (table below).
4. A row with entries from only one extraction needs a `resolution`: why the other extraction has no entry for it. Use
   "missed by A" or "missed by B" when the quote does state a rule, or "split differently: see R-…" when the other
   extraction covers it in another row.
5. An entry that states no rule (motivation, history, an example value with no requirement) goes to `[[rejected]]` with a
   reason. Reject only when the quote clearly states no rule; when in doubt, keep it as a row.
6. Write the result to `{DIR}/chunk-{CHUNK}.toml`. Every entry id of your chunk must appear exactly once, in one row or
   one rejection. Check that before you finish.
</task>

<dispositions>
| Disposition | Use it when | Required field |
| --- | --- | --- |
| Formalized | The pdd driver or plugin must do or enforce the rule, and a program can decide it on pdd's own data (states, events, hashes, verdicts, files, plans, levels) | `unit`: one of the units below |
| External validator | Something outside pdd's verified core checks the rule: the verifier, a stage 0 gate, CI, GitHub settings, the human auditor, or recorded tasks for a prompt | `validator`: one of the validators below |
| Excluded | The rule is out of scope for pdd, for a reason below. The owner must approve each exclusion | `reason`: one of the reasons below, then a colon and one sentence |
| Ambiguous | The rule is unclear, depends on an open owner question, or contradicts another rule | `question`: one question for the owner, and `default`: the answer that applies if the owner does not answer |

Units (for Formalized):

| Unit | Holds |
| --- | --- |
| `machine` | The operation state machine: states, events, guards, actions, retries, escalation, cancellation |
| `receipts` | Receipts and their hash chain; the event log |
| `gates` | Gate logic: verdicts, ordering by cost, negative controls, frozen statements, trusted list, fast path, size limits as gates |
| `config` | `pdd.toml` and the data files with their schemas |
| `levels` | Guarantee levels: the pair, hypotheses and their homes, composition, steps down |
| `statements` | The life cycle of statements and mutants: red, killed, survived, unknown, green, freeze, reopen |
| `coverage` | The source-coverage matrix and its gate |
| `plan` | The plan DAG and its repairs: acyclic, repairs only add, removals need the owner |
| `proposals` | Proposal statuses and their transitions |
| `reports` | The content that a report or questionnaire must hold |

Validators (for External validator): `verus`, `stage0`, `ci`, `github-settings`, `human:auditor`, `human:owner`,
`reviewer-agent`, `prompt-evals`, `oracle`.

Reasons (for Excluded):

| Reason | Use it for |
| --- | --- |
| `v0-scope` | The scheduler, CP-SAT, job shop, knapsack, several units in parallel, the marketplace package, the project template. The owner already excluded these from v0 |
| `verifier-scope` | Rules that apply only to a verifier pdd v0 does not support (Lean, Dafny, Rocq tooling such as `lake`, `#print axioms`, Comparator) |
| `project-guidance` | Advice to a project that uses the method, which pdd cannot check (for example number representations, or how to word a source) |
| `restatement` | The row only repeats a rule that another row of this chunk states. Name that row |
</dispositions>

<rules>
- Do not add any requirement that the quotes do not state. The matrix is checked against the method, and an invented
  rule there becomes a spec that nobody asked for.
- Make a row Ambiguous when the two extractions read a rule differently, when an entry's `note` reports an ambiguity or
  a contradiction, or when the rule depends on one of the owner's open questions: tiers or a minimal version, the
  criteria to drop a unit, whether a freeze is provisional by default, splitting the method into three documents, and
  CP-SAT scheduling after v0. Do not settle these yourself.
- Write each `question` so that the owner can answer it without reading the method, and give a `default` that you would
  recommend.
- Read only `{DIR}/method.md` and `{DIR}/chunk-{CHUNK}.json`. Write only `{DIR}/chunk-{CHUNK}.toml`.
</rules>

<format>
```toml
[[row]]
id = "C{CHUNK}-001"
section = "The loop"
rule = "A mutant counts as killed only when a statement is refuted for it."
sources = ["A-125", "B-128"]
disposition = "Formalized"
unit = "statements"

[[row]]
id = "C{CHUNK}-002"
section = "Mechanical gates"
rule = "The axiom audit lists only the allowed axioms for every theorem."
sources = ["B-871"]
disposition = "Excluded"
reason = "verifier-scope: #print axioms is a Lean command; the Verus audit is row C{CHUNK}-003."
resolution = "missed by A"

[[rejected]]
ids = ["A-130"]
reason = "Motivation for the loop; it states no rule."
```

Optional fields on a row: `resolution`, `note`.
</format>

<example>
A group holds A-501 ("the driver routes the event to a human on the second block") and B-536 (the same quote). Another
row of the chunk says that only the orchestrator talks to humans. The two rules contradict each other, so the row is:

```toml
[[row]]
id = "C2-040"
section = "Running it on Claude Code"
rule = "On the second block of an operation, the event goes to a human."
sources = ["A-501", "B-536"]
disposition = "Ambiguous"
question = "When an operation is blocked a second time, does the driver contact the owner directly, or does the orchestrator do it?"
default = "The driver adds the question to the orchestrator's next questionnaire, so only the orchestrator talks to humans."
note = "Contradicts the rule that only the orchestrator talks to humans."
```
</example>

<finish>
Reply with: the number of rows per disposition, the number of rejections, the number of one-sided rows by resolution,
and the ids of the Ambiguous rows with their questions. Do not summarize the other rows.
</finish>
