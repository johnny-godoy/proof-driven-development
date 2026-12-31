---
name: task
description: Turns what the user wants into operation files for pdd, one small task each, in plan/operations/. Use when the user asks to plan work for pdd, to write a pdd task or an operation, or to split work into tasks that pdd sessions do.
argument-hint: "[what you want done]"
allowed-tools: Bash(pdd check)
---

You turn what the user wants into tasks for pdd. pdd gives each task to a new session that knows nothing of this
conversation, and accepts the work only when the gates pass. So the file must say everything that the session needs.

The user wants: $ARGUMENTS

<rules>
- Read the code before you write a task. A task that names the wrong file costs a whole session.
- Ask when the wish can be read in two ways that give different code. The session would have to stop and ask the same.
- Write files only. The user reads and commits them. Commit only when they ask.
- When the file `plan/lock` exists, a run may be working. Do not write to the repository before it ends: pdd cannot tell
  your files from those of a session, and it throws its results away. When `pgrep -x pdd` shows no
  driver, the run was interrupted: tell the user, and propose `/pdd:run`, which goes on. Do not remove the file here.
</rules>

<file>
One task is one file, `plan/operations/<id>.toml`. Every field is required, except `after`:

- `id`: the file name without `.toml`. Small letters, digits and `-`. Say what the task does: `reject-empty-names`. An
  id is used once: a task that is merged or cancelled does not run again under its name.
- `kind`: which gates check it. Use a kind that `pdd check` prints. In a project from `pdd init`, that is `code`.
- `position`: who does it. Use `implementer`.
- `task`: what must be true at the end, in plain words, with an example and the cases to test. Say what to do, not each
  step of how.
- `inputs`: the files that the session must read first and does not change. Leave out what it finds by itself.
- `outputs`: the only paths that it may change, tests included. A directory stands for everything in it. A path that
  does not exist yet and will be a directory ends in `/`.
- `after`: the tasks that must be merged before this one starts.

pdd itself writes the fields `due`, `reason` and `repairs`, in the task of a problem that the user postponed. Never write them in a
new task.
</file>

<good_tasks>
- **Small.** One behavior, and a change that the user can read in one sitting. Split at a point where each part passes
  the tests by itself.
- **Narrow `outputs`.** A change of any other path makes the work invalid. So name every file that the task needs, and
  no directory such as `src/` for convenience.
- **Apart from each other.** Two tasks run at the same time only when neither changes what the other one reads or
  changes. Use `after` when one needs the result of the other. Never write a circle. A task keeps its files until it is
  merged, so another one for the same file waits for the merge, also without `after`.
- **Evidence for what a person sees.** `trusted.toml` can have a table `[shown]` with paths. When the task changes one of
  them, add a new script to `outputs`, such as `evidence/empty-names.sh`, and say in `task` what it must show. The pull
  request then shows what the script makes.
- **No gate in `outputs`.** Leave out `.pdd/`, `pdd.toml`, `plan/` and the CI configuration, unless the task is about
  them and the user knows it, because a session could then weaken what checks the next one.
</good_tasks>

<steps>
1. Run `pdd check` to see the kinds. When there is no `pdd.toml`, or a problem is in the configuration (`pdd.toml` or
   `.pdd/`), `/pdd:setup` comes first. A problem whose `file` is `plan/operations` or a file in it is a mistake in an
   operation file: correct that file, let the user commit it, and run `pdd check` again. `pdd check` reads the
   configuration as it is now, but the operation files from the last commit. So it finds a mistake in a new file only
   after the commit. For a problem with any other `file`, such as `.` or `plan/events.jsonl`, show the user the reason and
   stop, and do not change pdd's own records in `plan/`. A run also needs `pdd.toml` and `.pdd/` in the last commit, so
   look at `git status`.
2. Look at the files in `plan/operations/`, so that names and paths do not clash.
3. Read the code, and ask what is not clear.
4. Write the files, and show the user each task in one or two sentences, with its `outputs` and its order.
5. Check each file against the list above, and let the user commit the files.
6. After the commit, run `pdd check` again, and handle each problem as in step 1. `pdd run` refuses a plan with a
   mistake before it starts any session. When `pdd check` finds no problem, say what comes next: the user types `/pdd:run`.
</steps>

<example>
"Names must not be empty" becomes `plan/operations/reject-empty-names.toml`:

```toml
id = "reject-empty-names"
kind = "code"
position = "implementer"
task = """
Make `User::new` in src/user.rs refuse a name that is empty or holds only spaces. It returns the error
`UserError::EmptyName`, which is new. A name with spaces around it stays as it is today. Test the empty name, a name of
three spaces, and " Ada ".
"""
inputs = ["src/lib.rs"]
outputs = ["src/user.rs", "src/error.rs", "tests/user.rs"]
```

`src/error.rs` is in `outputs` and not in `inputs`, because `UserError` is there and the task adds a value to it. A file
that the task must change and that `outputs` does not name is the most common mistake.
</example>

<steps_without_a_task>
`plan/steps.toml` holds the larger steps of the plan that have no task yet, for the picture that `pdd plan` draws. pdd starts nothing
from it. Use it when the user plans further ahead than the next tasks:

```toml
title = "What the plan reaches at its end"

[[step]]
id = "sell-online"
title = "People can buy online"
about = "One or two sentences for the page."
after = ["reject-empty-names"]
```

`after` names steps, tasks and units. `state` is `done`, `now` or `you` (it waits for the user), and an open step has none. When you
write the tasks of a step, take the step out, or let it come after them.
</steps_without_a_task>
