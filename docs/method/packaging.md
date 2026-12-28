## Packaging

Ship the method as four parts: a Claude Code plugin that guides the agents, a separate driver that runs the plan, a per-project configuration, and a project template. The plugin cannot be the enforcement: hooks and skills are a cooperative guard for the agent, and the gates run in CI, where no agent can skip them.

| Part | Holds | Why it is separate |
| --- | --- | --- |
| Plugin | One agent file per position, skills for each step of the loop, hooks that guard write paths and refuse a stop without receipts, commands for the owner | A [Claude Code plugin](https://github.com/anthropics/claude-code/tree/main/plugins) packages agents, skills, hooks, commands and MCP servers in one install, with one version |
| Driver | The plan store, the operation state machine, the CP-SAT scheduler, worktrees, receipts | The plan outlives any session, and CI runs the same checks without Claude Code. A program can be model-checked; a prompt cannot |
| Project configuration (`pdd.toml`) | The verifier per layer, the gates, size limits, budgets, the deciders per area, the humans' hours and time zones | Each project differs here, and the driver and CI read the same file |
| Template | The engineering standard: lint rules, guards, CI, the rules for agents | `pdd init` writes it into any repository, and `pdd update` brings newer versions and keeps the project's changes |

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
| One install that holds everything, the scheduler included | Ruflo, most workflow plugins | The plan and the gates must run without the agent host, in CI and at night | Plugin, driver, configuration and template as separate parts. The driver carries the template of its own version, and the gates run without the plugin | A single developer's prototype |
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

