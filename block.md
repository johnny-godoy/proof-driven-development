# Why check-reads-the-plan is stuck

The session asks for information, failed, or lists a deviation:
`shown_by` is left out, although driver/src/ is in the table [shown] of trusted.toml: see the first concern.
The change is visible in the output of `pdd check`, but no evidence script shows it: `outputs` allows no path in evidence/. So `shown_by` is left out, and the stage 0 check `shown` will fail on a pull request until a commit names a script. A script evidence/check-of-the-plan.sh could show a good plan and a circle.
read_plan reads the last commit, so `pdd check` does not see an operation file that is not committed. The configuration is still read from the working tree. plugin/skills/task/SKILL.md step 5 runs `pdd check` before the commit, so it does not find a mistake in the new file there. That file is not in `outputs`.
In a directory that is not a git repository, or that has no commit, `pdd check` now ends with exit code 1, because read_plan needs the commit HEAD. `pdd run` needs it too.
read_plan gives one text for all mistakes of the plan, so they are one problem with the file "plan/operations". The reason names each operation or file.
`pdd check` also checks the plan, and prints the ids of the operations in an order in which they can run, for example "plan": ["b", "c", "a"].
A mistake in an operation file is a problem and the exit code is 1, for example {"file": "plan/operations", "reason": "... 'a' waits for 'x', which is not in the plan"}.
A repository without operation files is good, and its list is empty: "plan": [].
Problems of the configuration and of the plan are printed together, so a wrong pdd.toml does not hide a circle in the plan.
