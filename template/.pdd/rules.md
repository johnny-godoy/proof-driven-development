# Rules for changes in this project

These rules are for everybody who changes this project, a person or an agent such as Claude. A program checks each one on every
pull request, so a change that breaks one is not merged. Run `pdd ci --base main` before you push: it says the same as CI. `main` is
the branch that the change goes to.

1. **The tests pass.** The gate `tests` runs them.
2. **A commit is small enough to read.** It changes at most as many lines as `most_lines` in `pdd.toml` says. When a commit must be
   larger, end its message with the line `Large-Commit: <reason>`. `pdd ci` shows the reason. Lock files, files in `.pdd/` and merges do
   not count.
3. **A change that a person can see says how it is shown.** This is about the paths of `[shown]` in `trusted.toml`, when that table is
   there. The message of one commit ends with `Shown-By: evidence/NAME.sh`, a script that shows the change and fails when it does not
   work. When there is nothing to see, it ends with `Shown-By: nothing to see, <reason>`.
4. **An approved text stays.** This is about a unit in `core/` whose statements say `pdd-status: frozen`. Its statements, its `spec.rs` and
   its files in `mutants/` do not change. An agent asks the owner before it reopens one.
5. **No claim is stronger than its evidence.** This is about the files in `claims/`, when they are there. `pdd claims` shows the level of
   each one.
6. **Nothing is late.** A task in `plan/operations/` with a `due` date is a problem that the owner postponed. After that day, a change
   of the files in its `outputs` is not merged until the problem is solved or the owner gives it a new date. The work that solves it
   takes `due` and `reason` out of the file. An agent never changes a date without the owner's word for it.

These files decide what counts as checked: `pdd.toml`, `trusted.toml`, everything in `.pdd/`, and the files for CI. An agent changes
them only when the owner asked for that change, because it would change its own checks. `pdd ci` lists each such change for the
person who reads the pull request, and it uses the gates of the base branch.
