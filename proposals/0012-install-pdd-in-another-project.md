# Proposal 0012: Install pdd in another project

| Header | Value |
| --- | --- |
| Status | Draft |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-24), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Packaging" |
| Requires | The report of the real run (proposal 0011, part 4 of the order) before the first release, not before the work |
| Touches the trust root | Yes: one job in `.github/workflows/`, and small changes in `.pdd/schemas/` (`pdd.toml` and the brief) with `.pdd/controls/` |

## Abstract

Today pdd runs only in this repository. This proposal makes it usable in another project in two installs: the driver, as a
Rust program, and a Claude Code plugin that helps you use it. This repository becomes the marketplace that serves the
plugin. The first release, 0.1.0, ships what works today: tasks done by agents, with gates that the agents cannot change.
It does not ship the proof steps of the method, and it says so.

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

### 1. The driver brings its own instructions and schemas

The driver holds the two agent files and the result schema inside the program. It writes them next to the brief, in the
`.pdd/` directory of the worktree, and never commits them.

A project can replace an agent file with its own `.claude/agents/<position>.md`. The driver takes that one from the base
commit, not from the worktree, so a session cannot change the instructions of its reviewer. This is already the rule for
the reviewer today.

So a review always runs. To turn it off, a project writes `reviewer = false` under `[review]` in `pdd.toml`, and the
driver then says "NOBODY REVIEWED THIS CHANGE", as today.

### 2. `pdd init`

It prepares a project, and changes no file that exists:

- `pdd.toml` with a retry budget, your time zone, one session at a time and the command for `claude`
- one gate for the project's tests, with one negative control. You name the test command:
  `pdd init --test "cargo test"`. The control is a copy of the project in which the tests must fail, so `init` asks for a
  file that breaks them, and it runs the control once. A gate that does not reject its control is not written
- the lines for `.gitignore`

It then runs `pdd check` and prints the next step. When a file exists, it prints what it would have written.

### 3. The plugin

One directory, `plugin/`, with a version in `plugin.json`. It holds skills only:

| Skill | What it does |
| --- | --- |
| `/pdd:setup` | Checks that `pdd` and its version are there, says how to install it, and helps you choose the test command and the negative control for `pdd init` |
| `/pdd:task` | Turns what you want into one or more operation files, with narrow `outputs`, and runs `pdd check` |
| `/pdd:run` | Runs `pdd run` and explains how each operation ended |
| `/pdd:answer` | Shows an open question or a finding, asks you, and writes the answer file |

The skills give no approval. They write files and call the driver, and you still read, commit and merge.

The agent files stay in the driver, not in the plugin. Both would need the same version, and the driver cannot find a
plugin's files: Claude Code copies them to a directory that changes with each version. This differs from the method, which
puts the agent files in the plugin; see "Differences from the method".

### 4. This repository is the marketplace

`.claude-plugin/marketplace.json` lists one plugin, `pdd`, at `./plugin`. A user then types:

```
/plugin marketplace add johnny-godoy/proof-driven-development
/plugin install pdd@proof-driven-development
```

The repository is already public with the MIT license, so nothing changes in who can read it.

### 5. A release

A release is a tag, `v0.1.0`, on a commit of `main` where every CI job passed. The driver, `plugin.json` and the tag have
the same version, and a script checks this. Users install the driver from the tag:

```
cargo install --locked --git https://github.com/johnny-godoy/proof-driven-development --tag v0.1.0 pdd-driver
```

A file `CHANGELOG.md` says what changed. `README.md` says what pdd is, how to start, and what it does **not** do. The tag
needs your approval each time, because it is what others run.

From then on, the last release builds the next one, as `CLAUDE.md` says under "bootstrap", and stage 0 checks the result.

## What the README must say

- **It is not a sandbox.** A session can run any code with your rights. Run only tasks that you wrote.
- **It is not the whole method.** Release 0.1.0 has no step that writes a spec, statements or mutants. In this repository
  those steps are scripts and agents that an agent session runs by hand. A project gets the levels that its own gates
  give, and "PROVEN ON CODE" only when one of those gates is a verifier.
- **It runs on Linux and macOS**, and needs git, Rust, `sh`, `ps` and Claude Code with a sign-in. macOS is untested until
  someone runs it there.
- It uses your subscription through the `claude` command, within its terms.

## Differences from the method

| The method says | Here | Why |
| --- | --- | --- |
| The plugin has the agent files | The driver has them | The driver starts the sessions and must find the files. One version, not two that can differ |
| The plugin has hooks that guard write paths and refuse a stop without a result | Later | The driver already refuses both after the session. A hook would only save a wasted session, and we do not know yet how often that happens. The real run will tell |
| The plugin depends on a skills pack for the verifier | Later, with the proof steps | Nothing in 0.1.0 uses a verifier. Decision 0002 already makes this a manual step |
| A project template | Not in the first version | Decision 0002: "No template" |

The first row changes a sentence of the method. If you accept it, I propose the new text for `docs/method.md` in its own
pull request.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| In a new project, a session gets instructions and a schema that exist, and a review runs | SAMPLED ON CODE | A driver test in a repository that has neither |
| `pdd init` changes no file that exists, and writes no gate that accepts its own negative control | SAMPLED ON CODE | Driver tests |
| The plugin and the marketplace file have the format that Claude Code expects | SAMPLED | `claude plugin validate --strict` in CI |
| The versions of the driver, the plugin and the tag are the same | SAMPLED | A script with a negative control, in CI |
| A person can go from nothing to a merged change by following the README | MISSING until done | You or another person does it once, before the tag, and a report records it |

There is no new unit for the core: nothing here decides whether work counts.

## Changes to the trusted base

Accepting this proposal approves these, and each lands in the pull request that needs it:

1. `.github/workflows/stage0.yml`: one job that validates the plugin and the marketplace file with a pinned version of
   Claude Code, and compares the versions. It needs no sign-in and no secret.
2. `.pdd/schemas/`: `reviewer` under `[review]` in `pdd.toml`, with controls in `.pdd/controls/`; and in the brief, the
   text that says where `agent_file` and `result_schema` are.

## Order of the pull requests

1. The driver brings its instructions and schemas (part 1).
2. `pdd init` (part 2).
3. The plugin, the marketplace file and the CI job (parts 3 and 4).
4. `README.md`, `CHANGELOG.md` and the version check (part 5).
5. The tag `v0.1.0`: only after the report of the real run, the walk through the README, and your approval.

Parts 1 to 4 do not wait for the real run.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Wait until the proof steps are in the driver, and release the whole method | That is months of work with no user. The driver is useful without them, if the README is honest |
| Ship a compiled program with each release | Faster to install, but it needs a build job that can publish, signed files and one file for each kind of computer. `cargo install` takes a minute. Later, when someone has no Rust |
| Put the driver inside the plugin, so that there is one install | The method rejects one install that holds everything: the gates must also run in CI and at night, without Claude Code |
| Submit the plugin to Anthropic's directory now | It has a review of its own, and people would find it before anyone but you has tried it. Your own marketplace needs no permission |
| Copy the agent files into each project at `pdd init` | Each project would keep old instructions for ever. A project that wants its own can still write them |

## Open Issues

1. The name `pdd` is short, and another project may use it for a command or a plugin. The plugin is safe, because its full
   name has the marketplace in it. The command `pdd` could clash with another program of the same name.
2. A plugin update and a driver update are two steps for the user. `/pdd:setup` compares the versions and says so.
3. Updates of a plugin from your own marketplace are not automatic unless the user turns that on.

## Sources

Read on 2026-12-24: [Create a marketplace](https://code.claude.com/docs/en/plugins/create-marketplace),
[Plugin manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference),
[Host and maintain a marketplace](https://code.claude.com/docs/en/plugins/host-marketplace) and
[Plugin loading reference](https://code.claude.com/docs/en/plugins/loading).

## Change History

- 2026-12-24: Draft. The owner asked for it in chat ("start the marketplace package proposal").
