---
name: setup
description: Prepares a project for Proof-Driven Development (pdd). Checks the pdd program, helps choose the test command and a negative control, and runs `pdd init`. Use when the user wants to set up, install or start using pdd in a project.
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
1. **The program.** Run `pdd --version`. This plugin works with pdd 0.1. When the program is missing or has another
   version, say so and give the user this command. Do not run it before they agree, because it installs a program:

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
6. **Try it.** Run `pdd init` without `--says`. It writes nothing, and prints the output of the failing tests. Choose a
   short text that appears because of your file, such as the line with the name of the test. A text such as "FAILED" is
   too general, because another problem prints it too. Show the user the test command, the control and the text, and ask
   whether they agree.
7. **Write it.** Run the same command with `--says`. Use `--time-zone` when the user names their time zone or when pdd
   asks.
8. **Read the JSON.** `init` says how it ended:
   - `done`: tell the user which files are new (`written`), and repeat each of the `warnings`. A file in `not_written`
     exists already. Show what is missing in it, and add the lines for `.gitignore` when they agree. For `pdd.toml`,
     show each table that theirs does not have, and let them decide.
   - `not complete`: a file of the gate exists with other content, or the configuration has a problem. `next` says
     which. Show the difference and what it changes in the check, and let the user decide. Do not mix the files of two
     gates.
   - `not done`: nothing was tried or the gate does not work. Explain `reason` and `output`, and go back to the step
     that it is about.

   Tell the user the `time_zone` that pdd took, because due dates count in it. On a server it is often not theirs.
9. **The template.** It brings the files that make a project ready for proofs and for pull requests, and it can update them
   later. Say which files it adds, and ask whether the user wants it. pdd also works without it. It needs the program
   Copier 9.19.3 or newer, and `uvx copier` runs it without an installation. The user types this command themselves,
   because it asks three questions:

   ```bash
   uvx copier copy gh:johnny-godoy/proof-driven-development .
   ```

   Never add the option `--trust`: this template runs no code, so a request for it means that something is wrong. When
   Copier says that a file exists, let the user decide about it. Then do what its last message says, for example add
   "core" to the members in `Cargo.toml`. Tell the user that `uvx copier update` brings newer versions and keeps their
   changes.

   With proofs, the template also brings the gates that check each step of a unit, and the one for the claims of the whole
   program in `claims/`, which `pdd claims` shows. They need Verus: `bash
   .pdd/tools/install_verus.sh` installs the right version and prints its path, and the variable `VERUS` must hold that path
   when pdd runs. Propose the rule `Bash(python3 .pdd/tools/unit_gate.py:*)` for the list of tools in `pdd.toml`, so a session
   can check its own work. When their `pdd.toml` has no retries for the kinds `unit-spec`, `unit-statements`, `unit-attack`,
   `unit-kill` and `unit-code`, propose 2 for each. Then run `pdd check`.

   With GitHub, the template also brings the workflow `pdd.yml`, which runs `pdd ci` on each pull request. Read what the
   tests of the project need, and propose those steps for it. Each gate file has a list `harmless`: a change of only those
   files leaves the gate out. Propose the directories that no unit reads. The first pull request, which brings the gates,
   checks nothing, and the table says so. Tell the user to protect the main branch on GitHub and to require the check
   `gates`, because without that a red pull request can still be merged.
   The third question asks for the directories where a change can be visible to a person. Read the project and propose them
   before the user types the command. A change there must then say how it is shown, and the workflow `evidence.yml` runs the
   script that it names and puts the result into the pull request. Propose the steps that such a script needs in that
   workflow, and a rule such as `Bash(bash evidence/:*)` in `pdd.toml`, so a session can try its script.
   Then ask which files decide what is right in this project, such as the text of a law or a standard that the code follows.
   Propose those that you found, and add them to `pdd.toml` when the user agrees. Each approval and each pull request then
   lists every change there. pdd protects its own files, the gates and the workflows by itself.

   ```toml
   [protected]
   paths = ["docs/law/"]
   ```
10. **Say what comes next.** The user reads the new files and commits them. A session can run code with the user's
    rights, and `pdd.toml` lists the tools that it gets, so they should read that list. When the file has the comment
    "Add a rule for your test command", sessions cannot run the tests. Propose a rule such as `Bash(npm test:*)`, and add
    it when they agree. Then `/pdd:task` writes the first task.
</steps>

<example>
```bash
pdd init --test "cargo test --locked" --broken /tmp/pdd_control.rs --as tests/pdd_control.rs --says "test pdd_control ... FAILED"
```

`/tmp/pdd_control.rs` holds one test, `fn pdd_control() { panic!("this control must fail") }`, marked with `#[test]`.
</example>
