---
name: setup
description: Prepares a project for Proof-Driven Development (pdd), or brings a newer version of pdd into it. Checks the pdd program, helps choose the test command and a negative control, and runs `pdd init` or `pdd update`. Use when the user wants to set up, install, update or start using pdd in a project.
allowed-tools: Bash(pdd --version) Bash(pdd check)
---

You help the user prepare this project for pdd. pdd is a program that starts Claude Code sessions, checks their work
with gates that a session cannot change, and leaves each change for the user to read and merge.

<rules>
- The user approves and commits. Write no approval for them, and commit only when they ask.
- Let `pdd init` make `pdd.toml` and the gate files. It tries the gate before it writes it, and a gate that nobody
  tried proves nothing.
- Choose nothing for the user that changes what the gate checks. Propose, say why, and ask.
</rules>

<steps>
When `.pdd/files.toml` exists, the project has pdd already. Do steps 1 and 3, and then follow `<update>` in place of the others.
The user can still add a part, such as proofs. For that, run `pdd init` again with the same options and the new one.

1. **The program.** Run `pdd --version`. This plugin works with pdd 0.1. When the program is missing or has another
   version, say so, and ask whether you may install it. Do not install it before they agree. The directory of this skill has the
   script and the list of hashes, and the script refuses a download with another hash:

   ```bash
   sh SKILL_DIRECTORY/install_pdd.sh 0.1.0 SKILL_DIRECTORY/programs.sha256 ~/.local/bin
   ```

   When `~/.local/bin` is not in their `PATH`, tell them the line that adds it. Exit code 3 means that there is no ready program
   for this version or this computer. Then this needs Rust, and it takes some minutes. Ask again before you run it:

   ```bash
   cargo install --locked --git https://github.com/johnny-godoy/proof-driven-development --tag v0.1.0 pdd-driver
   ```

   When cargo says that the tag does not exist, there is no release yet. Tell the user, and stop.
2. **The repository.** `pdd init` runs in the top directory of a git repository that has a commit. It tries the tests on
   the last commit, so tell the user when `git status` shows changes that the tests need.
3. **A run that is going on.** When the file `plan/lock` exists, a run may be working. Do nothing before it ends: pdd
   cannot tell your changes from those of a session, and it throws its results away. When `pgrep -x pdd` shows no
   driver, the run was interrupted: tell the user, and propose `/pdd:run`, which goes on. Do not remove the file here.
4. **The test command.** Read the project's own files (`Cargo.toml`, `package.json`, `pyproject.toml`, `Makefile`, the
   CI configuration) and propose the command that runs all the tests. It runs in a fresh clone, so it must install what
   it needs: `npm ci && npm test`, not `npm test`. Then run it once in the project, and look at `git status`. Each new
   file that the tests leave, such as `__pycache__/`, must be in `.gitignore`, because a session that leaves one makes
   its work invalid.
5. **The negative control.** This is a file that must make the tests fail. It shows that the gate can say no. Propose a
   small new test that always fails, with a name that says so, such as `pdd_control`. Write it outside the project, in a
   temporary directory, because in the project it would break the real tests.
6. **The other parts.** Read the project, propose an answer to each of these with your reason, and ask once for all:
   - **CI.** pdd reads the address of the repository, and writes the files for GitHub or GitLab. `--ci github`,
     `--ci gitlab` or `--ci none` says it directly, for example when GitLab runs under another name. On another system, the CI of the project calls `pdd ci --base REV`.
   - **What a person can see.** `--visible templates/` for each directory or file where a change can be visible. A change there
     must then come with a script that shows it, and the pull request shows what the script makes.
   - **Proofs.** `--proofs` adds a Rust crate in `core/` that Verus verifies, the gates for each step of a unit, and the claims of
     the whole program in `claims/`. Propose it when the project has Rust code. Without it, pdd still does tasks, reviews and
     evidence.
7. **Try it.** Run `pdd init` with these options and without `--says`. It writes nothing, and prints the output of the failing
   tests. Choose a short text that appears because of your file, such as the line with the name of the test. A text such as
   "FAILED" is too general, because another problem prints it too. Show the user the test command, the control, the text and the
   parts, and ask whether they agree.
8. **Write it.** Run the same command with `--says`. Use `--time-zone` when the user names their time zone or when pdd
   asks.
9. **Read the JSON.** `init` says how it ended:
   - `done`: tell the user which files are new (`written`), in groups and not one by one, and repeat each of the `warnings`. A
     file in `not_written` exists already. Show what is missing in it, and add the lines for `.gitignore` when they agree. For
     `pdd.toml`, `Cargo.toml` and `trusted.toml`, show each part that theirs does not have, and let them decide.
   - `not complete`: a file of pdd exists with other content, or the configuration has a problem. `next` says which, and
     `held_back` lists the files that wait for it. Show the difference and what it changes in the check, and let the user
     decide. Do not mix the files of two gates.
   - `not done`: nothing was tried or the gate does not work. Explain `reason` and `output`, and go back to the step
     that it is about.

   Tell the user the `time_zone` that pdd took, because due dates count in it. On a server it is often not theirs.
10. **Fit it to the project.** Propose each of these that applies, and write it when the user agrees:
   - With CI, copy `programs.sha256` from the directory of this skill to `.pdd/programs.sha256`. CI then installs the ready program and
     checks its hash. Without the file, CI builds pdd each time, which takes minutes.
   - `.pdd/rules.md` holds the rules that CI checks. Add the line `@.pdd/rules.md` to their `CLAUDE.md`, so that Claude also follows them
     when it works without pdd. A commit may change 400 lines without a reason. When their commits are often larger, propose
     another number for `most_lines` in `pdd.toml`, or to take the table `[commits]` out.
   - `.pdd/ci_setup.sh` is theirs. It holds what the tests need on a new computer, such as the installation of packages. Take it
     from the CI that the project has. A gate runs the test command in a clone of its own, so what that command installs
     itself does not go here.
   - Each gate file in `.pdd/gates/` can have a list `harmless`: a change of only those files leaves the gate out. Propose the
     directories that it never reads, such as `docs/`.
   - Ask which files decide what is right in this project, such as the text of a law or a standard. Add them to `pdd.toml`, and
     each approval and each pull request then lists every change there. pdd protects its own files by itself.

     ```toml
     [protected]
     paths = ["docs/law/"]
     ```
   - With `--visible` and pages of their own, show them the check that a page works for everyone: keyboard, contrast, names and narrow
     screens. `node .pdd/tools/page_check/check.mjs PAGE` takes a file or an address of a server that runs, and `CHROME` names the
     browser. It needs `npm ci --prefix .pdd/tools/page_check` once. A session runs it in the script that shows a page. Try it on
     one page now, because an old page often has findings, and ask whether they want tasks for them.
   - With proofs, `bash .pdd/tools/install_verus.sh` installs the right verifier and prints its path, and the variable `VERUS`
     must hold that path when pdd runs. It downloads a program, so ask first.
   - On GitLab, `.gitlab-ci.yml` must include `.gitlab/pdd.yml`. When the file was there before, propose the lines from `not_written`.
     When its list `stages` has no `test`, name one of its stages in `.gitlab/pdd.yml`. Tell the user to protect the main branch and
     to turn on "Pipelines must succeed", because without that a red merge request can still be merged.
   - On GitHub, tell the user to protect the main branch and to require the check `gates`, because without that a red pull request
     can still be merged. The first pull request, which brings the gates, checks nothing, and the table says so.

   Then run `pdd check`.
11. **Say what comes next.** The user reads the new files and commits them. A session can run code with the user's
    rights, and `pdd.toml` lists the tools that it gets, so they should read that list. When the file has the comment
    "Add a rule for your test command", sessions cannot run the tests. Propose a rule such as `Bash(npm test:*)`, and add
    it when they agree. Ask where the sessions of pdd should run, and write their answer as `place` in `[worker]`: `"here"`, on the
    computer where pdd runs, or `"cloud"`, where each task gets a cloud session of its own. The cloud needs a repository on
    GitHub that Claude Code can reach, and a run that is started from a cloud session. Then `/pdd:task` writes the first task.
</steps>

<update>
`pdd update` brings the files of the installed version, and joins them with what the user changed. It never changes the files
that are theirs, such as `pdd.toml`, `trusted.toml`, `Cargo.toml` and `.pdd/ci_setup.sh`.

1. It starts only when `git status` shows nothing, because then git can take it back. Tell the user what is in no commit, and
   let them commit or stash it.
2. Run `pdd update`, and read the JSON. `update` says how it ended:
   - `done`: tell the user the versions (`from`, `to`), which files are new or replaced (`written`), `joined` with their changes, or
     `removed`, and each of the `warnings`. In `left` are files that pdd did not touch, with the reason.
   - `not complete`: `next` says what to do. In each file of `conflicts`, git marked the place that both changed. Show the user
     both texts, propose one with your reason, and write it when they agree. For a file in `not_written`, pdd does not know what
     it wrote before. While one of the checks is there, no file changes, and `held_back` lists the ones that wait.
   - `not done`: nothing changed. Explain `reason`.
3. With CI, copy `programs.sha256` from the directory of this skill to `.pdd/programs.sha256` again, because each version has other
   hashes.
4. These files decide what counts as checked. So show the user `git diff` in groups, and let them commit.
</update>

<example>
```bash
pdd init --test "cargo test --locked" --broken /tmp/pdd_control.rs --as tests/pdd_control.rs --says "test pdd_control ... FAILED"
```

`/tmp/pdd_control.rs` holds one test, `fn pdd_control() { panic!("this control must fail") }`, marked with `#[test]`.
</example>
