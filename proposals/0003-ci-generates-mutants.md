# Proposal 0003: CI generates and judges the mutants instead of reading them from the repository

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-18), as orchestrator |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Requires | Proposal 0000 (stage 0), proposal 0002 (unit 1) |
| Touches the trust root | Yes: `.github/workflows/stage0.yml`. It adds steps; it changes no gate in `stage0/` |

## Abstract

The owner asked that the repository store no file that a script regenerates (2026-12-18). The kill archive (about 9,000
generated lines) and the code mutants (71 patch files) were stored only so that CI could replay them. This proposal
adds three steps to the stage 0 workflow, so CI generates and judges the mutants on every pull request, and runs the
loop's own controls.

## Motivation

Generated files made the diff of every change to the spec thousands of lines long, hid the real change, and would
cause merge conflicts as soon as two units run in parallel. The owner chose to regenerate them in CI. Until this
proposal is accepted, CI does not judge the mutants: the spec mutants are judged only when an agent or the owner runs
`scripts/run_mutants.py`, and the stage 0 mutant gate finds no patches and passes without checking anything.

## Specification

Add these steps to `.github/workflows/stage0.yml`, after "Self-test" and before "Gates on this change":

```yaml
      - name: Controls of the loop scripts
        run: python3 scripts/test_loop.py

      - name: Statements are complete and wired, and step ensures each one
        run: python3 scripts/check_statements.py --unit machine --implementation core/src/machine/step.rs step

      - name: Judge every spec mutant (fails unless each is killed or proven equivalent)
        run: python3 scripts/run_mutants.py --unit machine

      - name: Generate the code mutants for the stage 0 mutant gate
        run: python3 scripts/mutate_code.py core/src/machine/step.rs
```

The last step writes the patches to `mutants/machine/code/`, where the existing stage 0 mutant gate reads them, so no
file in `stage0/` changes. Raise `timeout-minutes` from 30 to 45. Measured on 4 cores on 2026-12-18: generating and
judging the 135 spec mutants took about 14 minutes, generating the 82 code mutants (71 written as patches) under a minute, and all stage 0 gates
with the mutant gate about 2 minutes.

### The safeguard: a floor of mutants in `trusted.toml`

The owner chose the first mitigation of "Security Implications" (2026-12-19). `trusted.toml` records, for each unit,
the least number of spec, red team and code mutants a run must produce, and a new stage 0 gate,
`stage0/gate_mutant_count.py` ("mutant-count"), fails when a run produces fewer. The first floor is the run of
2026-12-18 on the state machine: 121 spec mutants (119 generated and 2 proven equivalent), 39 red team mutants and 80
code patches. Ten controls in `stage0/controls/mutant-count/` show that the gate rejects too few mutants, an empty or
duplicate mutant file and an incomplete entry, and accepts enough or more.

## Rationale

- A judgment that says "killed" is itself a Verus proof that a statement rejects the mutant's output. Judging again
  on each run gives the same assurance as replaying a stored proof, without storing it.
- The code mutant patches are the input of a stage 0 gate. Generating them in the same job keeps the gate unchanged.

## Security Implications

The new steps run scripts outside the trust root (`scripts/`). An agent could weaken a generator, for example make it
produce fewer mutants, and the gates would still pass. Stored files did not prevent this either: nobody reviewed
9,000 generated lines. Two mitigations, for the owner to choose:

1. Record the expected number of mutants per unit in `trusted.toml`, and let a stage 0 check fail when a run produces
   fewer.
2. Move `scripts/judge_mutant.py`, `scripts/mutate_spec.py` and `scripts/mutate_code.py` into the trust root once they
   are stable, so a change to them needs the owner's review.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Keep the generated files until this proposal is accepted | The owner chose to remove them now |
| Store only a hash of the generated files | A hash shows that they did not change, not that the mutants are killed |

## Open Issues

1. Resolved: the owner chose a floor of mutants in `trusted.toml` (first mitigation).

## Change History

- 2026-12-18: Draft.
- 2026-12-19: Accepted by the owner in chat ("approve 0003 with the mutant count"), with the first mitigation.
  Implemented by the agent.
