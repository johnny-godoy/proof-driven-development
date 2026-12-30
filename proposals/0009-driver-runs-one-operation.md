# Proposal 0009: The driver runs one operation end to end, on the verified core

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-20), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Requires | Proposals 0002, 0005 and 0007 (units 1 to 3), decisions 0006 and 0007 (the driver's duties) |
| Touches the trust root | Yes: new steps in `.github/workflows/stage0.yml`, the JSON schemas in `.pdd/schemas/` and the first gate files in `.pdd/gates/`, with their negative controls in `.pdd/controls/` |

## Abstract

Units 1 to 3 proved the decisions of the single-unit loop: what an event does to an operation, the receipt chain, and
the gate plan. Nothing runs them yet. This proposal builds the driver that does: it reads `pdd.toml` and the gate
files, checks them against their schemas, starts a worker session for one operation, runs the gates, writes the
receipts, and moves the operation through the state machine. Each decision is a call to a verified function. The
driver is written in Rust, so it calls the core in the same process, and the build verifies the exact source that it
compiles. This answers the open issue "how the driver calls the verified core" (proposal 0007, open issue 1). It is
step 3 of the work order: a single-unit loop end to end.

## What the method asks

`docs/method.md`, "Running it on Claude Code" and "The deterministic parts":

- "Run the method with a driver program that starts Claude Code sessions, not inside one long conversation. The driver
  keeps the state machine and the plan in files" (R-0403, R-0404).
- "The driver, not an agent, creates worktrees, runs linters and gates, computes hashes, writes receipts, pushes
  branches" (R-0405).
- The driver is "Python on the Claude Agent SDK, or a loop over `claude -p --output-format json`" (R-0407).
- "Each worker session gets a brief", "It ends by writing a result file in that schema", "The driver never parses
  prose" (R-0418, R-0390, R-0420).
- "The driver appends each event to `events.jsonl`" and "tags each event with the session or CI run it comes from, and
  drops an event from an older session or CI run before it reaches the state machine" (R-0421).
- "Every gate writes a receipt" and "Append each receipt to `events.jsonl` with the hash of the previous entry"
  (R-0439, R-0440).
- "The driver is a small interpreter", and "A file that fails its schema stops the driver before any agent starts"
  (R-0452, R-0487).

Decision 0006 gives the driver three duties for receipts, and decision 0007 gives it three for gates. Each one is a
test of this proposal (the table "What is proved").

## How the driver calls the core

`cargo verus build` verifies a crate and then compiles it with the normal Rust compiler. A trial on the current core
gave "290 verified, 0 errors", and then built a small Rust program that called `retry_budget` on JSON input and printed
the result. So:

- `core/Cargo.toml` makes the core a library crate, `pdd_core`, with Verus verification on. Its source stays
  `core/src/lib.rs`. The stage 0 verify gate keeps running Verus on the same file with `--no-cheating`, as now.
- `driver/` is a normal Rust crate that depends on `pdd_core`. It calls `step`, `plan`, `verdict`, `gate_broken`,
  `retry_budget`, `append` and `verify` directly, with the core's own types. No decision is written twice, and no type
  crosses a process boundary as text, so the method's rule "a schema is generated from the core rather than the types
  redeclared" (R-0761) holds without a generator.
- The driver's other dependencies are pinned in `driver/Cargo.lock`: `serde`, `serde_json`, `toml`, `sha2` and a JSON
  schema validator.

## The first slice

One operation, one unit, no scheduler, no orchestrator yet. The driver:

1. **Starts.** Reads `pdd.toml` and every `.pdd/gates/*.toml`, checks each one against its schema in `.pdd/schemas/`,
   names included, and asks the core for the plan and the retry budget of every kind. When a file fails its schema, a
   kind has no plan, or the retry table is rejected, it stops before any agent starts (decision 0007).
2. **Runs a worker.** Creates a worktree for the operation, writes the brief, and starts
   `claude -p --output-format json` with the position's agent file. The driver uses the `claude` command, not the
   Agent SDK, so that sessions run on the owner's Claude Code subscription within its terms, not at API prices. It reads only the result file, checked against its
   schema. A session that ends without a valid result file is a failed attempt.
3. **Runs the gates.** In the order of the plan. The verifier adapter maps each command's result to pass, fail or
   unknown: in this slice, exit code 0 is pass, any other code is fail, and a timeout or a crash is unknown. When a gate
   file or a negative control changed since the last run, the driver reruns the controls first, and hands the core only
   results from this run, in the order of the gate file (decision 0007). The core gives the verdict.
4. **Writes receipts.** Each gate run is one receipt with the gate, the input hashes, the tool versions, the result,
   the time in Unix seconds and the model. The driver checks it against the receipt schema, encodes it as one line of
   canonical JSON with the content and the link as separate fields, and appends it to `plan/events.jsonl` through the
   core's `append`, with the SHA-256 of each line (decision 0006). At start, it checks the whole log with `verify`.
5. **Steps the machine.** Each event carries the session or CI run it comes from. The driver drops an event from an
   older session or run, then calls `step` and does what the new state asks. In this slice a block stops the driver
   and writes the event to `plan/pending.jsonl` for the owner, because the orchestrator comes later.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| Every decision the driver takes (the step, the plan, the verdict, a broken gate, the retry budget, the receipt chain) is the verified function's | PROVEN ON CODE, given the Rust compiler and the pinned crates (assumed) | The driver calls the verified crate; `cargo verus build` verifies the source it compiles |
| An event from an older session or CI run never reaches `step` | PROVEN ON CODE (target) | A small new verified function, unit 4, through the loop: spec, at most ten statements, mutants, a questionnaire on its open choices |
| A file that fails its schema stops the driver before any agent starts | External validator | A JSON schema check, with a negative control for each schema in `.pdd/controls/` |
| Two different entries never give the same line, and line i is hashed at position i | SAMPLED ON CODE | Tests that read each line back, and a real log with one changed line that `verify` rejects (decision 0006) |
| A receipt without a field is refused | SAMPLED ON CODE | A test per field (decision 0006) |
| The driver hands the core the files as they are on disk and the results of this run only | SAMPLED ON CODE | Tests on fixture files, including a changed gate whose controls must rerun (decision 0007) |
| Sessions, worktrees and the result file | SAMPLED ON CODE | Tests with a stub in place of `claude`, so CI needs no model. One recorded run with a real session goes in the report |

The step down to SAMPLED is for I/O only: reading files, running processes and talking to `claude`. A proof there
would be about a model of the operating system, not about the driver.

## Changes to the trusted base

Accepting this proposal approves these, and each lands in the pull request that needs it:

1. `.github/workflows/stage0.yml`: a job that runs `cargo verus build` and the driver's tests.
2. `.pdd/schemas/`: the schemas of `pdd.toml`, a gate file, a brief, a result file and a receipt.
3. `.pdd/gates/`: gate files for the stage 0 gates that the driver runs locally, and their negative controls in
   `.pdd/controls/`.
4. `trusted.toml`: a floor of mutants for unit 4, set from its first full run.
5. `.github/workflows/stage0.yml`: a line for unit 4 in the matrix of the `unit` job, so that CI judges its mutants
   (approved by the owner in chat, 2026-12-22).

## Order of the pull requests

Each one stays near 400 lines and one topic:

1. The two crates, the CI job, and a driver that only starts: reads and checks the files, and asks the core for every
   plan and budget.
2. Receipts: encode, check, append, verify.
3. The gate runner and its negative controls.
4. Unit 4, the event filter, through the full loop.
5. The worker session and the operation loop, with the stub and one recorded run.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| The driver in Python, calling a small Rust program that wraps the core (JSON on stdin and stdout) | The method allows it, and Python is quick to write. But every type is then written twice, once in Rust and once in Python, and the JSON layer between them is a boundary that can only be sampled. With Rust, the call is direct and the boundary does not exist |
| The driver on the Claude Agent SDK | The SDK bills each session to an API key. `claude -p` runs on the owner's Claude Code subscription, within its terms, and long coding sessions cost much less that way than at API prices. `claude -p` is the method's second option, and it gives the result as JSON, and every tool call with `--output-format stream-json` |
| Rewrite the decisions in the driver and test them against the core | Two copies drift. A test can only sample what the proof covers |
| Start the orchestrator on a block in this slice | It needs repairs, which need the plan store and the repair proofs (proposal 0002, part 4). A block that stops the driver and waits for the owner is safe, and it is what a second block does anyway |
| One pull request for the whole driver | It would be several thousand lines, too large for one review |

## Open Issues

1. The orchestrator, repairs and the plan store with several operations: the next proposal.
2. The CI signature of each receipt and the protected branch (R-0441, R-0445), still open from proposal 0005.
3. A finding for the method: "Running it on Claude Code" offers "Python on the Claude Agent SDK, or a loop over
   `claude -p --output-format json`" (R-0407) as equal options and does not give the cost. A later method proposal can
   say that the `claude` command runs on a Claude Code subscription and the SDK on API billing.
4. The context manifest (R-0230): `claude -p --output-format stream-json` gives every tool call of a session. Recording them is a later pull request.

## Change History

- 2026-12-20: Draft.
- 2026-12-20: The reason for the `claude` command is the subscription, not the API (the owner, in chat).
- 2026-12-20: Accepted by the owner in chat ("Accept proposal 0009").
- 2026-12-22: The owner approved the line for unit 4 in the CI unit matrix, in chat ("Approve the CI line").
