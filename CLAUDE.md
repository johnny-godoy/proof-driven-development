# CLAUDE.md

<project>
pdd is a Claude Code plugin plus a driver that runs Proof-Driven Development with Adversarial Mutants (PDD). This
repository builds pdd with PDD itself. `docs/method.md` is the index of the method, which is in `docs/method/` with one
file for each topic: read only the files that your task needs. The method is the source of truth for the spec of pdd. Git
versions it: each extraction, statement and report names the commit of the method that it was taken from, so a
reader can tell which version of the method a claim rests on. When this file and the method disagree, the method wins,
and the difference is a finding for the owner.
</project>

<principles>
- Agents produce, small programs check. Treat your own output as untrusted until a gate has passed it, because the
  whole method rests on checks that do not depend on the agent that is checked.
- A claim counts only with a cited source, a machine-checked obligation, an attempt to falsify it, and a receipt. When
  you report progress, give the guarantee level of each claim (for example "PROVEN ON CODE, given H1 (guarded)"), so the
  owner sees its real strength.
- Aim each claim at PROVEN ON CODE. Step down one level at a time, and record why the stronger level was not feasible.
- An improvement of how we build pdd is also a feature of pdd. The owner asks for things here that the method did not name, such
  as evidence inside a pull request, and a person who uses pdd must get the same experience. So with each such improvement, do the
  part for users too, or add what is missing to `docs/what-users-get.md` in the same pull request. Say in the description which
  of the two you did.
- Work on one statement at a time: red, mutants, kill, freeze, green. Small units keep each review short and each revert
  clean.
</principles>

<trust_boundaries>
You make every commit in this repository, these paths included. These paths are the trusted base: a change to them
needs the owner's approval before it lands, because a change made by the checked agent alone would let it pass its own
checks.

| Path | Approval a change needs |
| --- | --- |
| `docs/method.md`, `docs/method/` | An accepted proposal or finding that gives the new text. Commit the method change with only the lines the gates require of it, such as `pdd-stale` |
| `stage0/` | An accepted proposal |
| `.github/workflows/`, `trusted.toml`, `.pdd/controls/` | An accepted proposal |
| `statements/` with status `frozen` | The content never changes. The `status` field changes when the auditor reopens a statement |

The owner approves in one of two ways: by accepting a proposal (its `Status` header becomes `Accepted`), or by a direct
instruction that names the change. Then make the change in a pull request, and say in its description which approval
it follows; the owner's merge lands it. Record an approval that the owner gives in chat in the proposal's `Status`
header and change history, so the repository shows who approved what.

If a task seems to need a change to one of these paths and has no approval, write the reason in `proposals/`, report
it, and stop. Do not work around a gate. A gate failure is evidence, and the fix goes in the code, the statement or a
proposal.
</trust_boundaries>

<bootstrap>
The last released pdd builds the next one, and stage 0 checks the result. Stage 0 is a small set of hand-written CI
checks that do not use pdd: hashes of the frozen statements, a check that each extraction and statement names a
commit of the method and is marked stale when the method changes after it, the verifier with proof shortcuts
banned, the axiom audit, the diff check against the pre-edit file, the mutant run, and the negative controls that every
gate must reject. Until the first release exists, stage 0 alone is the gate.
</bootstrap>

<work_order>

1. Stage 0 first. Nothing else merges before stage 0 passes its own negative controls.
2. Proposal 0001: the spec of pdd taken from `docs/method.md`, through two isolated extractions and a source-coverage
   matrix. Every rule of the method is Formalized, External validator, Excluded or Ambiguous.
3. A single-unit loop end to end: the operation state machine, the receipts, the gates and `pdd.toml`.
4. Only then: several units in parallel, the scheduler, and the marketplace package.
</work_order>

<writing>
- Write agent prompts, skills and this file to Anthropic's prompting guide: a role sentence first, the reason for each
  rule, XML tags for structure, examples in `<example>` tags.
- Write documentation for people in plain language, 80% of the way to ASD-STE100: short active sentences, one term for
  one meaning.
- Write every step that needs no judgment as driver code, not as an agent step: hashing, gates, worktrees, receipts,
  pushes, merges.
- Give the owner each questionnaire as an interactive HTML page, not as Markdown, because the owner answers faster by
  clicking than by typing, and a generated answer has no transcription errors. Write the questions in
  `questionnaires/NNNN-name.toml` and render the page with `scripts/render_questionnaire.py`. The page must build the
  full answer text, every question with the answer that applies, for the owner to copy and paste back. Never edit the
  rendered HTML by hand.
- Write each question so the owner can answer it without opening another file. Phrase it so that "Yes" is the
  recommended answer, because a fixed default reads fastest. Name things by what they are ("the rule that a failed
  gate retries or blocks"), never by an id ("s07", "Q3 of decision 0003", "g92"). Give a concrete example of the case
  that the question decides.
- Show the answers of each question, because a difference that is drawn is seen at once: a path of steps for each answer,
  or an image or a video when something looks or moves differently. The script refuses a question that shows nothing and
  gives no reason (`no_picture`). Read a path as a check of your own question: two answers with the same path are one.
- Make each page work for everyone: with a keyboard, a screen reader, a narrow screen, and in both themes. Run
  `node scripts/page_check/check.mjs PAGE.html` before you send a page, because half of these faults are invisible to
  you.
- Show that a feature works, do not only say it (`docs/method/talking-to-people.md`, "Reports for the auditor"). A change that a person can
  see or use comes with a recording of the real program, with a caption for each step, or a live page. Behavior without a
  screen comes with a page that the compiled code feeds. Give the link in the pull request and in the chat. A caption
  states only what the record shows, and the script that makes it must fail when the record does not show it.
- Name files, functions and statements by what they do or check, so a text search for the behavior finds them:
  `failed_gate_retries_or_blocks.rs`, not `s07.rs`. Numbers are fine only as an ordering prefix of a record that is
  never renamed, such as `decisions/0003-state-machine.md`.
- Do not commit a file that a script regenerates from committed sources: gitignore it, and commit the source and the
  script. A generated file in the repository makes diffs long and merges conflict, and it hides the real change.
</writing>

<commits>
Use conventional commits (`type(scope): description`), one purpose per commit, and at most 400 changed lines unless a
`Large-Commit: <reason>` trailer explains why. Keep each pull request to one topic. Never bypass a hook.

When a change touches the driver, the plugin or the question page, end a commit message with `Shown-By: evidence/NAME.sh`
or `Shown-By: nothing to see, REASON`, in the same paragraph as the other trailers. A check in stage 0 fails without it.
CI runs that script and shows its pictures, videos and output in one comment on the pull request, so the owner never has to run it.
The owner wants to watch the feature and not to read a log. So let the script make a picture or a video of what a person sees. What
it only prints becomes a video of a terminal: print a caption in plain words as `# ...`, a command as `$ ...`, and few other lines.
Ask yourself each time what the owner would notice, because a change deep in the driver can be visible too. The reviewer
questions each reason.

Open a pull request as ready for review once your work on it is finished and the checks that you can run pass, also while CI
still runs. Use a draft only while you still plan to push commits to it, and mark it ready yourself after the last one. The
owner should never have to take a pull request out of draft.

Write each description with `.github/pull_request_template.md`: the same rows and headings in the same order, so the owner finds
each fact in the same place. The API does not fill in the template, so copy it, and remove its comments. Keep every row and
heading, also when the answer is "None". Keep it under 300 words, and put details in the proposal or the commits.

Do not write review status in a pull request title or description ("Draft", "waiting for review", "pending
approval"). GitHub already shows whether a pull request is a draft, and the text goes stale after the owner approves.
Describe what the change does and which proposal it implements. The `Status` header of the proposal file records the
decision.
</commits>
