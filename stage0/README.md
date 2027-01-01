# Stage 0

Stage 0 is the set of hand-written checks that gate this repository until the first release of pdd exists. It does not
use pdd. The owner reviews all of it, so it is kept small: Python standard library only, one file per gate.

An agent changes this directory only after the owner accepts a proposal for the change, and the owner's merge of
the pull request lands it (`CLAUDE.md`, trust boundaries).

## The gates

Each gate is a function `check(repo, base)` that returns a list of findings. No findings means pass. A gate that crashes
counts as a failure.

| Gate | File | Rejects |
| --- | --- | --- |
| frozen | `gate_frozen.py` | A `provisional` or `frozen` statement whose content differs from its `pdd-sha256`, or from the base revision. A status move other than provisional to frozen, or either to reopened. A deleted locked statement |
| method-commit | `gate_method_commit.py` | A file under `statements/` or `extractions/` with no `pdd-method-commit`, or one that names a commit that did not change `docs/method.md`. A `pdd-stale` value that does not tell whether `docs/method.md` changed since that commit |
| shown | `gate_shown.py` | A change of a path that `trusted.toml` lists under `[shown]`, when no commit has a `Shown-By:` line. Such a line that names no script `evidence/<name>.sh` of the repository and gives no reason (proposal 0015). It prints each reason |
| reaches-users | `gate_reaches_users.py` | A gate, a script or a CI job that `template/` does not link to and that `docs/what-users-get.toml` does not name. An entry with no reason, or for something that is not there (proposal 0021). It prints how many do not reach a user yet |
| axioms | `gate_axioms.py` | In `core/` and `statements/`: `assume`, `admit`, `axiom fn`, `assume_specification`, `uninterp`, `unsafe`, `cfg`, `include!`, `macro_rules!`, every `verifier` attribute outside a short safe list (so `external_body`, `external`, `truncate` and `rlimit` too), and any code outside the one `verus! { }` block of a file. `trusted.toml` can allow one item at one place |
| diff | `gate_diff.py` | Against the base revision, in `core/`, for every struct, enum, spec fn and public fn (a private proof or exec fn is not checked, proposal 0008): a removed item; a changed fn signature or modifier; a changed `requires`, `recommends` or `decreases`; a removed or changed `ensures` clause; a changed spec fn body; a changed struct or enum. New `ensures` clauses and new items are allowed |
| verify | `gate_verify.py` | A Verus version other than the pin. A `core/src/lib.rs` that does not verify with `--no-cheating`. A statement file that the core crate does not include |
| mutant-count | `gate_mutant_count.py` | A unit with fewer spec, red team or code mutants than its `[[mutants]]` entry in `trusted.toml`. CI generates the mutants before the gates run (proposal 0003), so a weakened generator shows as fewer mutants. A unit in `core/src/` without exactly one entry |
| mutants | `gate_mutants.py` | An archived mutant (`mutants/**/*.patch`) that verifies (a survivor), does not apply, fails to compile, changes files outside `core/`, or lacks its header. In CI six jobs share the mutants with `--part K/6` (proposal 0016) |

`selftest.py` runs every control in `controls/<gate>/<case>/` through its gate. A negative control (`reject`) must fail
for the reason that its `expect` file names. A positive control (`accept`) must pass, so a gate that rejects everything
also fails the self-test. Each gate must have at least one negative control.

## Run it

```bash
export VERUS="$(bash stage0/install_verus.sh "$HOME/verus")"
```

```bash
python3 stage0/selftest.py
```

```bash
python3 stage0/run.py --base origin/main
```

CI (`.github/workflows/stage0.yml`) runs the self-test first, then the gates against the pull request base.

While CI runs, `ci_progress.py` keeps one comment on the pull request up to date (`progress.yml`): how far the jobs are, and the lines
before the first error of a failed job. It checks nothing, and no job waits for it.

A pull request leaves out the slow jobs that it cannot affect (proposal 0017): `changed.py` has the lists of harmless files, and a
file on no list runs everything. CI takes the lists from the base branch. A push to `main` always runs everything.

A change of one unit in `core/` judges that unit and the units that use it, not the others (proposal 0018). `changed.py` reads the
links from the code, and judges every unit when a file could hide a link. A new unit needs only its entry in `trusted.toml`.

## What stage 0 does not check

- Who made a change. Stage 0 cannot tell a commit by the owner from a commit by an agent. Promotion to `frozen`, new
  lines in `trusted.toml`, changes to `stage0/` and a deliberate contract change all need the owner's approval. Branch protection
  and CODEOWNERS on GitHub must enforce that. They are settings outside this repository.
- That a rejected mutant was refuted. The mutant gate shows that no archived mutant verifies. A verification failure can
  come from a hard proof, not from a refutation at the distinguishing input.
- Whether there is really nothing to see, when a commit says so, and whether a recording shows the right thing. The
  gate prints the reason, and a person judges both.
- The meaning of a statement against its source. Only the auditor checks that.
- Red builds. The verify gate is the green build: it bans `external_body`, which red stubs need. The red build belongs
  to the loop.
- Code outside `core/` and `statements/`. It is not verified and not audited.
- The parsers are text-based. `gate_diff.py` reads Verus items with a brace counter, not a Rust parser. Its controls show
  the cases it handles; unusual syntax can make it fail on correct code (it fails closed) or miss a change.
