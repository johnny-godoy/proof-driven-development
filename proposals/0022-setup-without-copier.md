# Proposal 0022: The plugin sets up any repository, without Copier

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-28), as orchestrator |
| Method | `docs/method.md` at `3b2667cac305cf2dc1ac3c3b2d0af5a861fcb7f9`, section "Packaging" |
| Requires | Proposals 0012 and 0021 (accepted) |
| Supersedes | In proposal 0021: the use of Copier (`copier copy`, `copier update`) and the question about GitHub. In proposal 0012: the rejection of a compiled program with each release |
| Touches the trust root | Yes: `docs/method/`, `stage0/`, `.github/workflows/`, `.pdd/schemas/` and `.pdd/controls/`. The list is below |

## Abstract

A user of pdd should need only the plugin. Today they also install Copier, type its command and answer its questions, or they get no
proofs, no CI and no evidence in pull requests. This proposal moves that work into `pdd init`: it writes every file that a
repository needs, with CI for GitHub or GitLab. A new command, `pdd update`, brings newer files later. Copier goes away.

## What a user does

| When | They do | What happens |
| --- | --- | --- |
| Once | Install the plugin | |
| Once | `/pdd:setup` in any git repository | Claude reads the project, proposes each answer and asks. With a yes, it installs the `pdd` program and runs `pdd init` |
| Once | Read the new files and commit them | The gates count from the next pull request on |
| After a release | `/pdd:setup` again | Claude installs the new version and runs `pdd update`. The user's own changes stay |

An example: a Python project on GitLab. Claude finds `pyproject.toml` and the address of the repository. It proposes `pytest` as the
test command, GitLab as the CI, and `templates/` as the directory that a person can see. The user says yes, and the files are there.

## What `pdd init` writes

It asks nothing itself. The skill asks, and gives the answers as options.

| Files | When |
| --- | --- |
| `pdd.toml`, the lines for `.gitignore`, the gate for the project's tests | Always, as today |
| CI, and one format for each pull request or merge request | `--ci github` or `--ci gitlab`. Without the option, pdd looks at the address of the repository. `--ci none` writes none |
| The gates for proofs, the pinned verifier, the core crate, the claims | `--proofs` |
| The check that a visible change has evidence | `--visible templates/`, once for each path |

The rule of today stays: `pdd init` changes no file that exists. It prints what is missing there, and the skill proposes the change.

**Proofs still mean Rust**, because Verus is the only verifier that pdd supports. A project in another language gets everything else.
Its claims then rest on tests, and the table of claims shows that lower level.

## CI for what the project uses

- **The checks are the same everywhere.** Each CI file only installs pdd and runs `pdd ci --base REV`. With another CI system,
  the user calls this command there.
- **What the project's tests need goes into one script**, `.pdd/ci_setup.sh`. The skill proposes its content, for example the
  installation of Python packages. GitHub and GitLab run the same script, and an update of pdd never touches it.

| | GitHub | GitLab |
| --- | --- | --- |
| File | `.github/workflows/pdd.yml` | `.gitlab/pdd.yml`, and one `include` line in `.gitlab-ci.yml`. When that file exists, the skill proposes the line |
| Table of the gates | In the summary of the job | In the log of the job, and as a file linked in the merge request |
| Evidence of a visible change | A comment with the pictures | A link in the merge request |
| Format of the description | `pull_request_template.md` | `merge_request_templates/Default.md` |

**Why GitLab gets a link and not a comment:** the token that GitLab gives a job can read comments, but not write them. A comment
would need a token with more rights that the user makes and stores. A link needs none, and the reviewer still stays in GitLab.

## How an update keeps the user's changes

`pdd init` records in `.pdd/files.toml` its version, the answers, and the git hash of each file that it wrote. For each file,
`pdd update` then compares three texts: the one pdd wrote, the user's, and the new one.

- Changes in different places are joined.
- Changes in the same place give a normal git conflict, and the user decides.
- The text that pdd wrote comes from the user's own git history, through the hash. When it is not there, as in a shallow clone,
  pdd leaves the file as it is and prints the new one.
- `pdd update` refuses to start when there are changes without a commit, so `git restore` always takes the update back.

The `pdd` program carries the files of its own version. So the files, the program and the version that CI installs always match.
With Copier they could differ.

## Installing the program without Rust

Today `cargo install` builds the program, so a Python user must first install Rust. Each release will therefore have ready programs
for Linux and macOS, made by a workflow, with their hashes in the plugin. The skill asks, downloads one and checks its hash. CI does
the same. `cargo install` stays as the other way.

The program cannot be a file in the plugin's `bin/` directory: claude.ai and Cowork refuse to install such a plugin.

## What was tried

On 2026-12-28:

| Question | Result |
| --- | --- |
| Can git alone join the three texts? | Yes, `git merge-file` joined two changes in different places, and showed a conflict for two in the same place. The old text came from the history through its hash |
| Can the program carry the files, when the template holds links to our scripts? | Yes, a small program installed with `cargo install --git` printed the text behind such a link |
| How large are they? | 174 kB for all files of the template |

The facts about GitLab and about plugins come from their documentation. Nothing ran on GitLab yet.

## Changes to the method

Two cells of the section "Packaging" in `docs/method/packaging.md` name another way. The new texts:

- In the table of the parts, row Template: "`pdd init` writes it into any repository, and `pdd update` brings newer versions and keeps
  the project's changes"
- In the table of the rejected ideas, row "One install that holds everything", column Instead: "Plugin, driver, configuration and
  template as separate parts. The driver carries the template of its own version, and the gates run without the plugin"

The reason in that row stays true: the plan and the gates run in CI and at night, without Claude Code.

## Changes to the trusted base

Accepting this proposal approves these changes:

1. `docs/method/packaging.md`: the two texts above, with the lines that the gates require.
2. `stage0/`: `try_template.py` makes its projects with `pdd init` and `pdd update`, `gate_reaches_users.py` reads the new list of files,
   and the pinned Copier goes away (`install_copier.sh`, `copier.txt`).
3. `.github/workflows/`: the job `template` in `stage0.yml` builds pdd in place of Copier, and a new workflow makes the programs of a
   release. That workflow starts only when you push a version tag.
4. `.pdd/schemas/` and `.pdd/controls/`: a schema for `.pdd/files.toml`, with examples that it must accept and refuse.

pdd also adds the CI files of GitLab to the files that it protects in every project.

## Order of the work

| Part | Content |
| --- | --- |
| 1 | `pdd init` writes the files, with CI for GitHub and `.pdd/ci_setup.sh` |
| 2 | `pdd update`, and Copier goes away, with the new texts of the method |
| 3 | GitLab |
| 4 | The ready programs, and `/pdd:setup` installs them |

The template of proposal 0021 stays the source of the files, so none of its work is lost. Its part 6 goes on at the same time.

## Rejected ideas

| Idea | Why not |
| --- | --- |
| Keep Copier, and let the skill run it | The user needs Python and one more tool, and two versions can differ. The gain is an update command, which git gives us with little code |
| Let Claude write the files itself | The files would differ in each project, and nobody could test or update them |
| The gates stay in the plugin, and nothing goes into the repository | CI runs without Claude Code, and a reviewer could not see when a check changes |
| Support more CI systems now | `pdd ci` works in each of them already. A ready file comes when a user asks for one |

## Limits

- The files for GitLab are only checked against its published schema until a real project runs them. That run goes into `VERIFICATION.md`.
- Windows has no ready program. There, `cargo install` is the way to try, and nobody has tested it.
- No release exists yet, so the first real setup from the plugin alone comes with `v0.1.0`.

## How we know that it works

- A test sets up four new repositories with one command each: Rust and Python, on GitHub and on GitLab. In each one, the tests pass,
  `pdd check` passes, and `pdd ci` refuses a bad change.
- A second test changes a file, updates to a newer version, and finds both changes. A third one does it with a clash.
- An existing file is never changed. A test compares every file before and after.
- The evidence for each part is in its pull request.

## Change History

- 2026-12-28: First version, after the owner said that a user should need only the plugin, that init should set up the files and the
  CI, and that it should work on GitLab too, with the focus on GitHub.
- 2026-12-28: Accepted. The owner merged this text, after the question whether they accept it.
- 2026-12-28: Part 1 is built: `pdd init` writes the files, with CI for GitHub and `.pdd/ci_setup.sh`.
- 2026-12-28: Part 2 is built: `pdd update`, and Copier is gone. One detail is new. After a join, no commit holds the text of pdd
  alone, so pdd keeps it in `.pdd/originals/` for the next update. The texts of the method come in a change of their own.
- 2026-12-28: Part 3 is built: the files for GitLab. The evidence is one page with the videos in it. The jobs also ran in
  gitlab-ci-local, a program that reads the files of GitLab, which is more than the schema alone. No real GitLab ran them yet.
- 2026-12-28: Part 4 is built: the ready programs. One detail is new. A program cannot hold its own hash, so `pdd init` cannot write
  it for CI. The setup skill copies the list of the plugin to `.pdd/programs.sha256`, and CI checks the download with it.
