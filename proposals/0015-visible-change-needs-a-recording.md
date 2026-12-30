# Proposal 0015: A visible change needs a recording

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-25), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Reports for the auditor" |
| Requires | The recording scripts in `evidence/` |
| Questionnaire | `questionnaires/0014-show-and-check.toml`: the owner asked for this proposal |
| Touches the trust root | Yes: a new gate in `stage0/` with its controls, a list in `trusted.toml`, and one step in `.github/workflows/stage0.yml` |

## Abstract

The method wants a recording for each change that a person can see or use. Nothing checks it, and so the agent forgot it:
"answer a question while pdd runs" was merged with test results only. This proposal adds a check that fails until a change
says how it is shown. CI also makes the recording again, so an old recording cannot hide that the feature broke.

## What you notice

- A pull request that changes the driver, the plugin or a page for you fails its check until it says how it is shown.
- The pull request has a link to the video or the live page.
- When there is nothing to see, the check prints the reason that the agent gave. You can disagree and not merge.

## The change

**1. The commit says how the change is shown.** One of these lines stands at the end of a commit message:

| Line | Meaning |
| --- | --- |
| `Shown-By: evidence/answer-during-a-run.sh` | This script makes the recording or the live page |
| `Shown-By: nothing to see, <reason>` | For example "nothing to see, only the names of two functions changed" |

**2. A new gate in stage 0, `shown`.** It looks at the files that the pull request changes. When one of them is on the list
below, at least one commit of the pull request must have the line, and the named script must exist. The list is in
`trusted.toml`, so an agent cannot make it shorter without your approval:

- `driver/src/`
- `plugin/`
- `scripts/render_questionnaire.py`

**3. CI makes the recordings again.** One step runs each script that a commit of the pull request names. The script fails
when the program does not do what a caption says. The recording of today takes about half a minute.

**4. Controls.** The gate must reject a change of the driver without the line, a line that names a missing script, a line
that names a file outside `evidence/`, and "nothing to see" without a reason. It must accept a good line of each kind, and
a change outside the list without any line.

## Why the agent has to say it

A program cannot decide whether you can see a change. "Answer a question while pdd runs" changed mostly a file in the
middle of the driver, and a list of visible files would have missed it. So the list is wide, and the agent must answer the
question each time. That stops what happened here, which was forgetting.

## What this does not do

- **It does not judge the reason.** An agent can write "nothing to see" when there is something. The reason is in the
  output of the check, and the reviewer gets the task to question it.
- **It does not judge the recording.** Whether it shows the right thing is your decision. The method gives it to you.
- **It does not show a real Claude session.** The recordings use a stand-in for the agent, because a real session costs
  money and gives another result each time.
- **It counts for this repository only.** Other projects get it with the template of proposal 0012.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Look for a link in the text of the pull request | Stage 0 reads only the repository, and a link says nothing about what is behind it |
| Keep the videos in the repository | They are generated files. They make it large, and they get old without a sign |
| Ask for a recording for every change | Most changes have nothing to see, and a rule that is mostly noise gets ignored |

## Change History

- 2026-12-25: Draft. The owner asked for it on the page of questionnaire 0014 ("Yes. Write that proposal.").
- 2026-12-25: Accepted by the owner in chat, for all open pull requests, this text included: "everything is either merged
  or I enabled automerge (which means i approve contingent on ci actually being green)".
- 2026-12-27: The owner asked in chat that the evidence is in the pull request itself: "One idea is adding a CI job that runs the
  new evidence script and poats a commetn or edits the PR body to contain the result. This way, artifacts are not commited, get
  associated to the pr and the reviewer doesn't need to get their local setup to run anything." The job `evidence` makes it, and
  the job `show-evidence` puts it into one comment.
