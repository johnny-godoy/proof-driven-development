# Proposal 0006: The mutant-count gate counts mutants of any spec function

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-19), as orchestrator |
| Method | `docs/method.md` at the commit of proposal 0004 (`f0cddff`) |
| Requires | Proposal 0003 (the mutant-count gate), proposal 0005 (unit 2) |
| Touches the trust root | Yes: `stage0/gate_mutant_count.py` and one new control in `stage0/controls/mutant-count/` |

## Abstract

The mutant-count gate counts a spec mutant only if its file defines `fn mutant_step`. That name comes from unit 1,
whose spec has one function, `spec_step`. Unit 2 (proposal 0005) has two spec functions, `spec_append` and
`spec_verify`, and its mutants are named after the function they change: `mutant_append` and `mutant_verify`. With the
gate as it is, every unit 2 mutant counts as zero, and the gate fails although the mutants exist. This proposal lets
the gate count a mutant that defines `fn mutant_<name>` for any name.

## The change

In `stage0/gate_mutant_count.py`:

```python
MUTANT_FN = re.compile(r"\bfn\s+mutant_step\s*\(")      # before
MUTANT_FN = re.compile(r"\bfn\s+mutant_\w+\s*\(")       # after
```

and the docstring says "a `mutant_<name>` function" in place of "a `mutant_step` function".

A new control `stage0/controls/mutant-count/accept-other-function/` holds a unit whose generated and red team mutants
define `mutant_verify`, and the gate must accept it. The ten controls that exist still pass: each of them uses
`mutant_step`, which the new pattern also matches.

## What changes for the guarantee

Nothing gets weaker. The gate still counts only files with a `pdd-mutant:` header and a mutant function, and each name
once. A file that defines no mutant function still does not count (the control `reject-empty-mutant-file` stays). The
judge (`scripts/judge_mutant.py`) checks that the mutant function has the parameter and result types of the spec
function it replaces, so a file named `mutant_x` with no `spec_x` beside it is not judged killed, and `run_mutants.py`
fails on it.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Name every mutant function `mutant_step`, whatever it changes | A mutant of `spec_verify` called `mutant_step` hides what it changes, and the judge then needs a second header to know which spec function to compare with |
| Split unit 2 into two units, one per function | The statements, the completeness proof and the tamper lemma are about the pair; two units would duplicate the spec |
| Read the list of function names from a per-unit file | A file the agent writes could drop a function from mutation. Any `mutant_<name>` is enough for counting; the judge checks the match |

## Change History

- 2026-12-19: Draft.
- 2026-12-19: Accepted by the owner in chat ("Appoved proposal too").
