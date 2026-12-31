# Proposal 0025: Strict code quality, and guards that grow from escaped bugs

| Header | Value |
| --- | --- |
| Status | Accepted |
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
| Types of the JavaScript code, with `tsc` 7 in its strict form | 428 findings |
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

## Part 2: One list of guards, at three speeds

Here a guard is anything that can say no: a format, a lint, a type, a pattern rule, a test, a proof, a mutant, a control of a gate, a check
of a page. All stand in one list with pinned versions: `prek.toml` for the quick ones, `pdd.toml` for the gates. No place has a list of its
own.

**The rule: a quick guard always runs by itself, a slow guard never makes anyone wait in a hook, and between the two a session runs the part
that matters for its change.** EBaMl goes less far: its hook after an edit runs every check that fits the file, with a limit of five
minutes.

| Speed | When | What runs | Limit |
| --- | --- | --- | --- |
| **Quick** | A hook, after each edit of a Claude session | Format, lints, types and pattern rules, for that file | 5 seconds |
| **Quick** | A hook, before a session ends or a person commits | The same for all changed files, and copies, unused code, sizes, exceptions, secrets and the commit message | 15 seconds |
| **Focused** | The session starts it while it works | The tests, proofs, mutants, controls and page checks that the change can affect | About a minute. The session chooses |
| **Full** | The gates of pdd, and CI | Everything that the change can affect, from the base branch. All of it on `main` and once a week | None that counts here |

What the guards of this repository take, so the limits are real:

| Guard | A part | All of it |
| --- | --- | --- |
| Format, `ruff`, `pyrefly` | Less than 0.2 seconds for a file | |
| `semgrep` | 1.3 seconds for a file | 11 seconds |
| `clippy`, after a change | | 3 to 4 seconds |
| Copies in the driver | | 0.6 seconds |
| Tests of the driver | 2 seconds for two files of tests | 69 seconds |
| Proofs of the core | 5 seconds for one module | 10 seconds |
| Controls of stage 0 | | 43 seconds |
| Mutants of the core | About 10 seconds for one | Many minutes, on many machines |

**The limits hold themselves.** The list says for each guard how fast it is, and the hooks measure it. A quick guard that is too slow three
times is reported, with its time. Then it gets faster, or it moves to the focused guards. A hook that reaches its limit stops, lets the
session go on, and names the guards that did not finish. It never says that they passed.

**A focused run.** `pdd check --affected` lists the guards that the change can affect, with the last time of each, and runs those that fit
in a minute, the quickest first. It uses the same knowledge as proposal 0018: which files a guard reads, and which code uses which. For
tests it also uses a record of the code that each test ran. When it cannot tell, it says so and names more, not less. For example:

| The change | A focused run |
| --- | --- |
| One function of the driver | The tests that ran this function, and mutants of the changed lines only |
| One lemma of the core | The proof of its module |
| A gate | The controls of that gate |
| A pattern rule | Its good and bad examples, and the files that it is about |
| A questionnaire | The page check of that one page |

**A session knows its change best.** So it may choose fewer or other guards: `pdd check --only NAME`. It may also write a small check of its
own for the question that it has now, such as one input or one mutant. A small check that found a mistake becomes a permanent guard. Any
other one is deleted before the session ends. The brief says so, and asks the session to run a focused check after each step of its work,
and never the full one. Before a session ends, the hook names the affected guards that it did not run, once, and does not stop it.

**A quick or focused run is never evidence.** The session chose it, so it could leave out the guard that would fail. Only the full run
counts. When the full run fails on a guard that the focused run did not name, pdd records it, and the choice gets better.

One more hook of Claude Code refuses `--no-verify`, a skipped hook, and a write to a protected file. It says why.

**The hooks help, and the gate decides.** An agent can get around a hook on its own computer, so only the last two places count as evidence.

**What must differ from EBaMl.** pdd makes the commits of its sessions itself, with git hooks switched off. It also throws away the result
of a session when somebody changes the git hooks during a run. So the start hook installs git hooks only in a session that a person started.
Sessions of pdd get the hooks of Claude Code, and the gate.

**First a trial.** Nobody has checked here yet that these hooks run in a session started with `claude -p` and in a cloud session. That is
the first task. Where they do not run, the brief tells the session to run the same command, and the gate stays.

## Part 3: The checks

These are the tools for **this repository**. "Any language" below says how a project in another language gets the same aims.

| Aim | Rust | Python | TypeScript | Shell, workflows |
| --- | --- | --- | --- | --- |
| One format | `rustfmt` | `ruff format` | `oxfmt` | `shfmt` |
| All lint rules | clippy with every group, and the lints against crashes | `ruff` with `ALL` | `oxlint` with every group, and its rules that use types | `shellcheck`, `actionlint`, `zizmor` |
| Types | The compiler | `pyrefly` strict, with a type for every value | `tsc` strict (version 7, which was called `tsgo`) | |
| Unused code and dependencies | The compiler, `cargo machete` | `vulture` | `knip` | |
| Copied code | `jscpd` | `jscpd` | `jscpd` | |
| Who may use whom | A program that reads the `use` lines | `import-linter` | `oxlint` | |
| Design rules | `semgrep` and `disallowed-methods` | `semgrep` and banned libraries | `semgrep` | |
| Size of files and functions | clippy and a small program | `ruff` and the same program | `oxlint` and the same program | The same program |
| Docs of the code | `cargo doc` with warnings as errors | `ruff` | | |

**Our JavaScript becomes TypeScript.** It is 18 files, about 1,400 lines: scripts that check pages in a browser and record videos. Node runs
TypeScript directly from version 22.18, so nothing gets built, and users of pdd still need only Node. Strict types find 428 places today,
most of them only a missing type. The danger in these scripts is a forgotten `await`: the check then says "passed" before the page was
there. `oxlint` finds that with its rules that use types, in 0.3 seconds. `oxfmt` is still a beta, so its version is pinned, and Prettier
can take its place because it writes nearly the same format. The small script inside a questionnaire page stays JavaScript in a file of its
own, with its types in comments, because a browser reads it and the page is made without Node.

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

## For every project of pdd, in any language

pdd is a method, and a project can use any language. So **pdd knows aims, not tools.** The aims are the lines of the table in part 3. A
**language pack** says how one language reaches them.

A pack is one file, `.pdd/languages/NAME.toml`. It says which files belong to the language, and for each aim: the command for one file and
for all, the pinned version, the speed, how to read a finding, how an exception looks, and the command that fixes a finding by itself. Each
aim comes with two small examples: one that the tool must refuse and one that it must accept. The gates, the hooks, the numbers and `pdd
check --affected` read only the packs. No name of a language stands in the driver.

**Packs that come with pdd** start from this list. Each is tried with its examples before it goes in, so the list may change:

| Language | Format | Lint | Types | Unused code, layers |
| --- | --- | --- | --- | --- |
| Rust | `rustfmt` | clippy | Compiler | `cargo machete` |
| Python | `ruff` | `ruff` | `pyrefly` | `vulture`, `deptry`, `import-linter` |
| TypeScript, JavaScript | `oxfmt` | `oxlint` | `tsc` | `knip` |
| Go | `gofumpt` | `golangci-lint` | Compiler, `nilaway` | `deadcode`, `depguard` |
| Java | `google-java-format` | Error Prone | Compiler, NullAway | ArchUnit |
| Kotlin | `ktlint` | `detekt` | Compiler | Konsist |
| C# | `dotnet format` | Roslyn analyzers | Compiler, nullable types | ArchUnitNET |
| C, C++ | `clang-format` | `clang-tidy` | Compiler with warnings as errors, sanitizers | `include-what-you-use` |
| Swift | `swift-format` | SwiftLint | Compiler, strict concurrency | Periphery |
| Ruby | RuboCop | RuboCop | Sorbet | `packwerk` |
| PHP | PHP-CS-Fixer | PHPStan at its highest level | PHPStan | `deptrac` |
| Elm | `elm-format` | `elm-review` | Compiler | `elm-review` |
| Shell | `shfmt` | `shellcheck` | | |

**A language with no pack still works.** From the first day it gets what needs no pack: secrets, sizes, copies, commit messages, exceptions,
the project's own commands as gates, and part 1. `pdd check` names the missing pack. Then a session writes one: it looks for the best tool
for each aim, and shows the two examples of each to the gate. An aim that no tool of the language reaches stands in the pack as MISSING,
with the reason, so nobody thinks that it is checked. You see the pack in a pull request, and a good one can come back to pdd for everyone.

`pdd init` finds the languages of the project by its files, and writes the list, the settings, the rules and the gate `quality`, in their strict
form. A project that has tools for an aim keeps them and their settings: the pack then names those, and pdd adds what is missing. A project with
old code starts from its present numbers. The hooks of Claude Code come with the plugin. On GitLab the same list runs. `pdd update` brings new packs
and keeps the changes of the user.

**What this does not change:** units with proofs are for Rust only today (Verus). In other languages pdd gives the tasks, the gates, the
reviews, the guards and the tests with mutants, so a claim there is mostly SAMPLED. A second language for proofs, such as Dafny or Lean, is
a proposal of its own.

## How strong this is

| Claim | Target level | How |
| --- | --- | --- |
| A bug counts as closed only when every check accepted the wrong version before, and the guard rejects it now | PROVEN ON CODE | A small unit in the core. You confirm its rules in an interview |
| The driver gives this function the true results | SAMPLED ON CODE | Driver tests and negative controls |
| No new finding gets in, in each language with a pack | SAMPLED ON CODE | The two examples of each aim of each pack |
| A finding of the reviewer is a real bug | MISSING | An agent judges it. You see each guard in the pull request |
| The same mistake never comes back in another form | MISSING | A guard finds only the form that it names |

## What this costs

- **Time while a session works:** at most 5 seconds for each edit and 15 at the end. Everything slower is the choice of the session.
- **A mistake may show later.** What only a slow guard finds shows at the gate, unless the session ran that guard before.
- **Time in CI.** The list is one more job, at the same time as the others. Coverage and mutants of the driver are more. For each stored wrong version the guard runs once, so this
  grows. It gets shared among jobs, as the mutants are.
- **Sessions.** An escape needs one more session than a plain fix.
- **Cleaning.** About 2,100 findings, most of them small. The largest groups are types in Python (764), clippy (609), types in TypeScript (428)
  and ruff (254).

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. New gates in `.pdd/gates/` with their controls: `quality` and `escapes`. The language packs in `.pdd/languages/` with their examples.
2. In `pdd.toml` and its schema: the settings of these gates.
3. In `stage0/` and `.github/workflows/`: one job that runs the list here, weekly workflows for parts 5 and 6, a check of titles and
   messages, the coverage and the mutants, and the settings of Dependabot.
4. `prek.toml`, the settings of each tool, `.claude/settings.json`, `.claude/rules/`, the hooks in `plugin/`, `rules/`, the files with the
   numbers and `mutants/escaped/` join the protected files: an agent may add a rule or lower a number, and anything else needs you.
5. The entry of the new unit in `trusted.toml`.

## Order of the work

1. The format of the driver, before other work starts, because it touches almost every file. It needs nothing from this proposal.
2. The trial of the hooks. Then the list with its three speeds and `pdd check --affected`, for the files, secrets, workflows and Rust, with the numbers of today. From here on nothing
   gets worse, also while the build with many sessions goes on.
3. The interview and the unit for escapes, then the driver part. At the same time, the cleaning by small tasks. The lints against crashes come first.
4. Types and the other checks for Python. Then the change from JavaScript to TypeScript, and shell. Then the packs for other languages, one task for each.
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
| Every guard in the hooks, as in EBaMl | Each edit would wait for minutes. Then nobody gets quick feedback, and people look for a way around the hook |
| A focused run counts as evidence | The session that is checked would choose its own checks |
| Another list for each place | The lists drift apart, and a session passes in one place and fails in the next |
| One set of tools in the driver | pdd would work well only for the languages that we use, and each new one would need a release |
| Elm for our pages and scripts | Elm makes pages for a browser. It cannot start a browser, write files or record a video, and that is nearly all of our JavaScript. A project of a user in Elm gets a pack |
| `biome` for TypeScript | One tool for format and lint is simpler. But in a trial it found a forgotten `await` only on a function of our own, and missed the one on a call of the browser library. `oxlint` found both, because it asks the real type checker of TypeScript |
| JavaScript with types in comments everywhere | More text for the same check, and Node runs TypeScript directly now |
| Tools of EBaMl for BAML, notebooks, Nagini and Lean | This repository has none of these |
| The Python libraries of EBaMl (`attrs`, `structlog`, `msgspec`) | Our scripts use only the standard library, so a project can run them with nothing to install |

## Change History

- 2026-12-31: Draft. The owner asked in chat for the code quality setup of EBaMl, and said about the plan: "we need all of that proposal. ine
  thing to consider, their bug guarding is closer to tdd and should be adapted. the rest we need."
- 2026-12-31: The owner found the first text too thin: "type checking, dead code analysis, import linter, code duplication analysis, semgrep, etc etc...be
  more thorough stufying ebaml precommits and ci, it also seems like we're missing precommit and claude hooks that enfore running them". Parts 2 to
  7 are new or wider, and the complete list is a report of its own.
- 2026-12-31: The owner asked for more than EBaMl has: "fast things should always run in hooks, but for example, a full test suite shouldn't since
  it's slow and will make development insane without any quick feedback - however, claude can generally make a shorter quicker test for its speciric
  needs", and "this isn't just about unit tests, but more general guard running". Part 2 has three speeds now.
- 2026-12-31: The owner said that pdd "could it principle write any programming language [...] it's not limited to the languages used by pdd", and
  asked about TypeScript or Elm in place of JavaScript, with "oxfmt+tsgo". So the tools stand in language packs now, and our JavaScript
  becomes TypeScript.
- 2026-12-31: Accepted. The owner merged the pull request of this proposal, which said that merging approves it.
