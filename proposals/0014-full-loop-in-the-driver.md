# Proposal 0014: The full loop in the driver

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-25), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, sections "The loop", "Roles and isolation" and "Running it on Claude Code" |
| Requires | Proposals 0012 and 0013 (both accepted) |
| Questionnaire | `questionnaires/0012-full-loop.toml`, answered in `decisions/0011-full-loop.md` and `decisions/0012-code-may-start-before-approval.md` |
| Touches the trust root | Yes: `.pdd/schemas/`, `.pdd/gates/` and `.pdd/controls/`. Not stage 0, not the workflows, not `docs/method.md` |

## Abstract

Today `pdd run` does tasks: one session writes code, the gates check it, a reviewer reads it. The steps that make pdd
different (spec, statements, mutants, kill, freeze) are done by hand: an agent session starts each one and runs the
scripts. This proposal lets the driver do them. You write one file for each unit, or let an interview write it. The
driver then runs the whole loop and needs you three times: for the interview, for the approval and merge of the
statements, and for the merge of the code.

## What you do, and what runs without you

| When | You | Meanwhile |
| --- | --- | --- |
| Before the unit | Answer the interview, and confirm the list of requirements | Other units run |
| After the attack | Approve or reject each statement, on one page. Then merge the spec and the statements | The code and the proofs of this unit are already being written, and other units run |
| At the end | Read one report and merge the code | Other units run |

A question in between stops only the unit that asked it, as you decided for proposal 0013.

## The steps of a unit

One file, `plan/units/<unit>.toml`, names the unit, its requirements, its directory and the functions to write. The
driver makes the steps from it, by a fixed rule. No agent writes the plan of a unit.

| Step | Position | Must not see | Passes when |
| --- | --- | --- | --- |
| 1. Requirements | You, in the interview | | You confirmed the page |
| 2. Spec | Spec writer | Any code of the same thing | It verifies, its examples hold, and each requirement is cited in it or listed as open |
| 3. Statements | Statement writer | Any code | Each one is proved for the spec, has the right form, and there are at most ten |
| 4. Attack | Red team, and the mechanical mutants | How the statements were written | Each mutant has an input where it differs from the spec. Survivors are allowed: they are the result |
| 5. Kill | Kill writer | How the mutants were written | Every mutant so far is killed or proved equal to the spec, and the statements still hold for the spec |
| 6. Statement review | Reviewer, then you | Notes of the writers | Every finding is decided. Then the driver marks the statements `provisional`, and step 7 can start. When you approved and merged them, it marks them `frozen` |
| 7. Code | Implementer | The mutants | The code is proved, no statement changed, and each mutant of the code is rejected or explained |
| 8. Code review | Reviewer | Mutants, notes of the implementer | Every finding is decided |
| 9. Finish | The driver, then you | | All gates pass on the whole branch, and the approved statements are in your branch. Then you merge the code |

Steps 4 and 5 repeat. After a kill, a new red team attacks again, in a new session. The loop ends when a whole round has
no survivor. The driver stops and asks you after five rounds, because a unit that still has survivors then is probably
too big. `pdd.toml` sets the number.

When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts
again.

## The design

### 1. One branch for each unit, and two merges

Today each task waits until you merged the ones before it. With nine steps that would need nine merges. So the steps of
a unit build on a branch of their own, `pdd/unit/<unit>`. When a step has passed, the driver adds its commit there, and
the next step starts from it. You merge this branch twice: after step 6, with the spec, the statements and the mutants,
and after step 9, with the code and its proof. Your branch does not change in between.

The proved rule stays the same: a step starts only when everything before it is done and its commit is in the branch
that it starts from. Only the branch is another one. The rule against two sessions with the same file also stays.

### 2. Who decides the next step

A new proved function takes the results so far and gives the next step. It is small, and it decides the things that must
never go wrong:

- No code is written before a whole attack round had no survivor.
- A unit is finished only when you approved every statement, and the approved text is the text that the code was proved
  against.
- A changed statement sends the unit back to the attack.
- The loop always ends: with a finished unit, or with a question for you.

### 3. The instructions of the positions

Four new files in `plugin/agents/`: `spec-writer`, `statement-writer`, `red-team` and `kill-writer`. The text comes from
the briefs in `prompts/loop/`, which did six units. They lose what is special to one unit and get the finish rules of
the driver. `implementer` gets a part about proofs. The statement writer keeps the name "theorem writer" as its role, as
in the method.

### 4. The gates

The scripts exist: `check_statements.py`, `mutate_spec.py`, `run_mutants.py`, `judge_mutant.py` and `mutate_code.py`.
Each kind of step gets its gate files, and each gate gets a negative control: a spec that misses a requirement, a
statement that calls the spec, a mutant that is equal to the spec, a survivor. As today, the scripts come from the
commit that the unit started from, so a session cannot change its own judge.

### 5. What a session can see

The driver gives a session a folder that holds only what its position may read, with no git history, as it already does
for the reviewer. It copies back only the paths that the step may change. So an implementer does not find the mutants in
its folder.

This is a barrier against accidents, not a wall. A session can still run any program with your rights, and so read your
whole computer. The part "Isolation" of proposal 0012 closes that. Until then each report says so.

### 6. The interview

A new skill, `/pdd:interview`. It works in your own Claude Code session, because a session of the driver cannot talk
with you. It asks with the questionnaire page, in the way that proposal 0013 describes. It ends with two files for you
to commit:

- `requirements/<unit>.toml`: numbered requirements in plain words, each with an example and the answer that it comes
  from
- `glossary.toml`: each word, its meaning, and the words to avoid. A gate checks that each type of a spec has an entry

A unit with a real source, such as a standard or an accepted proposal, needs no interview. Its file names the source.

### 7. Waiting less

- **Answer during a run.** `pdd answer` leaves the answer in a folder, and the running driver takes it before its next
  step. Without a running driver it works as today.
- **One page for all questions.** `pdd questions` writes one questionnaire file with everything that waits for you: the
  question that stops the most work first, at most seven on a page. `/pdd:answer` shows it.
- **Ask early.** When several steps may start, the driver takes first the one that will need you soonest. So your
  answer arrives while other work still runs.

## What is proved

| Claim | Target level | How |
| --- | --- | --- |
| The four rules in "Who decides the next step" | PROVEN ON CODE | A new unit in `core/`, with its own statements and mutants |
| The driver gives that function the true results | SAMPLED ON CODE | Driver tests with a stand-in for `claude` |
| Each gate rejects its negative control | SAMPLED ON CODE | The controls run with each gate, as today |
| A session does not get a forbidden file in its folder | SAMPLED ON CODE | A driver test that lists the folder for each position |
| A session cannot read a forbidden file at all | MISSING | Waits for the part "Isolation" |
| Real sessions do the loop well | MISSING until done | The first unit that the driver does, with a report |

## The first unit that the driver does

The rules for who holds files. They decide which tasks may run together, and an error there makes tasks wait for each
other for ever or change the same file. A review found three such errors in the first version. The report of unit 6
names them as a good subject, and they are not proved today.

It needs real sessions with your subscription, on your computer. Until you can run them, the driver is tested with the
stand-in.

## Changes to the trusted base

Accepting this proposal approves these. Each one lands in the pull request that needs it:

1. A new schema, `.pdd/schemas/unit.schema.json`, for the file of a unit, with its controls.
2. New schemas for `requirements/<unit>.toml` and `glossary.toml`, with their controls.
3. In the schema of `pdd.toml`: a table `[loop]` with the number of attack rounds.
4. In the schema of the brief: the text of `failure_log`, which now also holds earlier attempts, and a field `unit`.
5. New gate files in `.pdd/gates/` for steps 2 to 5 and 7, each with a negative control in `.pdd/controls/`.

The statements of the new proved unit come to you for approval before they freeze, as for the other six.

## Order of the pull requests

1. The proved unit for the next step. It is made by hand like the others, because the driver cannot do it yet.
2. The unit file, the branch of a unit, and the folders for the positions.
3. The four instruction files, with the gates of their steps.
4. The driver runs the loop, tested with the stand-in.
5. Answers during a run, and one page for all questions. This one needs none of the others, so it can go first.
6. `/pdd:interview`, with the requirements and the glossary.
7. The first unit with real sessions, and its report.

## What this does not do

- **Other verifiers.** The scripts and the instructions know only Verus. The method wants one adapter for each verifier,
  and that comes with the template.
- **Several units that depend on each other's statements.** A unit can wait for another finished unit, no more.
- **Holdouts, seeded review, pairs of mutants and the omission search.** They stay in the list of proposal 0012.
- **Other projects.** The gates call scripts of this repository. The template brings them to others.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Write each step as an operation file | You would write nine files for each unit, and the number of attack rounds is not known before |
| Let an agent plan the steps of a unit | The order is always the same. The method gives a step without judgment to code |
| Merge each step into your branch automatically | Half a unit would be in your main branch, and undoing it is work |
| One merge for the whole unit | The first draft proposed it. The owner chose two, so the statements land first, and the code is a change of its own |
| One long session that plays all positions | It would see everything, and its mutants would be easy to kill. The method forbids it |

## Open Issues

1. Closed: the code may start before you approved the statements (`decisions/0012-code-may-start-before-approval.md`).
2. One unit may cost a lot: about nine sessions without a retry, and two more for each new attack round. The first real
   unit measures it.
3. `docs/method.md` does not mention the interview, and it lets a task go on with a default answer where proposal
   0013 does not. A separate proposal brings the new text.

## Change History

- 2026-12-25: Draft. The owner asked to continue with the implementation after proposal 0013.
- 2026-12-25: Accepted by the owner on the questionnaire page ("Yes. Accept it, with my answers above."), with the
  changes to the protected files. One answer differs from the draft: the owner merges the spec and the statements first,
  and the code later. The text above now says so. One question has no answer yet (open issue 1).
- 2026-12-25: The owner answered the open question in chat: "the code may start before statement approval".
