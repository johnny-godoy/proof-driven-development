# Decision 0014: Pages for everyone, recordings, and two readings

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-25 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0014-show-and-check.toml` |

A later decision supersedes this one. Nobody edits it after acceptance.

## Answers

| Question | Answer |
| --- | --- |
| CI checks that everyone can use the pages | "Yes. Add the step." |
| A change that you can see needs a recording | "Yes. Write that proposal." |
| An agent does not change what you approved | "Yes. It asks me." |
| Without an attack round left, an agent asks you | "Yes. It asks me at once." |

## What follows

- The job `selftest` in `.github/workflows/stage0.yml` renders the control page and runs
  `scripts/page_check/check.mjs --controls`. It checks the page that the script makes, and not each questionnaire: the
  agent still checks a page before it sends it.
- The proposal about recordings is `proposals/0015-visible-change-needs-a-recording.md`. This answer asks for the text and
  does not accept it.
- The two readings confirm the first two of the list in `decisions/0013-next-step-of-a-unit.md`. The statements of the
  unit `unit_loop` say this already, so nothing opens again.
