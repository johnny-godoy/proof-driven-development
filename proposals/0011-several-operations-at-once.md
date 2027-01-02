# Proposal 0011: Several operations at once

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-23), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Requires | Proposal 0010, with its real run before part 3 of the order below |
| Touches the trust root | Yes: `.pdd/schemas/`, `.pdd/controls/`, `trusted.toml`, `stage0/install_verus.sh` and one line in `.github/workflows/stage0.yml` |

## Abstract

`pdd run` takes one operation at a time. This proposal lets it run several, each in its own session and worktree. An
operation can name the operations that must finish before it, and two operations that may write the same file never
overlap. The verified core decides what may start, as a new unit 6. It is the first slice of step 4 of the work order.
The solver, the working hours and the marketplace package come later.

## Why now

The driver gives the state machine two facts as constants: "all predecessors are Done" and "there is free capacity"
(`FACTS` in `driver/src/operation.rs`). That is right for one operation. With two, a constant would start work on top of
code that does not exist yet, or let two sessions change the same file. These are the last guards of the machine that
nothing decides.

## The slice

### 1. An operation can wait for others

The operation file gets an optional field:

```toml
after = ["receipt-tool-versions"]
```

The driver reads every committed file in `plan/operations/` as one plan. It stops before any session when the plan names
an unknown operation or has a cycle.

A predecessor counts as finished when it is Done **and its commit is in the base branch**. Done alone is not enough: the
driver never merges, and a new worktree starts from the base branch. Without the second condition, the successor would
start without the work that it waits for.

### 2. Two operations never hold the same file

An operation holds its `outputs` from its first session until its commit is in the base branch, or until it is
Cancelled. While it holds them, no operation starts whose `outputs` can contain the same file. Example: one operation
holds `driver/`, and another one lists `driver/src/gates.rs`. The second one waits.

The hold lasts through Blocked and Done, because the work still waits on its branch. If it ended at Done, a second
operation could start from the old file, and one of your two merges would conflict.

### 3. A limit on sessions

```toml
[pool]
sessions = 2
```

At most this many worker and reviewer sessions run at once. Without the table, the limit is 1, which is today's
behavior. Gates run one at a time, because one build already uses every processor core.

### 4. The commands

- `pdd run` with no operation runs the whole plan. It starts what may start, and it ends when nothing runs and nothing
  can start. It then lists each operation: Done and waiting for your merge, Blocked, or waiting, and for what.
- `pdd run OPERATION` stays as it is, and refuses an operation that has to wait.
- One operation that blocks does not stop the others.

Among the operations that may start, the driver takes them in the order of their names. There is no solver yet.

### 5. What changes in the checks on sessions

One driver process writes `plan/`. Today it compares `plan/` and the main checkout before and after a session, and
writes nothing in between. With several sessions it does write in between, so it keeps the expected state and updates it
at each of its own writes. When something else changed, the driver cannot tell which session did it. So no result of any
session that ran at that time counts, and each of those operations blocks.

### 6. The reviewer checks accepted findings

Proposal 0010 tells the next reviewer not to report a decided finding again. If you accept a finding and the next session
ignores it, nobody tells you. New rule: for an accepted finding, the reviewer checks the fix, and reports the finding
again when the fix is missing. For a rejected or deferred finding, the old rule stays.

### 7. The Verus download retries

Two CI jobs failed on 2026-12-23, because GitHub answered the download of Verus with error 504.
`stage0/install_verus.sh` gets the option of `curl` that tries again, at most five times. The hash check after the
download stays the same.

## What is proved

Unit 6, `ready`, goes through the full loop:

| Claim | Target level | How |
| --- | --- | --- |
| A plan is accepted exactly when each name is unique, each predecessor exists, and there is no cycle | PROVEN ON CODE, given the parsed files | Unit 6 |
| "All predecessors Done" is true exactly when each predecessor is Done and its commit is in the base branch | PROVEN ON CODE, given the states and what git says of each commit | Unit 6 |
| "Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write | PROVEN ON CODE, given the list of holders | Unit 6 |
| In an accepted plan, when nothing runs and nothing is held, some unfinished operation may start | PROVEN ON CODE | Unit 6: an accepted plan never stops for no reason |
| Several sessions, their worktrees and the stored records do not mix | SAMPLED ON CODE | Driver tests with a stub, among them a crash with two live sessions |

## Changes to the trusted base

Accepting this proposal approves these, and each lands in the pull request that needs it:

1. `.pdd/schemas/`: `after` in the operation file, and the table `[pool]` in `pdd.toml`.
2. `.pdd/controls/`: controls for both.
3. `trusted.toml`: a floor of mutants for unit 6, set from its first full run.
4. `.github/workflows/stage0.yml`: one line for unit 6 in the matrix of the `unit` job.
5. `stage0/install_verus.sh`: the retries of part 7.

## Order of the pull requests

1. The small corrections: parts 6 and 7.
2. Unit 6, through the full loop, with a questionnaire on its open choices.
3. The driver: `after`, `[pool]`, the holds and `pdd run` for the whole plan. **This one waits for the report of the real
   run of proposal 0010**, because `CLAUDE.md` puts the single loop first, and the run may change it.
4. A recorded run with two real operations at once, and its report.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Start a successor from the branch of its predecessor, before the merge | Faster, but a rejected merge throws away the successor too, and its path check would need two base commits |
| Release the files when an operation is Done | The second operation starts from the old files, and the merges conflict |
| Let the driver merge an operation that is Done | The owner's merge is the approval in this repository |
| The solver (OR-Tools CP-SAT) in this slice | It needs durations, and there is no log of real runs to take them from. With two sessions and few operations, the order of names loses little |
| One `pdd run` process for each operation | Two processes would write the same log and records. The lock forbids that today |

## Open Issues

1. **Sessions are not isolated from each other.** A session has your user rights, so it can write in the worktree of
   another one. The path check catches a file outside the other operation's `outputs`, and nothing catches one inside
   them. A sandbox closes this. Until then, run only tasks that you wrote.
2. **Your merges set the pace.** Work that waits for a merge holds its files. Small `outputs` make fewer operations wait.
3. **Two sessions use up the subscription's limits faster.** The driver does not measure usage yet.
4. An operation may read a file that another one is changing. The method forbids only two writers. The questionnaire of
   unit 6 asks whether the driver should also forbid this.
5. A squash merge or a rebase gives the work a new commit, so git does not find the old one in the base branch. This
   repository uses merge commits. For the other two, the driver would need another sign that the work was merged.

## Change History

- 2026-12-23: Draft.
- 2026-12-23: Accepted by the owner in chat ("accepted").
- 2026-12-23: Unit 6 showed four places where the text above is too short or changes. Decision 0010 settles each:
  - The driver sorts the plan, and the core checks only that each predecessor comes earlier. It is proved that this
    refuses every cycle, and that every plan without a cycle has an order that is accepted.
  - The fourth claim needs conditions: each operation is finished, Planned, Ready or Cancelled, everything behind a
    Cancelled one is finished or Cancelled, and the limit is at least 1. Without them it is false, for example when an
    operation is Blocked.
  - An operation that started gives up its branch and its files when an operation before it is reopened. If it kept its
    files, the two could wait for each other for ever.
  - An operation also holds the files that it reads, its `inputs`. It waits when it reads a file that another one may
    write, and when it may write a file that another one reads. This answers open issue 4.
- 2026-12-24: The owner started the driver change in chat ("start the driver change"), before the real run of proposal
  0010. So that run may still change the driver. What the change decides or leaves out:
  - A run uses one commit for the plan and the base branch: the commit of the main checkout at the start. A merge counts
    in the next run.
  - There is no command to reopen or cancel an operation yet. So the rules of decision 0010 for these two, and for files
    that a reopened operation reserves, have nothing that starts them, and the driver does not have them.
  - When something outside a session changes while only gates run, the gate run counts as failed, as before. It uses a
    retry when one is left. Nothing new starts in that run.
  - An operation that started and now waits for a new predecessor drops its work and frees its files at the start of the
    next run, also while it is Blocked. Its old branch stays in git.
  - Each session and each gate runs under a small shell that carries a mark, so the next run finds and stops what a crash
    left. The driver needs `sh` and `ps`.
- 2026-12-24: The driver change is merged. The plan now has two operations that share no file, and `pdd.toml` allows two
  sessions. One `pdd run` is the recorded run of part 4 of the order, and also the real run that proposal 0010 owes.
- 2026-12-24: The commands `pdd cancel` and `pdd reopen` follow decision 0010. One case differs: when the owner reopens an
  operation that itself waits for a Cancelled one, the decision says that the driver cancels it. The command refuses
  instead and says to change the operation file first, because a cancel is final and the owner asked for the opposite.
