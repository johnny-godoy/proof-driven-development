# Proposal 0021: A template brings our improvements to every project that uses pdd

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-27), as orchestrator |
| Method | `docs/method.md` at `3b2667cac305cf2dc1ac3c3b2d0af5a861fcb7f9`, sections "Packaging" and "The engineering standard" |
| Requires | Proposals 0012, 0014, 0015, 0017 and 0020 (accepted) |
| Supersedes | The part "no template" of decision 0001 |
| Touches the trust root | Yes: `stage0/`, `.github/workflows/`, `.pdd/schemas/`, `.pdd/gates/` and `.pdd/controls/`. The list is below |

## Abstract

Many improvements that you asked for work only in this repository: the gates of a unit, evidence inside the pull request, fast CI,
one format for pull requests. A user of pdd gets none of them. This proposal adds a project template. A user types one command to get
these files, and another one later to get our newer versions, without losing their own changes. A check in our CI then fails when an
improvement stays here only.

## What a user does

| When | They type | What happens |
| --- | --- | --- |
| Once | `pdd init --test "npm test" ...`, as today | A gate for their tests, tried on a file that breaks them |
| Once | `copier copy gh:johnny-godoy/proof-driven-development .` | Three questions, then the files of the template |
| After a release of pdd | `copier update` | The newer files. Their own changes stay. A clash shows up as a conflict, as in git |

`/pdd:setup` leads through the first two and explains each new file. pdd still works without the template, as it does today.

The three questions, with the recommended answer first:

1. **Do you want proofs?** Yes, when the project has Rust code. It adds the core crate, the pinned verifier, the gates of a unit and
   the table of claims.
2. **Do you use GitHub?** Yes. It adds the workflow and the format for pull requests.
3. **Which directories can change what a person sees?** For example `src/pages/`. A change there must then come with evidence.

## What was tried

On 2026-12-27, with Copier 9.19.3 and the scripts of `main`:

| Question | Result |
| --- | --- |
| Can the template use the scripts of this repository, and not copies of them? | Yes. A link in the template becomes a normal file in the project |
| Does an update keep the user's changes? | Yes. The user added a line to a file, and the new version changed another line of it. Both were there after the update |
| Do the gates of a unit work in a project with no units? | Not yet. A gate counts only when it refuses its examples of bad work. 3 of the 11 examples were refused. The other 8 gave no result, because they are built on the unit `events` of this repository |
| Does the gate for claims work there? | Not yet. 3 of 5 examples were refused. The other 2 need code of this repository |

So most of the work is in the examples and not in the gates.

## The slice

### 1. The template

The directory `template/` holds the files, and `copier.yml` the questions. Every script in it is a link to the one that this repository
uses, so there is one version and we use what we ship. In a project the scripts are in `.pdd/tools/`, away from the user's own.

- **The template runs no code when it is copied or updated**, so Copier does not need the option `--trust`. A check refuses a
  template that would.
- **The user owns some files after the first copy**, and an update never touches them: `trusted.toml` and the rules for agents.
- **Copier 9.19.3 or newer** is needed. It is the version that was tried, and many releases of this year closed security holes, two of
  them this month.

### 2. The gates of a unit, and of claims

They get examples of bad work that bring their own small unit, so they work in an empty project. `pdd init` also gives each step of a
unit two retries in `pdd.toml`, as we have here.

### 3. CI that runs only what matters

A new command, `pdd ci --base REV`, runs the project's gates on a change, with their examples, and prints one table. It is the code
that `pdd run` uses already, so CI and your computer agree. It works like this:

- For each unit that the change can affect, it runs the gates of the last check of that unit.
- Each other gate runs, unless every changed file is on its list of harmless paths. For example, a change of `docs/guide.md` runs
  no mutants.
- The lists and the gates come from the base branch, so a change cannot loosen its own checks. A file on no list runs everything.

The workflow installs one pinned version of pdd and calls this command.

### 4. Evidence inside the pull request

A project gets what [pull request 78](https://github.com/johnny-godoy/proof-driven-development/pull/78) built here: the gate that asks
how a visible change is shown, the job that runs the scripts, and the job that writes the comment.

One thing is new. Here an agent writes the line `Shown-By:` into the commit. In a project pdd makes the commits, so the session names
the script in its result file, and pdd writes the line. The instructions of the agent that writes the code say so.

### 5. The pull request

`pdd pull-request NAME` prints the title and the text for a finished task or unit in our format. pdd fills in what it knows: what
you decide, the protected files that changed, the level of each claim and what no check covers. The words under "What changes" come from
the session, and the text says so.

`/pdd:run` offers to open the pull request, ready for review. It asks first, because others can see it.

### 6. Files that the project protects

A project names its own in `pdd.toml`, for example the text of a law that the spec follows:

```toml
[protected]
paths = ["docs/law/"]
```

The page of an approval then also lists changes there. The files that pdd protects by itself stay on the list, and nobody can take
them off. This repository adds `docs/method/` and `stage0/`, which are missing on the page today.

### 7. Checks that only a person can do

A new skill, `/pdd:handoff`, writes a file like our `VERIFICATION.md`: what to check on your own computer, in which order, what to
write down, and where the results go. It starts from the claims that are MISSING because a program cannot check them. The page check
for keyboard and contrast is a script of the template, for projects with web pages of their own.

### 8. The rules for agents

A file `.pdd/rules.md` holds the rules that helped here and that a program checks: one purpose for each commit, a limit on its size, no
skipped hook. `CLAUDE.md` of the project gets one line that points to it. A rule without a check stays out, because the method
calls it a wish.

### 9. Nothing stays here only

A check in our CI lists every gate, workflow job and script of this repository. Each one must be in the template, in the program or in
the plugin, or on a list with the reason why a user does not need it. For example, the check of `docs/method.md` stays here, because no user
has that file. Then your rule that every improvement also reaches the users no longer depends on my memory.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| In a new project from the template, each gate refuses each of its examples | SAMPLED ON CODE | CI renders the template for each combination of the answers, and runs all examples there |
| An update keeps a change of the user | SAMPLED | A test makes a project, changes it, and updates it |
| A change cannot loosen the checks that CI runs on it | SAMPLED ON CODE | Tests that change the gates and the lists in the same pull request |
| Copying or updating the template runs no code | SAMPLED | A check of `copier.yml`, with a bad example |
| An improvement that stays here only makes CI fail | SAMPLED ON CODE | A planted script that is on no list |
| A person who has not seen this repository gets a working project | MISSING | Somebody has to try it. It is the second project that the release needs (proposal 0012) |

Three rules of the method about the template are left out in `spec/coverage.toml` today. They become rules with a check.

No new unit for the core. The choice of what CI may leave out decides whether work is checked, so it could become one. I propose tests
first, as for our own CI.

## Changes to the trusted base

Accepting this proposal approves these. Each lands in the pull request that needs it:

1. `stage0/`: its scripts find the project from the place where the template puts them, `gate_shown.py` and `evidence.py` read their
   paths from the project, and the check of section 9 is new, with its self-tests.
2. `.github/workflows/stage0.yml`: one job that renders the template and runs its gates, with a pinned Copier.
3. `.pdd/schemas/`: `[protected]` in `pdd.toml`, the harmless paths in a gate file, and the evidence script in the result file.
   Each with its controls.
4. `.pdd/controls/`: the examples for the gates of a unit and of claims, rewritten so that they need no unit of this
   repository. The gates must refuse each one for the same reason as before.

## Order of the pull requests

1. The template with its questions, the CI job that renders it, and the check of section 9 with all that is missing on its list.
2. The gates of a unit and of claims, with their new examples.
3. `pdd ci` and the workflow.
4. Evidence, with the new field of the result file.
5. `pdd pull-request`, the format, and `/pdd:run`.
6. `[protected]`, `/pdd:handoff`, the page check and the rules for agents.

Parts 2, 3 and 6 can be built at the same time after part 1. Each one takes its rows off the list of what is missing in
`docs/what-users-get.md`. At the end that list is empty.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Put the scripts of the gates into the program `pdd` | Shorter for the user, but the gates would no longer be in the repository that they judge. The method wants the template and the driver to have separate versions |
| Write our own update command in place of Copier | Keeping the user's changes is the hard part, and Copier does it already. The method names it as its example |
| A second repository for the template | The scripts would exist twice, and one copy would get old |
| A GitHub action that others name in their workflow | A project would run code from here that is not in its own repository, and it helps only on GitHub |
| Let `pdd init` call Copier | pdd would then need Python and a network for its first step. The skill leads through both |
| Copy every rule of our `CLAUDE.md` | Most are about this repository. A rule without a check is a wish |

## Limits

- **Proofs work for Rust with Verus only.** Another verifier needs its own gates. The rest of the template works for any language.
- **Only GitHub** gets a workflow. On another service a project can call `pdd ci` itself, without the evidence comment.
- **The user needs `uv` or Python for Copier.** Without it they get no template.
- **The user must protect their main branch themselves.** A template cannot change that setting. `/pdd:setup` says how.
- **Not in here:** strict linting, layer rules and the other parts of the engineering standard that this repository does not
  enforce yet. They come to the template when they work here.

## Open Issues

1. A CI run installs pdd from its source, which took 55 seconds in proposal 0012. A cache helps after the first run.
2. The template gets the version of the tag of a release. Before the first release, a project gets the newest commit of `main`.

## Sources

Read on 2026-12-27, from the repository of Copier: its
[configuration guide](https://github.com/copier-org/copier/blob/master/docs/configuring.md) and its
[list of changes](https://github.com/copier-org/copier/blob/master/CHANGELOG.md).

## Change History

- 2026-12-27: Draft. The owner asked for it in chat ("write the project template proposal").
- 2026-12-28: Accepted. The owner merged this text, after the question whether they accept it with its three recommendations.
- 2026-12-28: Part 1 is built: the template, the CI job that tries it, and the check that nothing stays here only.
- 2026-12-28: The gates of a unit from part 2 are built. The gate for claims follows on its own, because it must learn where the tests of
  a project are.
- 2026-12-28: Part 2 is complete: the gate for claims finds the tests of any Rust package.
- 2026-12-28: Part 3 is built: `pdd ci` and the workflow. A check of approved statements in CI is still missing, and is on the list.
- 2026-12-28: Part 4 is built: the gate, the field `shown_by`, and the workflow that shows the evidence.
- 2026-12-28: Part 5 is built: `pdd pull-request`, and `/pdd:run` offers to open the pull request.
- 2026-12-28: Section 6 is built: `[protected]` in `pdd.toml`. `pdd ci` lists each change of a protected file too.
- 2026-12-28: Section 7 is built: `/pdd:handoff`.
- 2026-12-28: The check of approved statements that part 3 left open is built: the gate `approved`. It compares with the base, so a
  project needs no list of numbers for its mutants.
- 2026-12-28: The page check of section 7 is built. It also knows pages that are not made like ours.
- 2026-12-28: Section 8 is built: `.pdd/rules.md`, and `pdd ci` checks the size of a commit. "One purpose for each commit" and "no
  skipped hook" stay out, because no program can see them afterwards. With this, every part of the proposal is built.
