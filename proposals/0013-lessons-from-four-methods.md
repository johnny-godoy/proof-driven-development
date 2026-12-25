# Proposal 0013: What to take from GStack, PStack, Skills and LLM Wiki

| Header | Value |
| --- | --- |
| Status | Draft |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-25), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Requires | Nothing. Each accepted row is built in the part of proposal 0012 that the row names |
| Touches the trust root | Not this proposal. The new text for `docs/method.md` comes in a proposal of its own, after the owner chooses the rows |

## Abstract

The owner asked what pdd can learn from four popular methods: GStack, PStack, Matt Pocock's Skills and Karpathy's LLM
Wiki. pdd is stronger than all four in one place: it decides with programs and proofs whether work is right. They are
stronger in two others: they find out what the user wants before the work starts, and GStack measures whether its own
prompts help. This proposal takes five ideas now, keeps five for later, and names the places where the methods conflict.

## What each one is

| Method | Core idea | What decides that work is good |
| --- | --- | --- |
| [GStack](https://github.com/garrytan/gstack) (MIT) | Skills for plan, review and ship. A skill stays only while it beats a plain request | Tests, CI and one agent. A second reader only for harm that a revert does not undo |
| [PStack](https://github.com/cursor/plugins/tree/main/pstack) (MIT) | One mode that picks a playbook, 24 named principles, and several models in competition | Running the real thing. A finding counts only when a run shows it |
| [Skills](https://github.com/mattpocock/skills) (MIT) | Small skills that the user puts together: interview, glossary, spec, tickets, TDD, review | The user, tests, and a review against the spec |
| [LLM Wiki](https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f) (a note, no licence stated) | An agent keeps linked pages up to date from sources that it never changes | The user, who reads it, and a regular check for contradictions and old claims |

Stars show interest, not quality, so no row below rests on them. The best evidence is GStack's own, and much of it is
against GStack: its security skill found fewer known faults than the plain request "audit this repo for security
problems" (8 of 51 against 12 of 51 on one model, 7 of 52 against 13 of 52 on another), and its shipping workflow tied with
no workflow at 7 to 11 times the cost ([removed skills](https://github.com/garrytan/gstack/blob/main/docs/cut-skills.md),
[results](https://github.com/garrytan/gstack#what-we-measured-and-on-which-version)). These are the authors' own numbers,
and nobody here repeated them.

## Table 1: What improves pdd

### Take now

| # | Idea | From | What pdd has today | What it adds | Where it goes |
| --- | --- | --- | --- | --- | --- |
| 1 | **Interview before the spec.** Ask in rounds: each round holds only the questions whose earlier choices are settled, each with a recommended answer. The agent looks up facts by itself | Skills (`grilling`), GStack (`office-hours`) | The loop starts from a source of truth. It says that the owner's decisions can be one, but not how to get them. Most projects have no such document | A way in for a normal project: the answers become the numbered requirements that the spec cites. It fits our questionnaires, where "yes" already means the recommended answer | The proposal for the full loop, as the step before the spec writer |
| 2 | **One glossary.** One word for each concept, no details of the code, changed as soon as a term is settled | Skills (`domain-modeling`) | "One term for one meaning" is a writing rule. Only a statement card has a glossary | The spec writer, the statement writer and the questions use the same words. A misread word is a wrong spec that every proof then follows. A program can check that each type in a spec has an entry | With row 1 |
| 3 | **A prompt must beat the plain request.** Test it against no prompt too, count the cost, publish the losses, and delete what loses | GStack, PStack (`eval`: fix the pass mark first, hide from the judge which result is which) | A new prompt is compared with the old one, on recorded tasks. Both can be worse than no prompt | It is our rule "a check that cannot fail proves nothing", used on prompts. Planted faults are the mutants of the reviewer | "Tests of the prompts". The new reviewer file is the first case |
| 4 | **A finding needs a run.** The reviewer shows the command and the wrong output. What it cannot run, it marks as not run | PStack (`interrogate`, `blast-radius`) | An accepted finding needs an input where the code is wrong, but nobody has to run it | Fewer wrong findings, and each one stops work until you decide it. The command can become the first failing test of the fix | The reviewer file. A field for the command in the result schema needs its own approval |
| 5 | **Attack the premise.** After two failed tries at the same gate, write down what both tries assumed, and test that first | PStack, GStack | A retry gets the log of the last failure, up to its limit. Nothing stops the same wrong idea from being tried again | Fewer wasted sessions. In a proof, the false premise is often the statement itself, and then the evidence channel takes over | The driver gives the retry all earlier failures, and the implementer file gets the rule |

### Keep for later

| # | Idea | From | What it adds | When |
| --- | --- | --- | --- | --- |
| 6 | **More review where a revert does not help.** A change that can lose data, leak it, spend money or release something gets a second reader | GStack | Review effort goes where a mistake lasts. A path list decides, not the agent that wrote the change | With several reviewers, after row 3 can measure them |
| 7 | **An index and a health check for research.** A list with one line for each brief, and a check for contradictions, old claims and pages without links | LLM Wiki | Our briefs are written once, and nothing finds an old one again. The check of the quotes stays as it is | With the researcher position |
| 8 | **Tell a counterexample as a short story:** the shortest way to the failure, in the words of the project | PStack (`statechart`, `create-formal-verification-skill`) | You can judge a failed proof without Verus | "Questions and reports" |
| 9 | **A throwaway prototype** for a question that words do not settle | Skills, PStack | You click through a behavior before it is frozen. The answer goes into the requirements, and the code is deleted | After row 1 |
| 10 | **A guard for destructive commands** | GStack | A second barrier for a session. By GStack's own count it caught 930 of 948 such commands, so it cannot be the only one | "Isolation and hooks", behind the sandbox |

### Already here

These need no change: small units that are checked one by one; a worktree for each session; tasks that name what they wait
for; tests that fail first; turning a repeated mistake into a check, with documentation last; an append-only log; safe
repetition after a crash; and code, not an agent, for each step that needs no judgment. Four separate teams reached the
same rules, which is weak evidence that they are right.

## Table 2: Where the methods conflict

| Conflict | They say | pdd says | Proposed answer |
| --- | --- | --- | --- |
| **Who decides that work is right** | An agent that is told to be strict, then the user (all four) | Programs decide. An agent's word is evidence | Keep ours. Take their skills as ways to find problems, never as a gate |
| **Waiting for the owner** | "Never block on the human": decide, go on, report later (PStack) | A question with two readings stops the task. The method lets work go on by default when rework is cheap | Keep the stop for the meaning of a spec, and for anything that cannot be undone. For the rest, use the method's rule, which the driver does not have yet |
| **How many questions** | "Relentlessly", with no limit (Skills) | At most seven at a time, and only when the answer changes the plan | Rounds of at most seven, with the most blocking first. The interview ends when no open question changes the spec |
| **Skipping the review** | A change that a revert undoes gets no reviewer at release (GStack) | Every change gets a reviewer, unless `pdd.toml` turns it off | Keep the review until row 3 has numbers. A revert undoes code, but not the claims that others built on it |
| **A reviewer that repairs** | The review fixes what it can prove (GStack) | The reviewer never changes the code | Keep ours. Who writes a fix must not also judge it |
| **Who may write knowledge** | The agent owns the wiki, and its good answers become pages (LLM Wiki) | A claim needs a source. Generated files are not committed | Only checked briefs go in. A page is never a source for a spec, because an agent would then cite itself |
| **Shared knowledge or isolation** | Every session reads the same wiki or learned notes (LLM Wiki, GStack `learn`) | The spec and statement writers must not see the code, and the implementer must not see the mutants | One index for each position, with only what it may read. No notes that a session writes for later sessions |
| **Prompts that change themselves** | A session improves its skills while it works (PStack) | A prompt changes only through a review and a test | Keep ours. A session may propose a change, and row 3 decides |
| **Several models in competition** | Two or more models, also from other companies, and one judge (PStack, GStack) | One session for each task, on your Claude subscription. Attackers should use another model where possible | Use other Claude models for attackers. Other companies need their own account and see your code, so that stays your choice |
| **Speed or evidence** | Many pull requests a day, with little waiting (GStack) | Proofs and mutants first, which is slower | Keep ours for the core. The fast path of the method already covers trivial changes |
| **One big mode or small parts** | One command picks everything (PStack). Small parts, because a process that owns the work takes your control away (Skills) | A fixed loop that the driver enforces | Both critics have a point. The loop stays fixed, but each skill of the plugin must also be useful by itself |

Installing one of these plugins beside pdd has one more risk. Skills with common names can start in a pdd session, and
GStack also adds hooks to your Claude Code settings. The driver does not notice that today. The part "Isolation and hooks" must
decide which plugins a session loads.

## What this costs

Rows 1 and 2 add an interview before each new project or large feature: some minutes of your time, in place of a wrong spec
later. Row 3 uses your subscription for each prompt that changes, because it runs the same tasks several times. Rows 4
and 5 make a review and a third try a little longer. No row changes the proved core.

## Rejected ideas

- **Merge one of the four as a whole.** Each brings its own process, and two processes would give orders to one session.
- **Copy their text.** The ideas fit in a few of our own sentences, and long instructions are what lost in GStack's tests.
- **The scoreboards of lines or pull requests.** They measure output, and the method measures escaped defects.
- **An "engineering team" of roles for managers and designers.** pdd adds a position only for a product that something checks.

## How to say yes

Accept the five rows of "Take now", or name the rows that you want. The next proposal, for the full loop, then builds rows
1, 2 and 5. A text proposal follows with the new wording for the method.

## Sources

Read on 2026-12-25, as files and not only as descriptions: `garrytan/gstack` at `c06a105e`, `cursor/plugins` at
`3f7f415a`, `mattpocock/skills` at `688f28b1`, and the note of Karpathy, read as a summary of the page. Their numbers come
from their own reports. For each repository only the parts named here were read, not every skill.

## Change History

- 2026-12-25: Draft. The owner asked for it in chat, with a screenshot of a video that names the four.
