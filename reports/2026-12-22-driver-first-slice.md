# Report: the driver's first slice

| Header | Value |
| --- | --- |
| Date | 2026-12-22 |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Proposal | `proposals/0009-driver-runs-one-operation.md` (accepted) |
| Code | `driver/` at `1d2f47a07ee3a9b6b264ad00d425eaf1fdd8b35b` |

`pdd run OPERATION KIND` takes one operation from Planned to a block through the verified core. It works against a
stub in place of `claude`, in small test repositories. **It does not yet run a real operation in this repository**, and
two parts of proposal 0009 are open (below).

## What each claim is worth

| Claim | Level | Given |
| --- | --- | --- |
| The step, the event filter, the gate plan, the verdict, the retry budget and the log chain are the core's | PROVEN ON CODE | The Rust compiler and the pinned crates; the driver hands the core the right facts and tags |
| A file that fails its schema stops the driver before a session starts | SAMPLED ON CODE | The negative controls in `.pdd/controls/` |
| Worktrees, sessions, result files, receipts and restarts | SAMPLED ON CODE | 73 driver tests, 41 of them for the worker and the loop, with a stub in place of `claude` |
| A gate's receipt says what the approved gate found | MISSING | Problem 1 below breaks it |
| A real session can do an operation | MISSING | No real run yet |

## What proposal 0009 asked for and is not done

1. **The recorded run with a real session.** `claude` is not signed in inside the cloud container, so a session ends
   with an authentication error. A run on the owner's computer fails too: this repository has no `pdd.toml` and no gate
   file, and a brief has no field that says what the operation must do.
2. **The gate files for the stage 0 gates** (approval item 3). They are not a matter of adding files, because of the
   two problems below.

## Problems found after the merge

Both were reproduced in a scratch repository, with a stub session and a gate whose command is
`["sh", "tools/gate.sh"]`.

1. **The checked agent can replace the gate.** A gate's command runs in the worktree, so a relative path to a script
   names the worktree's copy. The stub session replaced `tools/gate.sh` with `exit 0` and wrote a file that the
   approved gate rejects. The receipt said `pass`.
2. **A gate that cannot run on its control looks sound.** A control directory does not hold `tools/gate.sh`, so the
   shell ended with exit code 2. The driver reads every code except 0 as fail, so the control counted as rejected.

A third gap makes retries weak: the driver drops the output of a gate, so the failure log in the next brief is only
the gate's name and the word `fail`.

No real operation was affected, because no gate file exists in this repository. CI does not use the driver's gates.
Proposal 0010 has the fix for each one.
