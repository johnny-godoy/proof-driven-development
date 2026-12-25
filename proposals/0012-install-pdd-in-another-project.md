# Proposal 0012: Install pdd in another project

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-24), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Packaging" |
| Requires | For the release: the whole method (part 5) and the report of the real run. For the work: nothing |
| Supersedes | For the release, the limits of the first version in decision 0001 (no scheduler, no marketplace package) and decision 0002 (no template, a manual skills pack) |
| Touches the trust root | Yes: one job in `.github/workflows/`, and small changes in `.pdd/schemas/` (`pdd.toml` and the brief) with `.pdd/controls/` |

## Abstract

Today pdd runs only in this repository. This proposal makes it usable in another project in two installs: the driver, as
a Rust program, and a Claude Code plugin that holds the agents and helps you use them. This repository becomes the
marketplace that serves the plugin. The packaging is built now, piece by piece, and used here first. The first release
waits until pdd does the whole method.

## What stops this today

Tried on 2026-12-24 with `main` at `fb9c8d0`, in a new project with one gate, one task and a stand-in for `claude`:

| Step | Result |
| --- | --- |
| Install the driver with `cargo install --git`, on a computer path without Verus | Works, in 55 seconds. The proofs are checked in CI, and a normal Rust build ignores them |
| `pdd check` | Works |
| `pdd run` | Runs, but the brief names two files that the project does not have: the instructions of the agent (`.claude/agents/implementer.md`) and the schema of its result (`.pdd/schemas/result.schema.json`). A real session would have to guess both |
| The review | Skipped, with a warning, because the project has no `.claude/agents/reviewer.md` |
| `git status` after the run | Shows the driver's own files, because nothing told the project to ignore them |
| A plugin and a marketplace file in the layout below | `claude plugin validate --strict` passes for both |

## The slice

### 1. The driver takes the agent files from the plugin

The plugin holds one agent file for each position, as the method says. `claude plugin list --json` prints the folder and
the version of each installed plugin, so the driver asks there. Tried on 2026-12-24 with Claude Code 2.1.358: the folder
has both agent files.

- When a run starts, the driver reads the agent files once and puts a copy next to each brief, in the `.pdd/` directory
  of the worktree, which it never commits. So a plugin update in the middle of a run changes nothing, and a session needs
  no access outside its worktree.
- The receipt records the version of the plugin under its tool versions and the hash of the agent file under its input
  hashes, so you can tell which instructions produced a change. Its fields stay the same, because they are frozen.
- A project can replace an agent file with its own `.claude/agents/<position>.md`. The driver takes that one from the
  base commit, so a session cannot change the instructions of its reviewer.
- With no plugin, or a version that the driver does not support, the run stops before any session and says what to
  install. A review is then never skipped by accident. To turn it off, a project writes `reviewer = false` under
  `[review]` in `pdd.toml`, and the driver says "NOBODY REVIEWED THIS CHANGE", as today.
- The result schema stays in the driver, which checks results with it, and the driver writes it next to the brief.

In this repository, the plugin is the directory `plugin/`, and `pdd.toml` can name a directory in place of an installed
plugin. The driver reads that directory from the base commit too. Then tests need no `claude`, and a change of an agent
file is tried before others get it. The two files move there from `.claude/agents/`.

### 2. `pdd init`

It prepares a project, and changes no file that exists:

- `pdd.toml` with a retry budget, your time zone, one session at a time and the command for `claude`
- one gate for the project's tests, with one negative control. You name the test command:
  `pdd init --test "cargo test"`. The control is a copy of the project in which the tests must fail, so `init` asks for a
  file that breaks them, and it runs the control once. A gate that does not reject its control is not written
- the lines for `.gitignore`

It then runs `pdd check` and prints the next step. When a file exists, it prints what it would have written.

### 3. The plugin

One directory, `plugin/`, with a version in `plugin.json`. It holds the agent files of part 1 and these skills. Each
later step of the method adds its agent file and its skill here:

| Skill | What it does |
| --- | --- |
| `/pdd:setup` | Checks that `pdd` and its version are there, says how to install it, and helps you choose the test command and the negative control for `pdd init` |
| `/pdd:task` | Turns what you want into one or more operation files, with narrow `outputs`, and runs `pdd check` |
| `/pdd:run` | Runs `pdd run` and explains how each operation ended |
| `/pdd:answer` | Shows an open question or a finding, asks you, and writes the answer file |

The skills give no approval. They write files and call the driver, and you still read, commit and merge.

The hooks of the method (guard the write paths, refuse to stop without a result) come before the release. The driver
already refuses both after a session, so the hooks save wasted sessions and are not the check itself.

### 4. This repository is the marketplace

`.claude-plugin/marketplace.json` lists one plugin, `pdd`, at `./plugin`. A user then types:

```
/plugin marketplace add johnny-godoy/proof-driven-development
/plugin install pdd@proof-driven-development
```

The repository is already public with the MIT license, so nothing changes in who can read it.

### 5. The first release waits for the whole method

`spec/coverage.toml` lists the 915 rules of the method, and says for each one how it is to be checked or why it is left
out. So "the whole method" has a measure. The first release needs all of these:

- **No rule is left out because of the scope of the first version.** Today 63 are, most of them
  about the scheduler and estimates, and a few about the template and seeded review. The other reasons for leaving out a
  rule stay: advice to projects, repeats, and rules about a verifier that pdd does not use.
- **Each other rule has its check**, and the check runs. The file does not say today which checks exist, so a
  script must first count them. Each report can then say how many are left.
- **The driver runs the full loop on a unit of this repository**: spec, statements, mutants, kill, freeze, code and
  proofs, review and questionnaire. Today an agent session does the steps before the code by hand, with scripts.
- **A second project does the same** from the README alone, starting from the template.

The parts still to build, each with its own proposal:

| Part | What is missing |
| --- | --- |
| The full loop in the driver | Agent files for the other positions, their operations and gates, mutants as operations, and the freeze |
| Work that changes its own plan | The repairs, splits of a unit, and deferrals that come back when due |
| The scheduler | The solver, your working hours, estimates with ranges, night work |
| Questions and reports | Questionnaires and reports that the driver sends, blockers first |
| Isolation | A fresh clone or a sparse checkout for each session, limited network, the hooks |
| Evidence | The release manifest, an independent rebuild, signatures from CI, protected branches |
| Tests of the prompts | Recorded tasks for each position. 71 rules name this as their check, more than any other outside the proofs |
| The template and the skills pack | The engineering standard that projects pull, and a dependency on a Verus skills pack |

A release is a tag, `v0.1.0`, on a commit of `main` where every CI job passed. The driver and the plugin each have their
own version, as the method says, and the driver names the plugin versions that it supports. Users install from the tag:

```
cargo install --locked --git https://github.com/johnny-godoy/proof-driven-development --tag v0.1.0 pdd-driver
```

`CHANGELOG.md` says what changed. The tag needs your approval each time, because it is what others run.

Until then stage 0 stays the gate, because `CLAUDE.md` lets pdd build itself only from its first release on. The
marketplace file is added last: once it is on `main`, anyone can install the plugin, released or not.

## What the README must say

- **What a session can reach.** Today a session can run any code with your rights. The text follows what the isolation
  part really gives by then.
- **What it does not guarantee.** A project gets "PROVEN ON CODE" only where one of its own gates is a verifier.
- **It runs on Linux and macOS**, and needs git, Rust, `sh`, `ps` and Claude Code with a sign-in. macOS is untested until
  someone runs it there.
- It uses your subscription through the `claude` command, within its terms.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| In a new project, a session gets instructions and a schema that exist, and a review runs | SAMPLED ON CODE | A driver test in a repository that has neither |
| `pdd init` changes no file that exists, and writes no gate that accepts its own negative control | SAMPLED ON CODE | Driver tests |
| The plugin and the marketplace file have the format that Claude Code expects | SAMPLED | `claude plugin validate --strict` in CI |
| The driver refuses a plugin version that it does not support | SAMPLED ON CODE | A driver test with an old and a new version |
| No rule of the method is left out because of the first version's scope, and each check exists | SAMPLED | A script on `spec/coverage.toml`, with a negative control |
| A person can go from nothing to a merged change by following the README | MISSING until done | You or another person does it once, before the tag, and a report records it |

The packaging needs no new unit for the core, because nothing in it decides whether work counts. The parts still to build
may need one, and their proposals say so.

## Changes to the trusted base

Accepting this proposal approves these, and each lands in the pull request that needs it:

1. `.github/workflows/stage0.yml`: one job that validates the plugin, and later the marketplace file, with a pinned
   version of Claude Code. It needs no sign-in and no secret.
2. `.pdd/schemas/`: in `pdd.toml`, `reviewer` under `[review]` and the plugin directory; in the brief, the text that says
   where `agent_file` and `result_schema` are. Each with its controls in `.pdd/controls/`.

## Order of the pull requests

Now:

1. `plugin/` with the two agent files, and the driver that reads them from the plugin (part 1), with the CI job.
2. `pdd init` (part 2).
3. The four skills (part 3).

Then the parts in the table above, each with its own proposal, the full loop first.

Last: the README, the changelog, the marketplace file, and the tag with your approval.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Release now, with only the tasks and gates that work today | The owner decided on 2026-12-24 to wait: a first release does the whole method |
| Put the agent files in the driver | The first draft said that the driver cannot find a plugin's files. That was wrong, and the method puts them in the plugin |
| Ship a compiled program with each release | Faster to install, but it needs a build job that can publish, signed files and one file for each kind of computer. `cargo install` takes a minute. Later, when someone has no Rust |
| Put the driver inside the plugin, so that there is one install | The method rejects one install that holds everything: the gates must also run in CI and at night, without Claude Code |
| Submit the plugin to Anthropic's directory | It has a review of its own, and people would find it before anyone but you has tried it. Your own marketplace needs no permission |
| Copy the agent files into each project at `pdd init` | Each project would keep old instructions for ever. A project that wants its own can still write them |

## Open Issues

1. The name `pdd` is short, and another project may use it for a command or a plugin. The plugin is safe, because its full
   name has the marketplace in it. The command `pdd` could clash with another program of the same name.
2. A plugin update and a driver update are two steps for the user. The driver says so when the versions do not fit.
3. The format of `claude plugin list --json` is not documented as stable. The driver stops with a clear message when it
   cannot read it, and the CI job with the pinned version shows a change before the pin moves.
4. Updates of a plugin from your own marketplace are not automatic unless the user turns that on.

## Sources

Read on 2026-12-24: [Create a marketplace](https://code.claude.com/docs/en/plugins/create-marketplace),
[Plugin manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference),
[Host and maintain a marketplace](https://code.claude.com/docs/en/plugins/host-marketplace) and
[Plugin loading reference](https://code.claude.com/docs/en/plugins/loading).

## Change History

- 2026-12-24: Draft. The owner asked for it in chat ("start the marketplace package proposal").
- 2026-12-24: After the owner's answer ("we need to wait for all methods for release. why cant the driver find plugin
  files?, the rest spunds good"): the release waits for the whole method, and the agent files are in the plugin.
- 2026-12-24: Accepted by the owner in chat ("Yes, accept it"), with the CI job and the changes to the two schemas.
- 2026-12-24: Part 1 is built. The table in `pdd.toml` is `[plugin] directory`. The agent files of the project and of
  that directory come from the commit `HEAD` when the run starts. The reviewer gets its file from there too, and not from the
  older base commit of the operation. The log names the reviewer's agent file, and the receipts name the worker's.
- 2026-12-25: Correction after an independent review. Section 1 says that a session cannot change the instructions of its
  reviewer. That holds for the files in the commit. It does not hold for an installed plugin, because a session has the
  rights of the user. The driver notices such a change while it runs, and then no result of that run counts. It does not
  notice a change between two runs, other than by the hash in the log. A sandbox for the sessions closes this gap.
- 2026-12-25: Part 2 is built. The command is
  `pdd init --test COMMAND --broken FILE --as PATH --says TEXT [--time-zone NAME]`. The control holds only FILE and TEXT.
  The gate makes the copy of the project each time it runs, so the copy never gets old. TEXT must be in the output of the
  tests, so that a failure for another reason, such as a missing program, does not count as a rejection. `init` tries the
  gate in a fresh clone of the commit `HEAD`, where the tests must pass. In the copy of the project they must also pass
  without FILE, so FILE is the only reason when they fail.
- 2026-12-26: Part 3 is built. `pdd --version` is new, because `/pdd:setup` needs it. Only the user starts `/pdd:run`, because
  a run uses their subscription. A driver test compares the examples, commands and names in the skills with the program.
  `pdd run` now refuses a gate file that is not in the commit `HEAD`, because sessions would work for nothing.
  What Claude makes of a skill is not tested by a machine yet: that is the part "Tests of the prompts".
