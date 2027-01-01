# Proposal 0005: Unit 2, the hash chain of receipts

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-19), as orchestrator |
| Method | `docs/method.md` at the commit of proposal 0004 (`f0cddff`) |
| Requires | Proposal 0002 (unit 1 and its loop), proposal 0003 (CI judges the mutants) |
| Touches the trust root | Yes: new steps in `.github/workflows/stage0.yml` and a floor of mutants for the new unit in `trusted.toml` |

## Abstract

This proposal runs the loop on pdd's second unit: the hash chain that links every receipt and event in
`plan/events.jsonl`, so that a rewrite of history breaks the chain. It names the unit's source, says what is proved
and under which assumption, fixes the shapes that let a program judge each mutant, and lists the changes to the
trusted base that the unit needs. The owner's acceptance approves those changes (`CLAUDE.md`, trust boundaries).

## What the method asks

`docs/method.md`, "Receipts and reproducibility": "Every gate writes a receipt: the gate, the input hashes, the tool
versions, the result and the time. Append each receipt to `events.jsonl` with the hash of the previous entry, so a
rewrite of history breaks the chain. An agent with git access could still rewrite the log and compute the chain again,
so CI signs each receipt and keeps the chain on a protected branch that no agent can push to."

So the chain alone shows that history was not changed by someone who did not recompute it. The signature and the
protected branch stop someone who did. This unit builds and proves the chain. The signature and the branch are
external checks (rows R-0441 and R-0445 of `spec/coverage.toml`, validators `ci` and `github-settings`) and get their
own proposal.

## What is proved

| Claim | Target level | Given |
| --- | --- | --- |
| Appending an entry gives a chain that verifies, and changes nothing but the new last entry | PROVEN ON CODE | The pinned Verus, Z3 and Rust |
| The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value | PROVEN ON CODE | The same |
| A chain that verifies, changed in any entry (content, order, an entry added or removed) and still ending in the same last hash, yields two different inputs with the same SHA-256 hash | PROVEN ON CODE, given H | H: nobody can find a SHA-256 collision (assumed, not proved) |
| The driver hands the core the true SHA-256 of each entry's bytes | SAMPLED ON CODE | Python's standard `hashlib`, at the I/O boundary, tested against the published SHA-256 test vectors |
| Each receipt holds the fields the method names (gate, input hashes, tool versions, result, time, and the model of the position) | PROVEN ON CODE for the type; SAMPLED for the driver that fills it | The driver is I/O |

The third claim is the reason for the unit. It is stated as a reduction on purpose: Verus cannot assume that SHA-256
never collides, because that is false (there are more inputs than hashes), and an axiom that is false lets a proof
show anything. Instead the proof builds the collision from any forged chain. If H holds, no forged chain exists.

## Unit 2

### Source

A written source hierarchy (decision 0002, the answer on one source per unit), highest first:

1. The decisions, where they touch receipts. None does today.
2. `docs/method.md`: the paragraph "Receipts and reproducibility", and the sentences that say what a receipt holds
   ("Record the model in the receipt").

Rows of `spec/coverage.toml` in scope: R-0316, R-0439, R-0440 and the hash-chain part of R-0897. Out of scope, with
the reason:

| Rows | Why not in this unit |
| --- | --- |
| R-0441, R-0445 | External validators: CI signs, branch protection. A proposal of their own |
| R-0111, R-0446 | The release manifest, a later unit |
| R-0049, R-0053, R-0196, R-0214, R-0230, R-0388, R-0527, R-0529, R-0543, R-0692, R-0736, R-0781, R-0785 | They say what other parts record. The chain covers every entry, whatever its kind, so it serves them all; their content belongs to the parts that write them |

### Shapes that let a program judge

The shapes of unit 1 carry over. What changes:

- **Spec.** `core/src/receipts/spec.rs` holds the entry type and two spec functions: `spec_append(chain, entry)` and
  `spec_verify(chain)`. The hash is a parameter of the spec, so the spec and the statements work for any hash function
  and a concrete input can use a simple one. Every predicate over a chain is a recursive function over the sequence,
  not a `forall`, so Verus can evaluate it at a concrete input with `by (compute)`.
- **Statements.** At most ten, named by what they check, each a relation between one input and one output of
  `spec_append` or of `spec_verify`, so the judge can evaluate it at one input.
- **The tamper claim** is a whole-chain lemma, proved once in `core/src/receipts/complete.rs` next to the proof that
  the statements determine the spec. A judge at one input cannot evaluate it, as it could not for unit 1's
  completeness.
- **Mutants.** As in unit 1, with one change to the scripts: the unit names the function under mutation, so
  `scripts/judge_mutant.py`, `scripts/mutate_spec.py`, `scripts/mutate_code.py` and `scripts/run_mutants.py` read it
  instead of assuming `spec_step` and `step`. The mechanical operators of unit 1 are written for its match table; this
  unit needs operators for sequences (an index off by one, the first or last entry skipped, a comparison negated, a
  field of the entry ignored).
- **Green.** Exec functions `append` and `verify` in `core/src/receipts/chain.rs`, verified with `--no-cheating`, whose
  `ensures` are the statements.
- **Hashing.** The verified core computes no hash. The driver encodes each entry as bytes and computes its SHA-256
  with Python's standard `hashlib`, outside the core, and hands the core each entry with its hash. The exec functions
  state this as a precondition: each given hash is the hash function of the entry's bytes. So the core needs no
  `external_body` and no `uninterp`, and `trusted.toml` gets no new entry. Reading and writing `events.jsonl` stay
  outside the core too, and are tested.

### Changes to the trusted base

Accepting this proposal approves these, and they land in the pull request of the unit:

1. `trusted.toml`: a `[[mutants]]` floor for the unit `receipts`, set from its first full run.
2. `.github/workflows/stage0.yml`: the four mutant steps of proposal 0003, run for the unit `receipts` too.

### Positions and isolation

The same positions as unit 1, each a fresh agent in its own folder: spec writer, theorem writer, red team, kill
writer, implementer, reviewer. The spec writer marks each choice that the source leaves open with `OPEN:`, and the open
choices go to the owner in one questionnaire, as in unit 1. Expected ones: the start value of the first entry, the
byte encoding of an entry, and whether the check also rejects a time that goes backwards (the method does not say).

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Assume that SHA-256 is injective, as an axiom | It is false, and a false axiom makes every proof unsound |
| Prove SHA-256 itself in Verus | Large, and outside what pdd needs |
| Call a SHA-256 crate from the verified core | Verus checks `core/src/lib.rs` without Cargo, so a crate needs extra build wiring, and its call needs two `trusted.toml` entries (`external_body`, `uninterp`). Hashing at the boundary keeps the trusted base smaller |
| Statements about whole chains, judged by the mutant judge | The judge evaluates one input; whole-chain facts go in `complete.rs`, as for unit 1 |
| Build the signature and the protected branch in this unit | They are external checks with their own validators |

## Open Issues

1. The signature of each receipt by CI (R-0441) and the protected branch for the chain (R-0445) need their own
   proposal.
2. The TLA+ model of the state machine (decision 0002) is still to be proposed.
3. Whether the mutant scripts become part of the trust root once they serve two units (proposal 0003, second
   mitigation).
4. How the driver calls the verified core (unit 1's `step` and this unit's `append` and `verify`): a small Rust
   command that the driver runs, or a Python binding. It needs a proposal before the driver exists.

## Change History

- 2026-12-19: Draft.
- 2026-12-19: Accepted by the owner in chat ("accepted and merged, start the unit 2 loop").
