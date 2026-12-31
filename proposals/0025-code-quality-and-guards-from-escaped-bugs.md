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
it. This proposal brings all of it that fits, for this repository and for every project of pdd.

One part is adapted. In EBaMl a bug fix ships with a test that fails on the old code. In pdd a bug that got through is more than a missing
test: it is **a wrong version that every check accepted**, so a mutant that survived. pdd keeps that version, and the work is done only when
the strongest possible check rejects it.

## What changes for you

| When | Today | Then |
| --- | --- | --- |
| The reviewer finds a bug | A session fixes it, and the same mistake can come back elsewhere | A check rejects this mistake from now on, and pdd has looked for it in the rest of the code |
| pdd meets an input that nobody thought of | It can stop with a line for programmers | It cannot: code that could do this is refused, or says why it is safe |
| You read the code | Each session writes in its own style | One format, small files, and a reason beside each exception |
| You start a project with pdd | It gets the gates, and no linter | It gets the strict tools of its languages. An old project starts from what it has, and can only get better |

## What was measured

On the driver and the scripts, on 31 December 2026:

| Check | Result |
| --- | --- |
| clippy with the groups `pedantic` and `nursery`, and the lints against crashes | 609 findings. 138 are list accesses that can crash, 24 are `unwrap` or `expect` |
| rustfmt at 120 columns | Changes 49 files of the driver and none of the core |
| ruff with its default rules | 254 findings |
| Files of more than 800 lines | 2: `operation.rs` (1306) and `run.rs` (1109) |
| semgrep on the Rust code | 11 seconds for three trial rules. It cannot read some lines of the proofs |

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

## Part 2: Linters at their strictest

- **Rust:** `rustfmt`, clippy with `all`, `pedantic`, `nursery` and `cargo`, and the lints against crashes: no `unwrap`, `expect`, `panic`,
  unchecked list access or lossy conversion. `rustdoc` without warnings. `unsafe` stays forbidden.
- **Python:** `ruff` with all rules and its format, complete types with a type checker, and a search for unused code.
- **JavaScript, shell and workflows:** `biome`, `shellcheck`, `actionlint` and `zizmor`.
- **The proved core** gets the same, except where a proof already answers the lint. That exception stands once, with its reason.

**From many findings to none.** A file holds the number of findings for each rule and file. A change may lower a number and never
raise one. A rule with no finding left becomes an error for good. So the tools count from the first day, and the cleaning is many small
tasks that run at the same time.

## Part 3: Design rules

- **Pattern rules** in `rules/`, run by semgrep, each with a good and a bad example. The first ones come from bugs that this
  repository had. Part 1 adds the others. Semgrep cannot read all proof code, so the core keeps the axiom gate for that.
- **Size:** a file has at most 800 lines before its tests, and a function 100.
- **Layers:** which part of the driver may use which, checked by a program. Only named files may start other programs or write files.
- **Copies:** a search for copied code, and one place for each shared function.
- **Names:** no single letters and no empty names such as `tmp` or `val`, outside of short closures and proofs.

## Part 4: Honest exceptions

An exception to any tool stands beside its line and says why the code cannot change. In Rust it is `#[expect(…, reason = "…")]`, which
fails when the cause is gone. A program checks each tool's form, refuses an empty reason, and fails when one cause has more than three exceptions,
because then the cause needs one fix.

## Part 5: Dependencies, secrets and releases

- A check for known security holes and licenses, `cargo deny` for Rust. It runs each week too, because a new hole needs no change of ours.
- New versions of dependencies wait seven days, except for a security fix.
- A search for secrets in each change.
- A line for the changelog with each change that a user sees, and a check that finds a broken promise of the commands and files of pdd.

## Part 6: Tests that would notice

- The lines that a change adds to the driver have tests, measured in CI. The number for old code only rises, as in part 2.
- Code mutants for the driver, on the changed lines only. Today only the proved core has them. A survivor is an escape, so part 1 takes it.

## For every project of pdd

`pdd init` looks at the languages of the project, says which tools it found, and writes one gate `quality` with the strict settings. A project
with old code starts from its present numbers. Part 1 works in every language, because it needs only the tests and the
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

- **Time in CI.** The linters are one more job, at the same time as the others. For each stored wrong version the guard runs once, so this
  grows. It gets shared among jobs, as the mutants are.
- **Sessions.** An escape needs one more session than a plain fix.
- **Cleaning.** About 900 findings, most of them small.

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. New gates in `.pdd/gates/` with their controls: `format`, `quality`, `rules`, `exceptions` and `escapes`.
2. In `pdd.toml` and its schema: the settings of these gates.
3. In `stage0/` and `.github/workflows/`: one job that runs them here, a weekly workflow for part 5, and the coverage and mutants of part 6.
4. `rules/`, the files with the numbers and `mutants/escaped/` join the protected files: an agent may add a rule or lower a number, and anything
   else needs you.
5. The entry of the new unit in `trusted.toml`.

## Order of the work

1. The format of the driver, before other work starts, because it touches almost every file. It needs nothing from this proposal.
2. The gates `format` and `quality` for Rust, with the numbers of today. From here on nothing gets worse.
3. The interview and the unit for escapes, then the driver part. At the same time, the cleaning by small tasks. The lints against crashes come first.
4. Pattern rules, sizes, layers and exceptions. Then `run.rs` and `operation.rs` get smaller, which also lets more tasks run at once.
5. Python and the other languages.
6. Dependencies, secrets, coverage and the mutants of the driver.

Each step brings its part for the users of pdd in the same or the next pull request.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| A test that fails first, written by the session that fixes the bug | It writes a check that fits its own fix, and nobody shows that the other checks missed the bug |
| All findings fixed before the tools count | New findings would come in during the weeks of cleaning |
| A sentence for each bug in the instructions of the agents | The list grows, and nothing fails when an agent forgets it |
| Rules that an agent writes and turns on alone, in every project | A wrong rule stops good work. Each rule reaches you in the pull request |
| Tools of EBaMl for BAML, notebooks, Nagini and Lean | This repository has none of these |
| The Python libraries of EBaMl (`attrs`, `structlog`, `msgspec`) | Our scripts use only the standard library, so CI has nothing to install that could change its results |

## Change History

- 2026-12-31: Draft. The owner asked in chat for the code quality setup of EBaMl, and said about the plan: "we need all of that proposal. ine
  thing to consider, their bug guarding is closer to tdd and should be adapted. the rest we need."
