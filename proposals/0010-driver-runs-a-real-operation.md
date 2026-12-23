# Proposal 0010: The driver runs a real operation, with a reviewer and answers

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-22), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Requires | Proposal 0009 (the first slice), decisions 0004, 0007 and 0008 |
| Touches the trust root | Yes: `.pdd/schemas/`, `.pdd/gates/`, `.pdd/controls/`, `trusted.toml` and one line in `.github/workflows/stage0.yml` |

## Abstract

The first slice runs one operation against a stub, and every operation ends in a block. This slice makes the loop
usable on this repository: an operation says what to do, the gates run from a copy that the agent cannot change, a
reviewer session reads the change, and `pdd answer` lets the owner answer a block. An operation can then reach Done. It
ends with the recorded real run that proposal 0009 still owes. It completes step 3 of the work order for one worker and
one reviewer; the method's other positions and the orchestrator come after it.

## Why now

`reports/2026-12-22-driver-first-slice.md` lists what stops a real run today: no task in the brief, no gate files, a
gate that the checked agent can replace, a crashed gate that looks like a rejection, no reviewer, and no way out of a
block.

## The second slice

### 1. An operation file says what to do

`plan/operations/<id>.toml`, checked against a new schema:

```toml
id = "receipt-tool-versions"
kind = "driver-code"
position = "implementer"
task = "Fill the tool_versions field of each receipt from a version command in the gate file."
inputs = ["driver/src/gates.rs", "driver/src/receipts.rs"]
outputs = ["driver/"]
```

`pdd run receipt-tool-versions` reads it. The brief gains `task`, `outputs` and, after a block, `answer`. The driver
starts only from an operation file that is committed on the base branch, so a session cannot write its own task.

`outputs` lists the paths that the session may change. After the session, the driver compares the changed paths of the
branch with it. A change outside `outputs` makes the result invalid, and the operation blocks.

### 2. Gates run from the approved copy

- A gate command may use `{base}`, the path of a clean checkout of the base commit that the driver makes for the run.
  A gate file must name each repository script through `{base}`, and the driver stops at start when it does not.
  A session cannot reach the approved gate by a change on its branch.
- Exit code 0 is pass and 1 is fail. **Every other code is unknown**, so a gate that crashes on its control is broken,
  and the core rejects it. This replaces "any other code is fail" in proposal 0009, step 3.
- The driver keeps the last part of a gate's output and puts it in the failure log of the next brief.

A gate can still execute code of the branch, for example its tests. That code can write files, so `{base}` is made
again for each gate, outside the repository.

### 3. Gate files for this repository

| Gate | Command, in short | Negative controls |
| --- | --- | --- |
| `stage0-fast` | `{base}/stage0/run.py` with the gates frozen, method-commit, axioms and diff | One for each of the four gates |
| `stage0-verify` | `{base}/stage0/run.py --gate verify` | A proof that fails, a proof shortcut |
| `driver-tests` | `cargo test --locked -p pdd-driver` | A failing driver test |

A small wrapper script builds the git repository that a stage 0 control needs, as `stage0/selftest.py` does now, and
turns a crash into exit code 2. The mutant gates stay in CI, because they take too long for each attempt. The new file
`pdd.toml` sets the retry budgets: 2 for `driver-code`, as in the method's example for code.

### 4. A reviewer session

When every gate passes, the driver starts a second session in the position `reviewer`, in a fresh clone of the commit
that the gates passed, with no history. It gets the change, the task and the source, never the implementer's notes. It
returns findings in the result file.

- No findings and a valid result: the fact "every finding has a disposition" is true, and the core moves the operation
  to Done.
- One or more findings, an invalid result or a timeout: the fact is false, and the operation blocks for the owner.

The method starts CI and the reviewer together. This slice starts the reviewer after the gates, so that a change that
fails a gate costs no review session.

### 5. `pdd answer` takes an operation out of a block

`pdd answer FILE` reads a TOML file with the operation, the phase of the block, the answer text and one disposition for
each review finding: accepted, rejected with the clause that allows the behavior, or deferred with a reason and a due
date. The core gets the event "Answer or repair applied" with that phase, so an answer to an old block is dropped.

After a valid answer the operation goes to Ready, and a new session starts with the answer in its brief. The reviewer of
the next attempt gets the earlier dispositions and is told not to report those findings again. Any finding that it does
report counts as new. The driver never compares the text of two findings.

### 6. Where a new attempt starts

A new attempt after a retry or an answer starts from the last commit of the operation's branch, not from the base.
Today it starts from the base, so each retry loses the earlier work. The session is still fresh, as the method asks:
only the code carries over.

### 7. What Done does

Done means that the gates passed and the reviewer has no open finding. The driver does not push or merge: it prints the
branch, and the owner's merge lands it, as `CLAUDE.md` says for this repository.

### 8. The real run

The operation `receipt-tool-versions` above: small, useful, and in no trusted path. It needs `claude` signed in, so it
runs on the owner's computer, or in a cloud environment that the owner signs in. `pdd.toml` gives the session permission
to edit files and to run `cargo` and `python3`, and nothing else. The report records the log, the receipts, the time
and each block.

## What is proved

The new checks decide whether an operation may move, so they go in the verified core, not in the driver. They are
unit 5, `facts`:

| Claim | Target level | How |
| --- | --- | --- |
| "Every finding has a disposition" is true exactly when the reviewer of the live phase gave a valid result with no findings | PROVEN ON CODE, given the phase that the driver hands in | Unit 5 |
| "Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition | PROVEN ON CODE, given the parsed answer | Unit 5 |
| A changed path is allowed exactly when it is in `outputs` or below a directory of it | PROVEN ON CODE, given the list of changed paths from git | Unit 5 |
| The gates come from the base commit | SAMPLED ON CODE | The case from the report: a session replaces the gate script, and the gate still rejects the change |
| A gate that crashes on its control is broken | SAMPLED ON CODE for the exit code, PROVEN ON CODE for the verdict | A control where the script is missing |
| The reviewer never sees the implementer's notes | SAMPLED ON CODE | A test on the reviewer's brief and clone |

Unit 5 goes through the full loop: spec, statements, mutants, a questionnaire on its open choices, and the freeze.

## Changes to the trusted base

Accepting this proposal approves these, and each lands in the pull request that needs it:

1. `.pdd/schemas/`: new schemas for an operation file and an answer, and the new fields of the brief.
2. `.pdd/gates/` and `.pdd/controls/`: the three gates of part 3, and controls for the new schemas.
3. `trusted.toml`: a floor of mutants for unit 5, set from its first full run.
4. `.github/workflows/stage0.yml`: one line for unit 5 in the matrix of the `unit` job.

## Order of the pull requests

1. The gate runner: `{base}`, the exit codes, the output in the failure log. This closes the two problems of the report.
2. The operation file, the brief, `pdd.toml` and the three gates.
3. Unit 5, through the full loop. It can run in parallel with 1 and 2.
4. The reviewer session, `pdd answer`, and the start of a new attempt.
5. The real run and its report.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Hash the gate scripts and stop when the worktree's copy differs | It also stops an operation whose job is to change a gate, and it misses a script that the gate imports. A clean checkout covers both |
| Let the driver match a new finding to an earlier disposition by its text | A model words the same finding differently each time. A wrong match would hide a real finding |
| The implementer proposes the dispositions, as the method says | It needs the orchestrator to route them and an evidence check for each form. In this slice the owner gives them; the next one adds the implementer's proposal |
| The orchestrator in this slice | It repairs a plan with several operations. With one operation, the owner's answer does the same job |
| An API key, so that the run works in the cloud container | API prices, not the owner's subscription (proposal 0009) |

## Open Issues

1. **A sandbox for the session.** A session has the owner's user rights: the permission list in `pdd.toml` limits its
   tools, but `cargo` and `python3` can run any code. A session could change the driver's own files; the driver
   detects a change under `plan/` and in the main checkout, and nothing else. Until a sandbox exists, run only tasks
   that you wrote.
2. Runtime files of `plan/` stay out of git in this slice. The method keeps `events.jsonl` in git; that comes with the CI
   signature and the protected branch (proposal 0005).
3. An accepted finding should start a new statement, not only a fix (the method, "The review loop"). In this slice the
   owner writes that operation by hand.

## Change History

- 2026-12-22: Draft.
- 2026-12-22: Accepted by the owner in chat ("Accept proposal 0010").
- 2026-12-23: Decision 0009 changes four points, by the owner's answers to questionnaire 0010. An operation with no
  reviewer may become Done. An answer needs a text only when the block has no findings. The base commit, not a final `/`,
  says whether an output is a directory. A link or a submodule is allowed inside an allowed directory.
- 2026-12-23: The owner approved, in chat, two settings that the list of changes to the trusted base did not name:
  `[humans.owner] time_zone` and `[review] max_deferral_days` in `.pdd/schemas/pdd.schema.json` ("approved and merged").
  Parts 1 to 4 of the order are merged. Part 5, the real run, is open.
