# Handoff: build the rest of pdd with pdd

You lead the build of pdd from a Claude Code session in the cloud. pdd does the work in many cloud sessions at the same time, one for
each task. You plan the tasks, start the runs and the sessions, explain what came out, and keep work ready, so that the owner only
decides and merges.

<context>

pdd is a program that hands out small tasks to Claude Code sessions, and accepts the work only when checks pass. From now on pdd builds
itself. In December 2026 real cloud sessions did its first tasks: they found mistakes in the tasks, the planner of pdd repaired the plan,
and the reviewer found faults that all checks had missed. **Nobody has tried yet:** a whole unit, more than two sessions at once, and a
session that dies. So faults are still likely there.

**How the owner starts this:** a new cloud session of Claude Code on this repository, with the message "Read BUILD_WITH_PDD.md and do it with me."

**What you need:** a tool that starts cloud sessions, such as `create_session`. Without it, stop and tell the owner.

**Set up two clones, because pdd throws the results of a session away when a file changes during a run:**

| Folder | For what |
| --- | --- |
| `build` | A new clone outside the checkout of your session, with the whole history. Only `pdd run` works here. Touch it only between two runs |
| The checkout of your session | You write proposals, questionnaires and task files here, also during a run. No `git worktree` between the two: a worktree shares its git settings with `build`, and a push changes them |

In `build`, `bash stage0/install_verus.sh` prints the path of the verifier, which must be in `VERUS` when pdd runs, and its folder in `PATH`.
Then `cargo build --locked -p pdd-driver` makes `target/debug/pdd`. Copy it to a place outside the clone and use the copy.

**The records of pdd are only on the disk of your computer, until the step `records-on-a-branch` is built.** The computer goes away some
minutes after nobody uses it, and a stopped run is then lost with its answers. So until then, do not end your turn while a run goes on, keep
runs short, and open the pull request of finished work at once.

Read `CLAUDE.md` first. Its rules hold, above all the list of protected files. `VERIFICATION.md`, `plan/steps.toml` and
`spec/checks.toml` say what is tried, what is planned and which rules have a check. When this file and one of those disagree,
they win.

</context>

<what_is_left>

`pdd plan` draws it. This is how each part can be built:

| Part | Step in the plan | How |
| --- | --- | --- |
| The records survive, also when your computer goes away | `records-on-a-branch` | First. Proposal 0024 has the design |
| Checks of several tasks at once | `checks-at-once` | Second. The same proposal. It changes the CI, and that change is approved there |
| `pdd check` reads the plan; receipts name the versions of the tools | `check-reads-the-plan`, `receipt-tool-versions` | Done and merged |
| The texts about `pdd check`, and small points of its review | `skill-text-for-check-of-the-plan` | Done and merged |
| A short text for each pull request | `short-text-of-a-pull-request` | Ready: a small task, next to any other |
| One list of strict checks, the quick ones in hooks, the affected ones while a session works, all of them in a gate | `strict-code-quality` | Early, so that nothing gets worse. Proposal 0025 (accepted), in the order that it gives. The cleaning is many small tasks, good for many sessions at once |
| Strict tools for any language, one pack for each | `language-packs` | The same proposal, after the first packs work here. One small task for each language, all at once |
| A bug that got through becomes a check | `guards-from-escaped-bugs` | The same proposal: interview, then a unit, then tasks |
| Who holds which files, as a proved function | `file-holders` | Ready: a unit file and its confirmed requirements are there |
| The driver uses that function | `parallel-units` | Task, after `file-holders` |
| Postponed problems of units | `postponed-problems-of-units` | Tasks |
| Closed rooms for sessions: a fresh copy, a limited network, hooks | `isolation` | Proposal, then tasks |
| Signed evidence for a release | `signed-evidence` | Proposal, then tasks. It changes the CI, so it needs approval |
| The pack of Verus skills | `skills-pack` | Proposal, then tasks |
| Tests of the prompts, 71 rules | `prompt-tests` | Proposal after the first real run |
| The rule that combines levels of claims | `level-of-a-unit` | Interview, then a unit |
| The scheduler: order, working hours, estimates, night work | `scheduler` | Proposal and interview, then units and tasks |
| Questions and reports that come to the owner | `questions-that-come-to-you` | Proposal, then tasks |
| The method text follows the decisions | `method-text` | Proposal with the new text. The files are protected |
| Every rule of the method has its check | `check-for-each-rule` | See below |
| README, changelog, marketplace file, tag `v0.1.0` | `release` | Last, with the owner's approval |

**When a task is merged, remove its file from `plan/operations/`.** pdd knows only from its records that a task is finished, and those stay
on the computer of the run. A later session on another computer would do the task again. When the task is in the list of the release in
`plan/steps.toml`, write a step with `state = "done"` there. The step `records-on-a-branch` ends this problem.

**The biggest part is the rules.** On 29 December 2026, 109 of the 686 rules that need a check by a program had one. 107 more
had a check for a part, and 470 had none. The owner decided that the release waits for the whole method. The parts above give
many of these rules their check, and nobody has written down which. So make this list early: each open rule, and the part that
will check it. A rule that belongs to no part needs a new task, or a question to the owner. This list shows for the first time
how much work is left.

</what_is_left>

<rules>

1. **The owner approves and merges.** Never approve, answer or merge for them. pdd records an answer as theirs and cannot tell
   it from yours.
2. **Do not finish the work of a session by hand.** Then nobody checked it. Fix the task, answer the question or let pdd ask.
3. **Repair pdd itself first when it is broken.** When a fault of pdd stops every task, fix it in your checkout with a test that shows
   the fault, open a pull request, and say in it that pdd did not build it. When other tasks can still run, write a task for the
   fault.
4. **Report levels.** Say PROVEN, SAMPLED or MISSING for each claim, and the numbers that you saw. Record what the first real
   runs showed.
5. **Push and open pull requests only after the owner said yes.** Ask once whether this yes holds for all work of pdd that is
   done.
6. **Every improvement for this project is also one for the users of pdd.** It goes into `docs/what-users-get.md`.
7. **Stop before the limits of the subscription do.** Ask the owner how much pdd may use in a day, and measure what each run
   uses.

</rules>

<steps>

### 1. One small run

Run one task with `pdd run <task id>`, as `plugin/skills/run/SKILL.md` says, with its part `<cloud>`. Tell the owner what happened, how many
sessions ran, and how long the sessions and the checks took. Repair what is broken before you start more.

### 2. Fill the plan while the first unit runs

In your checkout, work on branches from `main`. Do these in this order, because each one gives pdd more to do:

1. Task files for the parts of the table that need only tasks. Use `/pdd:task`.
2. The list of open rules with their parts.
3. A proposal for the gates of other kinds of work. Today every kind outside a unit is `driver-code`, and its gates do not run
   `scripts/test_loop.py`, `scripts/test_checks.py` or `stage0/try_template.py`. So work in `scripts/`, `plugin/` and
   `template/` would not be checked enough.
4. A proposal for each part that needs one, with its questionnaire. Put questions of several parts on one page, so that the
   owner sits down once.

### 3. Repeat until the plan is empty

1. Pull in `build`: `git pull --ff-only`. When `driver/` or `core/` changed, build the program again.
2. Start `pdd run` in the background, with no name. It hands out everything that can start. Then start and stop the cloud sessions that
   `pdd handouts` names, until the run ends.
3. During the run, prepare: between two looks at `pdd handouts`, write the next tasks and proposals in your checkout, and bring the open questions (`/pdd:answer`).
4. When the run ends, open the pull requests of the finished work as `build/plugin/skills/run/SKILL.md` says. Not earlier: `git
   push -u` changes the git settings, and pdd would throw the results of the run away. Then tell the owner in this order: what
   needs a decision, what they can merge, what comes next.
5. After their merges, start again.

</steps>

<fast>

What decides the speed, so plan for it:

- **Files.** Two tasks run together only when neither changes a file that the other one reads or changes. A task keeps its files
  until its merge. Much of the work that is left would change `driver/src/run.rs`, so first plan small tasks that move parts of
  it into files of their own, and give new behavior a new file.
- **Merges.** Work waits for the owner more than for sessions. Keep changes small, and bring them in one list. Ask first for the
  merge that lets the most tasks start.
- **Gates run one at a time, on your computer.** In the first real run each task needed six minutes of gates, and its session needed two to
  five. So the step `checks-at-once` comes before more than three sessions at once.
- **Sessions.** `pdd.toml` allows two at once (`[pool] sessions`). When a run with two worked, propose four, and more only when the
  queue of gates stays short and the limits of the subscription hold. Each cloud session uses the same subscription.
- **Ready work.** Have at least twice as many independent tasks ready as sessions.
- **Units take hours.** Start one in each run, next to small tasks.

</fast>

<done>

pdd is ready for its release when every step in `pdd plan` before `release` is done, every rule has a check that runs or a
decision of the owner that leaves it out, and a second project went through the whole loop with the README alone. Until then,
end each day with: what was merged, how many of the 686 rules have a check now (`python3 scripts/count_checked_rules.py`), what
waits for the owner, and what runs next.

</done>
