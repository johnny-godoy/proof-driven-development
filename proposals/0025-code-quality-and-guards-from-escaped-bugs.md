# Proposal 0025: Strict code quality, and guards that grow from escaped bugs

| Header | Value |
| --- | --- |
| Status | Draft |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-31), as orchestrator |
| Method | `docs/method/` at `a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34`: "The engineering standard" and "Self-healing guards" |
| Requires | Proposals 0021 and 0024 (accepted) |
| Touches the trust root | Yes: gates and controls in `.pdd/`, `pdd.toml` and its schema, `stage0/`, and the CI. The section "Changes to the trusted base" lists it |

## Abstract

The method asks for a strict engineering standard, and names EBaMl as its model. Nothing here enforces it, and a user of pdd does not get
it. This proposal brings all of it that fits, for this repository and for every project of pdd. The [complete
list](../reports/quality-setup-of-ebaml.md) goes through every hook, workflow and rule of EBaMl, and says what pdd takes, adapts or leaves.

One part is adapted. In EBaMl a bug fix ships with a test that fails on the old code. In pdd a bug that got through is more than a missing
test: it is **a wrong version that every check accepted**, so a mutant that survived. pdd keeps that version, and the work is done only when
the strongest possible check rejects it.

## What changes for you

| When | Today | Then |
| --- | --- | --- |
| The reviewer finds a bug | A session fixes it, and the same mistake can come back elsewhere | A check rejects this mistake from now on, and pdd has looked for it in the rest of the code |
| pdd meets an input that nobody thought of | It can stop with a line for programmers | It cannot: code that could do this is refused, or says why it is safe |
| A session writes something wrong | It learns that at the end, from a gate or a reviewer | It learns that seconds after the edit |
| You read the code | Each session writes in its own style | One format, small files, and a reason beside each exception |
| You start a project with pdd | It gets the gates, and no linter | It gets the strict tools of its languages. An old project starts from what it has, and can only get better |

## What was measured

On the driver and the scripts, on 31 December 2026:

| Check | Result |
| --- | --- |
| clippy with the groups `pedantic` and `nursery`, and the lints against crashes | 609 findings. 138 are list accesses that can crash, 24 are `unwrap` or `expect` |
| rustfmt at 120 columns | Changes 49 files of the driver and none of the core |
| ruff with its default rules, on the Python code | 254 findings |
| Types of the Python code, with `pyrefly` in its strict form | 764 findings |
| Copied code (`jscpd`) | 7 places in Rust, 8 in Python, 18 in the scripts for videos |
| Unused code in Python (`vulture`) | 1 real case |
| `shellcheck` | 71 findings, 34 of them only a missing first line |
| `actionlint` and `zizmor` on the workflows | Nothing |
| Files of more than 800 lines | 2: `operation.rs` (1306) and `run.rs` (1109) |
| semgrep on the Rust code | 11 seconds for three trial rules. It cannot read some lines of the proofs |
| clippy again after one change | 4 seconds, so it can run while a session works |

## Part 1: Guards from escaped bugs

### What counts as an escape

An escape is a wrong version that passed every check. pdd finds them where it has a record already:

- a finding of the reviewer that was accepted, when the finding names a case in which the code does the wrong thing,
- a red check in CI after the gates of pdd passed,
- a bug that a person reports, with `/pdd:task`,
- a code mutant that survived, in a unit or in changed driver code.

A finding about a text or a name is no escape.

### What pdd does with it

This is the loop of a unit, for one bug:

| Step | Who | What must hold |
| --- | --- | --- |
| 1. Keep it | The driver | The wrong version is stored as a patch, a mutant in `mutants/escaped/`. Every check accepts it. This shows that it is an escape |
| 2. Write the guard | A session that sees the wrong version and the rule it breaks, not a fix | The new check rejects the wrong version, for the reason that the guard names |
| 3. Fix | Another session, which cannot change the guard | The new check and all old ones pass |
| 4. Look for more of the same | The driver | The guard runs on the whole code. Each other place becomes part of the same task |
| 5. Attack with it | The driver | When the mistake has a form that a program can make, it becomes a new kind of code mutant, for every unit |

So the order is not only "a test that fails, then a fix". There are three differences:

- **The strongest guard first.** The table below is tried from the top, and a step down needs a written reason.
- **Two sessions.** The one that fixes the bug does not write the check that judges the fix.
- **The bug stays as an attack.** CI runs each stored wrong version again. A later change that weakens the guard lets it live, and fails.

### Which guard

| The mistake is | The guard | Level of the claim |
| --- | --- | --- |
| A decision outside the proved core | The decision moves into the core, as a unit | PROVEN ON CODE |
| A version of proved code that the statements allowed | A new statement. Approved statements do not change without you, so this one asks you | PROVEN ON CODE |
| A value that must not exist | A stricter type, so the wrong code does not compile | By the compiler |
| A form of code that is wrong wherever it stands | A pattern rule, with one example that it must find and one that it must not | SAMPLED ON CODE |
| A wrong result for some inputs | A property test, and the smallest input that showed it | SAMPLED ON CODE |
| A step that was left out, or a gate that let it pass | An example of bad work for that gate | SAMPLED ON CODE |

A sentence in the instructions of an agent is never the only guard. When no guard is possible, the result of the session says why, and the
pull request shows it to you.

### When a guard does harm

`pdd guards` lists each guard with the bug that made it, how often it found something, how often that was a false alarm, and its time. A
guard with more false alarms than finds becomes a question to you. An agent never removes or weakens one.

## Part 2: One list of checks, in five places

All checks stand in one file, `prek.toml`, with pinned versions. `prek` runs them, as in EBaMl. The same list runs in each place, so no
place says something else:

| Where | What runs | When it fails |
| --- | --- | --- |
| After each edit of a Claude session | The quick checks, on that file | The session gets the errors with the fix, and corrects them at once |
| Before a Claude session ends | All quick checks, on everything it changed. This also catches a file that it changed through the shell | It cannot end yet. After three tries it may, and the gate decides |
| Before a commit of a person or a lead session | All quick checks, and the form of the message | No commit |
| The gate `quality` of pdd | The whole list, from the base branch | The task does not go on |
| CI | The whole list, from the base branch | No merge |

One more hook of Claude Code refuses `--no-verify`, a skipped hook, and a write to a protected file. It says why.

**The hooks help, and the gate decides.** An agent can get around a hook on its own computer, so only the last two places count as evidence.

**What must differ from EBaMl.** pdd makes the commits of its sessions itself, with git hooks switched off. It also throws away the result
of a session when somebody changes the git hooks during a run. So the start hook installs git hooks only in a session that a person started.
Sessions of pdd get the hooks of Claude Code, and the gate.

**First a trial.** Nobody has checked here yet that these hooks run in a session started with `claude -p` and in a cloud session. That is
the first task. Where they do not run, the brief tells the session to run the same command, and the gate stays.

## Part 3: The checks

| Aim | Rust | Python | JavaScript, shell, workflows |
| --- | --- | --- | --- |
| One format | `rustfmt` | `ruff format` | `biome` |
| All lint rules | clippy with every group, and the lints against crashes | `ruff` with `ALL` | `biome`, `shellcheck`, `actionlint`, `zizmor` |
| Types | The compiler | `pyrefly` strict, with a type for every value | Types in comments, checked by `tsc` |
| Unused code and dependencies | The compiler, `cargo machete` | `vulture` | `biome` |
| Copied code | `jscpd` | `jscpd` | `jscpd` |
| Who may use whom | A program that reads the `use` lines | `import-linter` | |
| Design rules | `semgrep` and `disallowed-methods` | `semgrep` and banned libraries | `semgrep` |
| Size of files and functions | clippy and a small program | `ruff` and the same program | The same program |
| Docs of the code | `cargo doc` with warnings as errors | `ruff` | |

- **Files and secrets:** broken links, merge marks, line ends, large files, private keys and secrets in the history.
- **Shared parts:** a list of the shared functions with one owner each. The brief of a session shows it, and a check finds a second one for the same job.
- **Names:** no single letters and no empty names such as `tmp` or `val`, outside of short closures and proofs. A rename reaches every use.
- **The proved core** gets the same, except where a proof already answers the lint. Semgrep cannot read all proof code, so the axiom gate stays.

**From many findings to none.** A file holds the number of findings for each rule and file. A change may lower a number and never raise one.
A rule with no finding left becomes an error for good. So the tools count from the first day, and the cleaning is many small tasks that run
at the same time.

**The first design rules** come from this repository: a `match` on our own types names every case, only named files start programs or write
files, no bare message of git or Rust reaches a person, and each wait has a limit. Part 1 adds more. Each has a good and a bad example, and
a check runs them.

## Part 4: Honest exceptions

An exception to any tool stands beside its line and says why the code cannot change. In Rust it is `#[expect(…, reason = "…")]`, which fails
when the cause is gone. A program knows the form of each tool, refuses an empty reason, and fails when one cause has more than three
exceptions, because then the cause needs one fix. `pdd ci` lists all exceptions.

## Part 5: Commits, dependencies and releases

- The form of each commit message and of the title of a pull request, checked by a program.
- Known security holes and licenses: `cargo deny` and `trivy`, at each change of a dependency and once a week, because a new hole needs no change of ours.
- New versions come once a week, in one pull request, and wait seven days. A security fix may come at once, and that exception ends by itself.
- A changelog line with each change that a user sees. The commands, the JSON and the settings of pdd are its promise, and a change that breaks one needs
  such a line.

## Part 6: Tests that would notice

- **Coverage** of lines and branches, for the driver and the scripts. Changed lines have tests, and the number for old code only rises.
- **Mutants outside the core**, on the changed lines at each pull request and on all once a week: `cargo-mutants` and `cosmic-ray`. A
  survivor is an escape, so part 1 takes it.
- **Tests with made-up inputs** for each part that reads a text or a file.
- **Every command in the README and in the skills runs** in a test, and every link leads somewhere.

## Part 7: Rules for agents

One short file for each kind of rule in `.claude/rules/`, loaded only for the files that it is about. Each names the check that enforces it,
or says that no program can check it. A check finds a rule with neither.

## For every project of pdd

`pdd init` looks at the languages of the project and writes the list, the settings, the rules and the gate `quality`, in their strict form. A project
that has linters keeps its own settings, and pdd adds what is missing. The hooks of Claude Code come with the plugin, so they work in every project
of pdd. On GitLab the same list runs. A project with old code starts from its present numbers. Part 1 works in every language, because it needs only the tests and the
rules of the project. `pdd update` brings new settings and keeps the changes of the user. Each tool has a pinned version. Sessions get
the findings with the fix in the message, so they correct themselves before the review.

## How strong this is

| Claim | Target level | How |
| --- | --- | --- |
| A bug counts as closed only when every check accepted the wrong version before, and the guard rejects it now | PROVEN ON CODE | A small unit in the core. You confirm its rules in an interview |
| The driver gives this function the true results | SAMPLED ON CODE | Driver tests and negative controls |
| No new finding of a linter gets in | SAMPLED ON CODE | A control for each tool, with one planted finding |
| A finding of the reviewer is a real bug | MISSING | An agent judges it. You see each guard in the pull request |
| The same mistake never comes back in another form | MISSING | A guard finds only the form that it names |

## What this costs

- **Time while a session works:** some seconds for each edit. A check that takes longer runs only at the end.
- **Time in CI.** The list is one more job, at the same time as the others. Coverage and mutants of the driver are more. For each stored wrong version the guard runs once, so this
  grows. It gets shared among jobs, as the mutants are.
- **Sessions.** An escape needs one more session than a plain fix.
- **Cleaning.** About 1,700 findings, most of them small. The three largest groups are types in Python (764), clippy (609) and ruff (254).

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. New gates in `.pdd/gates/` with their controls: `quality` and `escapes`.
2. In `pdd.toml` and its schema: the settings of these gates.
3. In `stage0/` and `.github/workflows/`: one job that runs the list here, weekly workflows for parts 5 and 6, a check of titles and
   messages, the coverage and the mutants, and the settings of Dependabot.
4. `prek.toml`, the settings of each tool, `.claude/settings.json`, `.claude/rules/`, the hooks in `plugin/`, `rules/`, the files with the
   numbers and `mutants/escaped/` join the protected files: an agent may add a rule or lower a number, and anything else needs you.
5. The entry of the new unit in `trusted.toml`.

## Order of the work

1. The format of the driver, before other work starts, because it touches almost every file. It needs nothing from this proposal.
2. The trial of the hooks. Then the list with its five places, for the files, secrets, workflows and Rust, with the numbers of today. From here on nothing
   gets worse, also while the build with many sessions goes on.
3. The interview and the unit for escapes, then the driver part. At the same time, the cleaning by small tasks. The lints against crashes come first.
4. Types and the other checks for Python, then JavaScript and shell.
5. Design rules, layers, sizes, copies, shared parts and exceptions. Then `run.rs` and `operation.rs` get smaller, which also lets more tasks run at once.
6. Commits, dependencies and changelog. Then coverage and mutants outside the core.

Each step brings its part for the users of pdd in the same or the next pull request.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| A test that fails first, written by the session that fixes the bug | It writes a check that fits its own fix, and nobody shows that the other checks missed the bug |
| All findings fixed before the tools count | New findings would come in during the weeks of cleaning |
| A sentence for each bug in the instructions of the agents | The list grows, and nothing fails when an agent forgets it |
| Rules that an agent writes and turns on alone, in every project | A wrong rule stops good work. Each rule reaches you in the pull request |
| Only hooks, without a gate | An agent can get around a hook. The method says that hooks guide and CI decides |
| Only a gate, without hooks | The session learns of a mistake minutes later, and each round costs a session |
| Another list for each place | The lists drift apart, and a session passes in one place and fails in the next |
| Tools of EBaMl for BAML, notebooks, Nagini and Lean | This repository has none of these |
| The Python libraries of EBaMl (`attrs`, `structlog`, `msgspec`) | Our scripts use only the standard library, so a project can run them with nothing to install |

## Change History

- 2026-12-31: Draft. The owner asked in chat for the code quality setup of EBaMl, and said about the plan: "we need all of that proposal. ine
  thing to consider, their bug guarding is closer to tdd and should be adapted. the rest we need."
- 2026-12-31: The owner found the first text too thin: "type checking, dead code analysis, import linter, code duplication analysis, semgrep, etc etc...be
  more thorough stufying ebaml precommits and ci, it also seems like we're missing precommit and claude hooks that enfore running them". Parts 2 to
  7 are new or wider, and the complete list is a report of its own.
