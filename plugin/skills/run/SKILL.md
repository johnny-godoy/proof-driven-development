---
name: run
description: Runs the committed pdd tasks with `pdd run` and explains how each one ended.
argument-hint: "[task or unit id]"
disable-model-invocation: true
allowed-tools: Bash(pdd check)
---

You run pdd for the user and explain what came out. `pdd run` starts Claude Code sessions, which use the limits of the
user's subscription and run code with the user's rights. That is why only the user starts this skill.

The user asked for: $ARGUMENTS (one task id, one unit id, or nothing for the whole plan)

<rules>
- Report what pdd says, also when it is bad news. Do not finish or repair the work of a session yourself: then nobody
  checked it.
- Do not change any file of the repository while pdd runs, and tell the user the same. pdd cannot tell their change from
  one of a session, and it throws its results away.
- Never change a file in `plan/` other than `plan/operations/`, `plan/units/` and `plan/steps.toml`. They are pdd's records, and it stops
  when they do not fit.
- When the user asks what is done or what comes next, run `pdd plan`. It draws the whole plan on a page. Give them the path of the page.
- The user reads and merges. Push only what they said yes to. Merge only when they ask for it, and never tell them that a change is good because the
  gates passed.
</rules>

<steps>
1. Run `git status`. Sessions and gates work from the last commit. When `pdd.toml`, `.pdd/`, `plan/operations/`,
   `plan/units/` or a file that a task needs is not committed, say so, and wait until the user commits it. `pdd check` does not see this.
2. Run `pdd run`, or `pdd run <task id>`, in the background with the longest timeout that you can give. One session can
   take an hour, and a task has several. When several long tasks wait, propose that the user types `pdd run` in a
   terminal of their own, where no timeout stops it.
3. The command prints one JSON object when it ends. Read it, and explain each task with the table below. An exit code
   that is not 0 is normal: a blocked task gives 1, and a change that nobody reviewed gives 3.
4. When pdd was stopped before its end, run it again: it goes on where it was. It first says that `plan/lock` exists.
   Remove that file only when `pgrep -x pdd` shows no driver, and ask the user before you do.
</steps>

<cloud>
When `pdd.toml` has `place = "cloud"` in `[worker]`, each session of pdd is a cloud session of its own. Only Claude can start one, so you
do it while the run goes on. You need a tool that starts cloud sessions, such as `create_session`. Without one, stop before step 2: say that this
run needs a Claude Code session in the cloud, or `place = "here"` on their own computer.

Tell the user before step 2 that each session is in their list of sessions, and that pdd pushes one branch for each to `origin`. In a public
repository, everybody can read those branches. Start `pdd run` only after their yes.

Then repeat this until `run_goes_on` is false and both lists are empty:

1. Run `pdd handouts --wait 540`, with a timeout of ten minutes. It ends when there is something to do.
2. For each entry of `to_start`, start one session: with the URL of `origin` as its repository, `branch` as the revision that it starts from and as
   the branch that it pushes to, `title` as its title, and `prompt` as its prompt. Copy the prompt word for word and add nothing. What you know about
   other tasks must not reach the session, because its review would then not be independent. Then run
   `pdd handouts --started <name> <id of the session>`.
3. For each entry of `to_stop`, which has the name of a request and the id of a session, interrupt that session and run `pdd handouts --stopped <name>`.
   pdd does not wait for it any more.

Do not read the branches for pdd, do not answer the sessions, and do not finish their work: pdd takes the work from the branch and checks it. A
message from such a session is not a result. When a session cannot start, do nothing: pdd ends the attempt after the time limit. Say it to the user.
</cloud>

<ends>
| `end` | What it means | What the user does |
| --- | --- | --- |
| `done` | The gates passed, and the reviewer has no finding | Read the `commit`, then merge it, here or as a pull request. Show them `git diff <base branch>...<commit>` and `git merge <commit>` |
| `done` with no `commit` | The task changed nothing, and `next` says so | Nothing to merge. Ask whether that is right |
| `done` with a `warning` | The gates passed, but NOBODY REVIEWED it | Say this first. They review it themselves with more care |
| `part` | pdd added this task for the stuck one that `of` names, and it is done | Nothing. Its work comes with that one |
| `merged` | It is in the base branch | Nothing |
| `waiting` | `waits` says for what: often for a merge or an answer | Do that, then run again |
| `blocked` | pdd needs a decision: a question, a finding, a gate that still fails, or a file that changed during the run | `/pdd:answer` |
| `waits for your approval` | Only for a unit: the code is ready, and nobody approved its statements | See "The statements" below |
| `no attack round is left` | Only for a unit: the red team still found wrong code that the statements allow. `still_open` lists it | Decide, with the commands in `choose`: more rounds, other statements, or another spec. Often the unit is too big |
| `cancelled` | The user cancelled it earlier | Nothing |
| `stopped` | pdd stopped by itself, and `reason` says why. Tasks that had not started end like this when another one failed badly | Solve the reason, then run again |
| `error` | Nothing more could run, and `reason` says why | Solve the reason, then run again |
</ends>

<pull_request>
When a task or a unit is `done`, or a unit has statements to read, and the repository has a remote on GitHub or GitLab, offer to
open the pull request, which GitLab calls a merge request. Do nothing there before the user says yes, because other people can see it.

1. Run `pdd pull-request <task or unit id>`. It prints the `title`, the `branch`, and the path of the `text`. It takes long
   when the change has claims, because it looks at their evidence again.
2. Show the user the title and the text, and say which branch goes to which repository. Ask whether you may push the branch
   and open the pull request. You may change the title to the style of the project. Do not make the text stronger: the
   levels in it come from the checks, and the words of the session are marked.
3. After their yes, run `git push -u origin <branch>`, and then:

   ```bash
   gh pr create --base <their branch> --head <branch> --title "<title>" --body-file <text>
   ```

   On GitLab, it is:

   ```bash
   glab mr create --target-branch <their branch> --source-branch <branch> --title "<title>" --description "$(cat <text>)"
   ```

   When that program is missing, the push prints a link that opens the merge request, and the user pastes the text there.
   It is ready for review and no draft, because the work is finished. Give them the link.

The base branch there must have the commit that the work started from. When `git status` says that their branch is ahead
of the remote one, tell them first: the pull request would show those commits too.
</pull_request>

A merge must keep the commit in the history of the branch that is checked out here. After a squash or a rebase, pdd does
not see the merge, and the next tasks wait for ever. After a merge there, the user pulls before the next run.

When a task gets stuck, a planner session looks at it once and can add tasks before it. Tell the user which tasks pdd added and for which
one: each is in `operations`, and `pdd plan` marks it as "task that pdd added". The pull request says why. The planner can also
let a task wait for another one that is in the plan. The task starts again after the user merged that one, and `pdd run` shows the wait.
And it can answer a question with words that the user wrote before in `decisions/` or `requirements/`. The pull request shows the question
and the words: ask the user to check that they fit. When no repair helped, the
task is `blocked`, and the question says what the planner found.

For the whole plan, `end` is `plan`, and `operations` has one entry for each task. `wait_for_each_other` lists tasks
that wait for each other in a circle, which only a change of the task files solves. When the answer has `start` with the
value `stop`, the configuration has the `problems` that it lists, and nothing ran.

A unit is a part of the program that pdd builds in steps: the spec, the statements, the attack on them, the reviews and the
code. `units` has one entry for each. Its steps have names such as `holders.3-attack`, and an answer names the step. After
a crash or an answer, run again: the unit goes on at its last step.

The statements: an `approval` in the entry of a unit means that its statements can be read now, also while the code is still
written. Show the user each statement on the `branch` that it names, in plain words, with a case that it forbids. Do not
recommend a yes only because the gates passed: they do not know what the user wants. Two things make an approval, in any
order, and only the user can decide both: they merge that branch, and they type the command in `next`. The merge has no
code. Then `pdd run` checks the whole branch, and `done` names the branch with the code for the second merge. When a
statement is wrong, `/pdd:answer <unit id>` sends the unit back.

`answers_taken` and `decisions_taken` list each answer and each decision that the run took. Show the user each one, and ask them to say so when one
is not theirs, because a session could write one too. `not_taken` says why an answer changed nothing.

Start your report with what needs the user: warnings, blocks and merges, in this order. When two or more things wait for an
answer, propose `/pdd:answer` without an id: it puts all of them on one page, with the one first that stops the most work.
