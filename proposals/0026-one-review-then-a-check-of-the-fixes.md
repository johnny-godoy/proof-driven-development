# Proposal 0026: One review, then a check of the fixes

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2027-01-02), as orchestrator |
| Method | `docs/method/` at `a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34`: "The review loop" in `talking-to-people.md`, and the state machine in `running-on-claude-code.md` |
| Requires | Proposals 0010, 0023 and 0024 (accepted). Replaces the rule for Done in sections 4 and 7 of proposal 0010 |
| Touches the trust root | Yes: the method, one frozen statement and its entry in `trusted.toml`. The section "Changes to the trusted base" lists it |

## Abstract

Today pdd starts a complete new review after each fix, and a task ends only after a review that finds nothing. A reviewer that is asked to
find problems always finds one, so this has no end. The task `save-records-on-a-branch` took 32 sessions, and its last review still had
findings.

With this proposal a task gets one thorough review by three reviewers at the same time. Only serious findings stop it. After the fixes, one
session checks the fixes and nothing else. A finding that you postponed or rejected is settled, and starts no session.

## What changes for you

| When | Today | Then |
| --- | --- | --- |
| The review finds only small things | The task stops and asks you | The task is finished. The pull request lists them |
| The review finds something serious | The task stops and asks you | The same, and small findings stand below it |
| You say "fix it" | One session fixes it, and a new review reads everything again | One session fixes it, and one checks only the fixes |
| You say "postpone it" for everything | One more session and one more full review | The gates run once more, and the task is finished |
| The fix is not right | The next full review may notice it | The check says so, and you decide. No round starts by itself |

## What was measured

From the records of `save-records-on-a-branch`, 1 and 2 January 2027:

| Fact | Number |
| --- | --- |
| Sessions: writing, reviews, ways out of a stop | 16, 12, 4 |
| Findings of the 11 reviews that ended | 6, 5, 2, 2, 2, 3, 3, 3, 4, 7, 3: together 40 |
| Findings whose reviewer says that it ran the case | 40 |
| Findings that name an earlier accepted finding, mostly because its fix was incomplete | 10 |
| Findings about security, and when they came | 4, in the reviews 9, 10 and 11 |

So the findings were not invented, but the number did not fall to zero. The security findings came late. That speaks against a single
reviewer, and it is why three of them look at different things here. Nobody has measured yet that three find them earlier.

## What others do

| Source | What it says | Read |
| --- | --- | --- |
| [Claude Code, best practices](https://code.claude.com/docs/en/best-practices) | "A reviewer that's asked to find problems will always find *something*." | The page |
| [Claude Code Review](https://code.claude.com/docs/en/code-review) | Several agents look at the same time, and a step removes false alarms. A later review looks at what changed, and is skipped when no important finding is open | The page |
| [Superpowers](https://github.com/obra/superpowers/blob/main/skills/subagent-driven-development/references/fix-loop.md) | Minor findings never start a round. Each new review looks only at the fix. At most five rounds, because after them "rounds don't converge" | The files |
| [Cognition](https://cognition.com/blog/multi-agents-working) | Writer and reviewer take turns, and the writer filters the comments | A summary of a search |
| Studies of automatic repair ([one](https://arxiv.org/abs/2604.10508), [two](https://arxiv.org/abs/2607.05197)) | Most of the gain comes in the first two to four rounds. They measure repair, not reviews | A summary of a search |

So others do repeat a review, but with limits. pdd has none.

## Part 1: One review by three reviewers

After the gates pass, three sessions start at the same time. None of them sees the others or the notes of the writer.

| Reviewer | Looks for |
| --- | --- |
| Task | What the task asks for and the change does not do, a weaker test or check, and a claim that is too strong |
| Correctness | Bugs, with the code review of Claude Code |
| Security | Who could attack this code, and how |

Each one tries to disprove its own findings, as today. pdd puts findings about the same file and line next to each other, so you see that
they may be one. It does not merge them, because a program cannot tell whether two texts mean the same.

When one of the three times out or gives no valid result, only that one runs again, once. If that fails too, the task stops and says which
reviewer is missing.

## Part 2: Serious or small

The reviewer gives each finding one of two words, and the reason for it.

- **Serious:** in a use that the task describes or that a user is likely to have, the change does the wrong thing, loses data or stops. Or
  an attack is possible, a check passes that must fail, or the task is not done.
- **Small:** everything else that is true, such as a fault in a rare setup that gives a plain error and loses nothing.

A reviewer that is not sure writes "serious". A finding about security with an attack is never small, and pdd refuses a result that says so.

A small finding stops nothing. The pull request lists it, with its case. Until you merge, you can turn it into a task with a date.

An agent chooses the word, so it can be wrong. That is why every small finding is in the pull request and none is dropped.

## Part 3: One check of the fixes

You decide each serious finding, as today. When you accept one or more, one session fixes them and the gates run. Then one session gets the
accepted findings and the difference since the reviewed commit, and answers only this:

1. Is each accepted finding fixed? It runs the case again where it can.
2. Did the fix break something?

A "no" to the first, or a serious new fault from the fix, stops the task and asks you. Then you can fix, postpone or reject, and the question
shows how many rounds there were. After two rounds pdd recommends to postpone or to split, because more rounds seldom end.

When this session notices something outside of the fix, the pull request lists it with its word, and it stops nothing. A serious one stands
first, so you see it before you merge.

## Part 4: A decision settles a finding

When an answer accepts no finding, nothing is left to write. So pdd starts no session. It puts the task files of the postponed
findings on the branch, runs the gates on that commit, and the task is finished. The text of such an answer stays in the record. pdd says that
no session reads it, so nobody hides a wish there.

## When a task is finished

The gates passed on its last commit, and one of these holds. These cases are the rules of the changed function in the core, so **merging this
proposal confirms them** and no interview follows.

| Case | Finished? |
| --- | --- |
| No reviewer could start, because the project has none (decision 0009) | Yes, and the pull request says it |
| All three gave a valid result, with no finding or only small ones | Yes |
| One of the three has no valid result | No |
| A serious finding has no decision | No |
| Every serious finding is rejected with a clause, or postponed with a reason and an allowed date | Yes |
| A finding was accepted, and no check of the fixes ran after that | No |
| The check says that each accepted finding is fixed, and no serious fault of the fix is open | Yes |
| The check says "not fixed", and you postponed or rejected that finding after it | Yes |
| A review or a check is about another version, with a change that nobody checked | No |
| The only change since the review is the task files that pdd wrote for postponed findings | Yes |

## New text for the method

In `docs/method/talking-to-people.md`, "The review loop", the first paragraph becomes:

> Each pull request gets one review. Several reviewers with fresh context read it at the same time, each for one kind of fault. A finding is
> evidence, not a decision, so every finding gets one disposition, and each disposition starts its own path. The reviewer says whether a finding
> is serious or small, and a small one is noted. For a serious one, the implementer proposes the disposition with its evidence, the driver
> checks the evidence form, and the orchestrator routes it. A contested disposition goes to the owner. An operation leaves Gating only when
> every finding has a disposition.
>
> Do not review the whole change again after a fix. A reviewer that is asked to find problems always finds some, so a loop that ends at zero
> findings does not end. One reviewer checks each accepted finding and what the fix changed. What is still open goes to the owner, and no
> round starts by itself.

The table of dispositions gets one more row:

> | Noted | The finding is true and small | The case, and why it is small | The report lists it. The owner can turn it into a deferral until the merge |

In `docs/method/running-on-claude-code.md`, the driver action of the row "Running, Result file written" becomes "Push the branch, start CI and the
reviewers". In `docs/method/roles-and-prompts.md`, the work of the reviewer becomes "Reviews each pull request once with fresh context, for one kind of
fault, or checks the fixes of accepted findings". Nothing else in the method changes. Today pdd is stricter than the method, which asks for a
disposition and not for zero findings.

## How strong this is

| Claim | Target level | How |
| --- | --- | --- |
| A task is finished exactly in the cases of the table above | PROVEN ON CODE | The changed function in the core, its statement and its mutants |
| The driver gives this function the true results | SAMPLED ON CODE | Driver tests, one for each row |
| Every small finding is in the pull request | SAMPLED ON CODE | A driver test |
| The reviewer chose the right word | MISSING | An agent judges it. You see each finding with its reason |
| Three reviewers find more than one after another | MISSING | The records of the next five tasks show what the reviews found, and which faults showed later |

## What this costs

- **Some rare faults get through.** In the measured task, the later reviews found real faults that nobody would look for now.
- **A clean task needs four sessions and not two,** because three reviewers run. They run at the same time, so it does not take longer. A task with
  serious findings needs about six when nothing else stops it, and not 32.
- **More sessions at one moment,** which counts against the limit of a subscription. `pdd.toml` can set one reviewer for all three kinds, for a user who
  wants to save sessions.

## Changes to the trusted base

Accepting this proposal approves these:

1. The text of the method above, and only the marks that the gates require for it.
2. The frozen statement `every_finding_is_disposed_exactly_with_no_reviewer_or_valid_review_of_live_phase_without_findings` opens again and leaves the
   set. New statements for the table take its place. You approve them as always, before they freeze.
3. The function `every_finding_disposed`, with its entry in `trusted.toml`, its spec and its four mutants. The state machine does not change.
4. In `.pdd/schemas/`: the word and its reason in the result of a reviewer, and the setting for the number of reviewers.

## Order of the work

pdd would run into the same loop when it builds this. So the lead session builds it in ordinary pull requests, and stage 0 judges them. Each one gets
one review in the new form, so this is also the first trial.

1. The method, the spec of the function, its statements and mutants. You approve the statements. Then the code and the proof.
2. The driver: part 4 first, because it is small and ends the worst case. Then parts 2 and 3, then part 1.
3. The agent files, the pull request text, the page of questions and the guide for users, each with its part of step 2.
4. Then the tasks of the plan go on.

Users of pdd get all of it, because the driver and the agents in the plugin are theirs too.

The steps of a unit do not change. Its reviews are steps of their own, and an accepted finding sends the unit back on purpose. Whether they need the same
limit is a question for after the first real unit.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| One review and no check after the fix | 10 of the 40 findings were about an earlier fix, so an unchecked fix is a known risk |
| The loop of today, with a limit of three rounds | It costs the same for each round, and small findings still start one |
| Three reviewers after each fix too | More sessions for the same endless loop |
| A session that judges the findings of the others | One more agent opinion and one more session. The reviewers run their cases already, and you see the rest |
| Small findings dropped, or only counted | An agent chose the word, so a wrong "small" would hide a real fault |
| The driver leaves out small findings before it asks the core | The proved claim would still say "no findings", and that would not be true |
| No review, only gates | The gates passed each time in the measured task, and the reviewers still found real faults |

## Change History

- 2027-01-02: Draft. The owner asked in chat: "are we doing iterative reviews on the same task when finding failures? generally this is ill advised".
  After the research the owner asked for this proposal.
- 2027-01-02: Accepted. The owner merged the pull request of this proposal, which said that merging approves it.
