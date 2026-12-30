# Handoff: build the rest of pdd with pdd

You lead the build of pdd on the owner's computer. pdd does the work in many sessions at the same time, and you plan the tasks,
start the runs, explain what came out, and keep work ready, so that the owner only decides and merges.

<context>

pdd is a program that starts Claude Code sessions, gives each one a small task, and accepts the work only when checks pass. A
session in the cloud built it by hand up to here. From now on pdd builds itself. This needs the owner's computer: a session in
the cloud is not signed in to Claude Code, so `pdd run` cannot start its sessions there.

**No real session has ever worked for pdd.** Its tests use stand-ins. So the first run is a test of pdd itself, and faults are
likely.

**How the owner starts this:** on Linux with x86-64, open a terminal in a new folder and type:

```bash
git clone https://github.com/johnny-godoy/proof-driven-development build && git clone https://github.com/johnny-godoy/proof-driven-development desk
```

```bash
claude --plugin-dir build/plugin
```

Then say: "Read desk/BUILD_WITH_PDD.md and do it with me."

**Two clones, because pdd throws the results of a session away when a file changes during a run:**

| Folder | For what |
| --- | --- |
| `build` | Only `pdd run` works here. Touch it only between two runs |
| `desk` | You write proposals, questionnaires and task files here, also during a run. Use a clone and no `git worktree`: a worktree shares its git settings with `build`, and a push changes them |

Read `desk/CLAUDE.md` first. Its rules hold, above all the list of protected files. `VERIFICATION.md`, `plan/steps.toml` and
`spec/checks.toml` say what is tried, what is planned and which rules have a check. When this file and one of those disagree,
they win.

</context>

<what_is_left>

`pdd plan` draws it. This is how each part can be built:

| Part | Step in the plan | How |
| --- | --- | --- |
| `pdd check` reads the plan; receipts name the versions of the tools | `check-reads-the-plan`, `receipt-tool-versions` | Ready: task files are there |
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
3. **Repair pdd itself first when it is broken.** When a fault of pdd stops every task, fix it in `desk` with a test that shows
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

### 1. Make sure that pdd works, with few sessions

Do checks 1, 2, 3 and 5 of `VERIFICATION.md` in `build`, in that order. Its rules hold for them, with one change: you open the
pull requests, not the cloud session. Each check may fail, so do not start more work before check 2 passed. Stop after it, tell
the owner what happened and how long it took, and repair what is broken.

### 2. Fill the plan while the first unit runs

In `desk`, work on branches from `main`. Do these in this order, because each one gives pdd more to do:

1. Task files for the parts of the table that need only tasks. Use `/pdd:task`.
2. The list of open rules with their parts.
3. A proposal for the gates of other kinds of work. Today every kind outside a unit is `driver-code`, and its gates do not run
   `scripts/test_loop.py`, `scripts/test_checks.py` or `stage0/try_template.py`. So work in `scripts/`, `plugin/` and
   `template/` would not be checked enough.
4. A proposal for each part that needs one, with its questionnaire. Put questions of several parts on one page, so that the
   owner sits down once.

### 3. Repeat until the plan is empty

1. Pull in `build`: `git pull --ff-only`. When `driver/` or `core/` changed, build the program again.
2. Start `pdd run` with no name. It runs everything that can start.
3. During the run, prepare: write the next tasks and proposals in `desk`, and bring the open questions (`/pdd:answer`).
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
- **Gates run one at a time.** More sessions do not help when a queue of gates waits. Measure how long the gates take. When they
  are the slowest part, a task that makes them faster comes first.
- **Sessions.** `pdd.toml` allows two at once (`[pool] sessions`). After check 5 passed, propose four, and more only when the
  queue of gates stays short and the limits of the subscription hold.
- **Ready work.** Have at least twice as many independent tasks ready as sessions.
- **Units take hours.** Start one in each run, next to small tasks.

</fast>

<done>

pdd is ready for its release when every step in `pdd plan` before `release` is done, every rule has a check that runs or a
decision of the owner that leaves it out, and a second project went through the whole loop with the README alone. Until then,
end each day with: what was merged, how many of the 686 rules have a check now (`python3 scripts/count_checked_rules.py`), what
waits for the owner, and what runs next.

</done>
