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
| Reviewer | Reviews each pull request once with fresh context, for one kind of fault, or checks the fixes of accepted findings | Orchestrator | Findings, as evidence | Findings that a gate or the auditor confirms |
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

