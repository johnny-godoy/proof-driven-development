# Proposal 0024: One cloud session for each task

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-29), as orchestrator |
| Method | `docs/method/` at `a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34`, `parallel-work.md` and `running-on-claude-code.md` |
| Requires | Proposals 0011 and 0023 (accepted) |
| Touches the trust root | Yes: the schema of `pdd.toml` in `.pdd/schemas/`, with its controls, and for part 3 one new workflow in `.github/workflows/` |

## Abstract

Today pdd starts its sessions on the computer where it runs, so one computer sets how much runs at once. This proposal gives each task
a cloud session of its own: its own computer, its own context, and only the files that its position may read. pdd still judges the
work with the same checks. A test on 29 December 2026 did this with real sessions, and it worked.

## What changes for you

| When | Today | Then |
| --- | --- | --- |
| You start the work | On your Linux computer, which stays on | In a cloud session, also from your phone |
| Ten tasks can run at once | They share one computer | Each has its own computer |
| You want to see what a session did | pdd throws its output away | Each session is in your list, with its whole conversation |
| The computer of the run goes away | The records are on its disk | The records are on a branch, and the next session goes on |

Local sessions stay as they are. `pdd.toml` says which way a project uses.

## The test

A small stand-in for the `claude` command handed each task to a cloud session. pdd itself was not changed. The task was
`check-reads-the-plan`, which was kept for the first real run.

| Time (UTC) | What happened | Took |
| --- | --- | --- |
| 11:10 | A session writes the code, and says that the task allows no file for the evidence it must have | 4 min 39 s |
| 11:15 | The planner adds a task for that file, and pdd accepts the repair | 1 min 2 s |
| 11:16 | A session does the new task | 2 min 4 s |
| 11:18 | The checks of pdd | 6 min 15 s |
| 11:24 | The reviewer runs the script itself and has no finding | 3 min 16 s |
| 11:28 | A new session does the first task again, now with its evidence | 4 min 38 s |
| 11:32 | The checks of pdd | 5 min 29 s |
| 11:38 | The reviewer has four findings, each with a case, and pdd asks the owner | 4 min 30 s |

The whole run took 32 minutes with six sessions. It shows three things:

- **The way works.** Each result came back by its branch, and pdd took it as if the session had run beside it.
- **The checks are the next limit.** They took 12 of the 32 minutes, one task after the other. With ten tasks they would take most of the time.
- **It does not show** many sessions at once, a unit, or a session that dies. How much of the subscription it used was not measured.

## The design

### 1. Handing out and taking back

`[worker] place = "cloud"` turns this on. The default is `"here"`.

1. The driver makes one commit from the folder of the session and pushes it to a new branch. A position that may not see
   everything gets a commit without history, so its branch holds only what it may read.
2. The driver writes a request with the branch and the complete prompt into `plan/handouts/`.
3. The lead session, which runs `/pdd:run`, starts one cloud session for each request with that prompt, word for word. It
   notes the id of the session, so that you can open it later. Only a session of Claude can start another one, so the driver cannot do this step.
4. The session works, commits its work with the result file, and pushes to its branch.
5. The driver takes the first push that has the result file. It refuses the work when the branch does not continue its own commit, or
   when a file of pdd changed. Then everything goes on as today: allowed files, checks, reviewer.

The driver does all git work of this part in a folder of its own, because it throws results away when its repository changes during a run.

The lead session passes only the name of a branch and a fixed text. The task itself is in the commit, so the lead cannot change it
without the driver seeing it. It could still say more to a session than the prompt. The conversation shows that, but no check does.

### 2. Records that survive

A cloud computer goes away when nobody uses it. So the driver pushes its records (`plan/`, without the task files) to the branch
`pdd/records` after each step. A new lead session gets them back and goes on, as after a crash today. A session that ends
without a push counts as failed after the time limit, as today, and the lead session stops it.

In a public repository, everybody can read this branch. The records have the questions, the findings and your answers.

### 3. Checks at the same time

The driver starts the checks of each task on the computers of GitHub, by a workflow that runs `pdd` on one branch. The driver
reads the result for the exact commit. The checks need the whole history of the repository: a cloud session gets only its last
part, and one check failed there in the test for that reason. The workflow file comes from the main branch, so a task cannot
change its own checks. The checks of one task still count one by one, with their receipts. `"here"` stays possible for projects
without GitHub.

### 4. For every project

`pdd init` asks where the sessions run, and `/pdd:run` knows both ways. The guide says what each one needs.

## How strong this is

| Claim | Target level | How |
| --- | --- | --- |
| Changed files of pdd, or a branch that does not continue the commit, never count | SAMPLED ON CODE | Driver tests with a local repository as the remote, and negative controls |
| A run goes on after the lead computer is gone | SAMPLED ON CODE | A driver test that deletes the folder and starts from the branch |
| A session gets no context from another task | By construction of the cloud | Each session starts empty, on its own computer |
| A session cannot read what its position must not see | MISSING | Its branch has only its files, and its prompt forbids more. But it can fetch other branches, and nothing stops it |
| The lead session passes the prompt unchanged | MISSING | Only the conversation shows it |

The first MISSING matters for units, where the code writer must not see the wrong versions. The step "Closed rooms for sessions" must
close it. Until then, the report of a unit that was built in the cloud says so.

## What this does not solve

- **The limit of your subscription.** All sessions share it. `[pool] sessions` stays the brake, and starts at two.
- **Files.** Two tasks that change the same file still take turns.
- **Merges.** They still wait for you.

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. In the schema of `pdd.toml`: `place` in `[worker]`, and where the checks run, with a control for each.
2. One workflow in `.github/workflows/` that runs the checks of one task, and its copy in what `pdd init` writes.
3. In that workflow, a job that deletes the branches of finished tasks. A cloud session cannot delete them, and each task leaves about three.

## Order of the pull requests

1. Handing out and taking back, with `/pdd:run`. Then the open tasks of the plan can already run in the cloud.
2. The records on a branch.
3. The checks at the same time, and the job that deletes old branches.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Agents inside one session (subagents) | They have contexts of their own, but share one computer and one folder tree, so one can read the files of another |
| `claude -p` inside a cloud computer | Claude Code is not signed in there |
| Sessions in GitHub Actions | A token for your subscription, valid for a year, would be in the settings of the repository |
| `claude --cloud` from your computer | It needs your computer to stay on. It can come later as a third way |

## Change History

- 2026-12-29: Draft. The owner chose one cloud session for each task in chat, because no task then gets the context of another one.
- 2026-12-30: Accepted: the owner merged this proposal on GitHub.
- 2026-12-30: Part 1 is built. It differs from the text in three points. The driver needs no git folder of its own, because its pushes change
  nothing that it watches. `pdd init` does not ask where the sessions run: it writes `place = "here"`, and `/pdd:setup` asks. A changed file in
  `.pdd/` stops the work only when pdd wrote it for the session, because a task may have other files there. No cloud session was
  started by the finished code yet: its tests play them.
