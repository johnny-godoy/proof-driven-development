# Proposal 0019: Split the method into one file for each topic

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-27), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, the whole file |
| Requires | Decision 0002, answer 37 (the owner chose to split the method) |
| Touches the trust root | Yes: `docs/method.md`, a new directory `docs/method/`, and `stage0/` (the check that each claim names a version of the method, its shared code and its controls) |

## Abstract

`docs/method.md` has 28,461 words. An agent that needs one rule must search or load all of it. This proposal moves the text, with
no word changed, into 14 files by topic. `docs/method.md` stays as a short index. No statement becomes stale, because the files
joined in the order of the index are the same text as before.

## The files

They go into `docs/method/`. The cuts are only between chapters, so the order of the text stays.

| File | What it holds | Words |
| --- | --- | --- |
| `overview.md` | Summary, assurance map, why this method | 1,284 |
| `the-loop.md` | Choosing the verifier, the loop | 2,308 |
| `spec-and-guarantees.md` | Spec and properties, checks before the freeze, guarantee levels | 2,723 |
| `roles-and-prompts.md` | Roles and isolation, the org chart, prompts | 3,027 |
| `parallel-work.md` | Orchestrating parallel work | 1,577 |
| `running-on-claude-code.md` | The driver and its sessions | 2,125 |
| `packaging.md` | The plugin, and what it takes from others | 2,280 |
| `talking-to-people.md` | Reports, questions, blockers, the review loop | 1,839 |
| `gates-mutants-and-tests.md` | Gates, oracles, mutants, engineering standard, tests | 3,385 |
| `guards-and-assumptions.md` | Guards, what is outside the core, assumptions, choosing what to prove | 1,526 |
| `limits-and-comparisons.md` | Limits, other methods, lessons, rejected ideas | 4,378 |
| `proposals.md` | How proposals work | 906 |
| `starting-a-project.md` | Starting a new project | 800 |
| `sources.md` | Sources | 313 |

Example: an agent that writes a gate reads the index and `gates-mutants-and-tests.md`, about an eighth of today's text.

## The rules for a version of the method

1. **The text of the method** at a commit is the files that the index links to, joined in that order. At a commit without
   `docs/method/`, it is `docs/method.md`, as today.
2. **A claim is stale** when this text differs from the text at the commit that the claim names. This is today's rule with a new
   place to read from.
3. **A version of the method** is a commit that changed `docs/method.md` or a file in `docs/method/`.
4. **The index holds no rules,** and says so. It links to each file in `docs/method/` exactly once. A file with no link, a link
   to no file, and a second link each fail the check. Without this, a rule could be in a file that no check reads.

So the split makes no claim stale, and stage 0 itself shows that no word was lost: if one byte differs, the check fails for each
statement that is up to date today.

## What changes

| Part | Change |
| --- | --- |
| `docs/method.md` | Becomes the index |
| `docs/method/` | The 14 files |
| `stage0/lib.py`, `stage0/gate_method_commit.py` | One function gives the text of the method at a commit, and the check uses it |
| `.pdd/controls/` and `stage0/selftest.py` | New cases: a split that keeps the text passes; a changed word, a lost file, a file with no link and a link that is there twice each fail |
| `scripts/check_extraction.py` | Looks for quotes in the same joined text |
| `driver/src/unit_state.rs` | The commit that it gives to the statement writer also counts changes in `docs/method/` |
| `.pdd/gates/stage0-fast.toml`, `CLAUDE.md` | Name `docs/method/` beside `docs/method.md`, with the same protection |

CI needs no change: `docs/` is on no list of harmless files, so a change of the method still runs every check.

## The pages for you

You also asked for HTML with pictures. That is a second pull request, because it touches nothing that is protected. A script makes
three pages from these files, and like every generated file they are not committed: the method, how pdd runs it, and background
(limits, comparisons, sources). The Markdown files stay the only source.

## How this was tried

A script made the cuts on a copy. The 14 files joined are identical to today's 169,928 bytes. No code block is cut in two, and the
text has no link to one of its own chapters that would break. The changed check itself is not built yet.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| A claim goes stale only when the file of its topic changes | It would save work when the method changes. But a claim that names too few files would hide a change, and no program can see that. It can come later as its own proposal |
| Three Markdown files, one for each page | About 9,000 words each: an agent would still load much more than it needs |
| Rewrite and shorten the text in the same step | Then nobody can check that the split lost nothing. A shorter text is a change of rules, and needs its own review |
| Numbers in the file names, for the order | The index gives the order, and a new file would rename the others |
| Keep the whole file too, and generate the parts | Two copies of each rule, and agents would still find the big one in a search |

## Open Issues

1. A sentence such as "as the chapter on gates says" now points to another file. The index makes that file easy to find, and the
   words stay as they are.
2. `git blame` shows the split as the last change of each line, unless it is asked to follow moved text (`git blame -C -C`).

## Change History

- 2026-12-27: Draft. The owner asked in chat for the split ("you can in parallel write the splitting pr").
- 2026-12-27: Accepted. The owner merged the pull request that says that merging approves the named changes.
