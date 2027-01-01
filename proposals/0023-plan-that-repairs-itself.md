# Proposal 0023: The plan repairs itself

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-28), as orchestrator |
| Method | `docs/method/` at `3b2667cac305cf2dc1ac3c3b2d0af5a861fcb7f9`, "Repairing the plan" and "Checking the orchestrator" in `parallel-work.md`, "Where a block goes" in `running-on-claude-code.md`, and "The review loop" in `talking-to-people.md` |
| Requires | Proposals 0011, 0012 and 0014 (accepted) |
| Questionnaire | `questionnaires/0016-plan-that-repairs-itself.toml`, answered in `decisions/0015-plan-that-repairs-itself.md` |
| Touches the trust root | Yes: `.pdd/schemas/`, `.pdd/gates/`, `.pdd/controls/` and a new file `.pdd/repairs.toml`. In stage 0, only one name in the list of the files of a new project. Not the workflows, not the method |

## Abstract

Today every blocked task waits for you, and only you can change the plan. This proposal adds an agent that repairs the plan: the
planner. When a task is too big, it splits it. When work is missing, it adds a task. A small proved function checks each repair,
and refuses one that takes something away. A problem that you postpone becomes a task with a date, so nobody forgets it.

## What changes for you

| When | Today | Then |
| --- | --- | --- |
| A task used all its attempts | It waits for you | pdd splits it once and goes on. When that does not help, it asks you |
| A task needs a file that it may not change | It waits for you | pdd adds a small task for that file, and the first one goes on after it |
| A session asks something that you already decided | It waits for you | pdd quotes your decision and goes on |
| You postpone a problem | pdd writes the date down, and nothing happens on it | It is a task. After its date, it stops merges of the same files |
| A task gets stuck a second time | It waits for you | The same. Two failures are a reason for a person to look |

You still approve statements, read each change and merge it. The pull request says how the plan changed and why.

## The design

### 1. The planner

A new position with its own instructions, `plugin/agents/planner.md`. The method calls it the orchestrator. The driver starts it for
the first block of a task, and for nothing else.

- **It reads** the task, the result file, the reports of the gates, the names of the files, the plan, your decisions and
  the requirements. It gets no code, so it cannot do the work of the task itself.
- **It returns** one repair, or one question for you. The driver checks the form, like every other result.
- **When it fails**, or its repair is refused, the block goes to you, as today. So the planner can save a wait and never adds a dead end.
- **You can turn it off** with `planner = false` in `pdd.toml`.

### 2. The repairs

`.pdd/repairs.toml` lists them. The planner cannot do anything else.

| Repair | What it does |
| --- | --- |
| Split | Adds smaller tasks before the blocked one. The blocked task stays, runs last, and must pass all its checks. So a split loses nothing |
| Add a task | Adds one task that the blocked one waits for |
| Wait for another | Makes the blocked task wait for a task or a unit that exists |
| Answer from a decision | Quotes a decision of yours that settles the question. The driver looks for the quoted words in the file |

These still go to you: a circle of waits, a new unit (it needs your interview), a changed approved statement, and everything that
removes work. The parts of a split build on each other on one branch, like the steps of a unit.

### 3. The proved check

A new unit in `core/`, `plan_repair`, takes the plan and the repair, and answers yes or no. It says yes only when:

- each old task is still there, with the same files, the same kind and all its waits
- each new task has a kind that exists, and so the gates of that kind
- there is no circle of waits
- no new task may change a protected file or an approved text
- the block is the first one since your last answer, and the number of new tasks is inside the limit

### 4. Where a repair lives

The driver writes the repair with its cause into its log, and the new task files into its own directory. The tasks count at once in
that run. The files come into your repository with the pull request of the work, where you can read them. A session still cannot
write its own task, because only the driver writes there, after the proved check.

### 5. Postponed problems

When you postpone a finding, the driver makes a task from it: the finding is its text, and the date and the reason are in its file.
`pdd ci` gets one more check: after the date, a change of the same files does not pass until the problem is fixed or you set a new
date. The fix itself passes. A new date is a second yes from you, and the page says so. The page also says when an area has more
open problems than `max_open_deferrals_per_area` allows.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| A repair never removes a task, a wait or a gate, and never makes a circle | PROVEN ON CODE | The new unit, with its statements and mutants |
| A repair never reaches a protected file or an approved text | PROVEN ON CODE, given that the driver passes the true list | The same unit, and driver tests for the list |
| A second block always goes to you | PROVEN ON CODE | The same unit |
| A split task still passes all its checks before you see it | SAMPLED ON CODE | A driver test with a stand-in for `claude` |
| A late problem stops a merge of its files | SAMPLED ON CODE | A gate with negative controls |
| The planner chooses a good repair | MISSING | It needs recorded tasks with real sessions |
| The planner cannot read the code | MISSING | It gets none, but a session can still read your computer. The part "Isolation" closes that |

This closes about 20 of the 489 rules that have no check. That is an estimate. The count after each pull request shows the true number.

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. New schemas for a repair and for `.pdd/repairs.toml`, and that file.
2. In the schema of an operation: `due`, `reason` and `repairs` (the task that it was made for).
3. In the schema of `pdd.toml`: `planner`, the limit of new tasks and `max_open_deferrals_per_area`.
4. A new gate, "nothing is late", in `.pdd/gates/` and in the files that `pdd init` writes.
5. A negative control in `.pdd/controls/` for each of these.

You approve the statements of the new unit separately, as for the others.

## Order of the pull requests

1. The proved unit `plan_repair`.
2. Postponed problems as tasks, and the gate. This needs no agent.
3. The planner, with "Split" and "Add a task".
4. "Wait for another" and "Answer from a decision".

Each one comes with a video, and with its part for the users of pdd: `pdd init` writes the new files.

## What this does not do

- **The order of the work.** The scheduler is the next part.
- **Repairs of finished work.** When a session followed its task differently ("deviations"), the reviewer still sees it, but no planner starts.
- **Merging two units**, or taking a shared part out of them.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Replace the split task with its parts | The checks of the whole would be gone, and a lost part would not show |
| Let the working session split its own task | It would write its own task, and could make it easier |
| Give the task more attempts | The method forbids it: a repair that wants more attempts must change the plan |
| Let the planner decide by how sure it is | Such a number is not measured. The rule uses facts: attempts used, first or second block |
| Ask you before each repair | Your computer would wait for you each night, and you see each repair in the pull request |

## Open Issues

1. The unit "who holds which files" is not built yet. The parts of a split need its rule that steps of one unit do not wait for each
   other. Until then, the driver treats a split task as one unit, as it does now for units.
2. A planner session costs a part of your subscription. One block costs at most one, so the first real run can measure it.

## Change History

- 2026-12-28: Draft, as the second part of the table in proposal 0012.
- 2026-12-28: Accepted by the owner in chat ("I agree with all recommended answers"), with the changes to the protected files.
- 2026-12-29: Part 2 is built. Section 5 differs from the text in one point: "nothing is late" is a part of `pdd ci`, as the size of a
  commit is, and no file in `.pdd/gates/`. So each project has it without a new file, and no run of a task fails because another
  problem is late. Its examples of bad work are in `.pdd/controls/nothing-is-late/`.
- 2026-12-29: Part 3 is built. The switch and the limit are in a table `[plan]` of `pdd.toml`. Until isolation is built, the list of paths
  that a new task may not change is longer than the method asks for: it also has the directory of each unit, `.claude/`, `CLAUDE.md`
  and the CI files. The new tasks run one after the other, not at once, because they are on one branch. The findings of a reviewer
  still wait for you. So does each block of a unit.
- 2026-12-29: The owner approved one change in `stage0/` in chat ("yes, add the file to the list"): `.pdd/repairs.toml` is on the list
  of the files of a new project in `stage0/try_template.py`, because `pdd init` writes it.
- 2026-12-29: "Answer from a decision" is built, the second half of part 4. The quote comes from `decisions/` or `requirements/`, has at
  least three words, and the file does not say that it is superseded. The answer uses the one repair, and it is only for a question. "Wait
  for another" is not built yet.
- 2026-12-29: "Wait for another" is built, so part 4 is complete. The task drops its work and starts again after the merge of
  the other one. The wait ends by itself when the owner cancels the other task, takes it out of the plan or puts it behind the
  stuck one. A task that stands on unmerged work of pdd gets no wait: it goes to the owner.
