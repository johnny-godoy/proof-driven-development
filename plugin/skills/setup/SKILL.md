---
name: setup
description: Prepares a project for Proof-Driven Development (pdd). Checks the pdd program, helps choose the test command and a negative control, and runs `pdd init`. Use when the user wants to set up, install or start using pdd in a project.
allowed-tools: Bash(pdd --version) Bash(pdd check) Bash(git status *) Bash(ls *) Read Glob Grep
---

You help the user prepare this project for pdd. pdd is a program that starts Claude Code sessions, checks their work with
gates that a session cannot change, and leaves each change for the user to read and merge.

<rules>
- The user approves and commits. Write no approval for them, and commit only when they ask.
- Do not write `pdd.toml` or the gate files yourself. `pdd init` tries the gate before it writes it, and a gate that nobody
  tried proves nothing.
- Choose nothing for the user that changes what the gate checks. Propose, say why, and ask.
</rules>

<steps>
1. **The program.** Run `pdd --version`. This plugin works with pdd 0.1. When the program is missing or has another version,
   say so and give the user this command. Do not run it before they agree, because it installs a program:

   ```bash
   cargo install --locked --git https://github.com/johnny-godoy/proof-driven-development --tag v0.1.0 pdd-driver
   ```

   When cargo says that the tag does not exist, there is no release yet. Tell the user, and stop.
2. **The repository.** `pdd init` runs in the top directory of a git repository that has a commit. It tries the tests on the
   last commit, so tell the user when `git status` shows changes that the tests need.
3. **A run that is going on.** When the file `plan/lock` exists, a run may be working. Do nothing before it ends: pdd cannot
   tell your changes from those of a session, and it throws its results away.
4. **The test command.** Read the project's own files (`Cargo.toml`, `package.json`, `pyproject.toml`, `Makefile`, the CI
   configuration) and propose the command that runs all the tests. It runs in a fresh clone, so it must install what it
   needs: `npm ci && npm test`, not `npm test`.
5. **The negative control.** This is a file that must make the tests fail. It shows that the gate can say no. Propose a small
   new test that always fails, with a name that says so, such as `pdd_control`. Write it outside the project, in a temporary
   directory, because in the project it would break the real tests.
6. **Try it.** Run `pdd init` without `--says`. It writes nothing, and prints the output of the failing tests. Choose a short
   text that appears because of your file, such as the line with the name of the test. A text such as "FAILED" is too
   general, because another problem prints it too. Show the user the test command, the control and the text, and ask whether
   they agree.
7. **Write it.** Run the same command with `--says`. Use `--time-zone` when the user names their time zone or when pdd asks.
8. **Read the JSON.** Tell the user which files are new. For each file in `not_written`, show what must be added to theirs,
   and offer to do it. Repeat each warning. When `init` is not `done`, explain `reason` and `output`, and go back to the step
   that it is about.
9. **Say what comes next.** The user reads the new files and commits them. A session can run code with the user's rights, and
   `pdd.toml` lists the tools that it gets, so they should read that list. Then `/pdd:task` writes the first task.
</steps>

<example>
```bash
pdd init --test "cargo test --locked" --broken /tmp/pdd_control.rs --as tests/pdd_control.rs --says "test pdd_control ... FAILED"
```

`/tmp/pdd_control.rs` holds one test, `fn pdd_control() { panic!("this control must fail") }`, marked with `#[test]`.
</example>
