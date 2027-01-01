# Proposal 0008: The diff gate checks spec functions, public functions and types, not private proof steps

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-20), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Requires | Proposal 0000 (stage 0, the diff gate) |
| Touches the trust root | Yes: `stage0/gate_diff.py` and new controls in `stage0/controls/diff/` |

## Abstract

The diff gate compares every `fn`, `struct` and `enum` of `core/` with the base revision. It fails when a contract
changes or an item is removed. On pull request 10 (decision 0007) it gave 46 findings. 30 of them were private proof
lemmas and golden cases. Their contracts bind nothing outside their own file: Verus checks every public contract again
on each run, whatever the private lemmas say. The 16 findings that mattered were mixed in with the 30 that did not.
This proposal makes the gate skip a function that is private and not `spec`. It still checks every spec function,
every public function of any mode, and every type.

## The problem

The gate protects the contracts that other code and people rely on:

- the spec functions, because the statements and the public contracts read them;
- the contracts of the public exec functions, because they say what the code guarantees;
- the public proof functions, because they carry the claims of the report: `statements_determine_spec` (PROVEN ON
  MODEL), and the tamper lemma `forged_chain_gives_a_collision`;
- the types, because every contract above reads them.

A private proof lemma, such as `name_order_is_transitive` in `core/src/gate_plan/complete.rs`, is a step inside one
of those proofs. If an agent weakens its `ensures`, either the public proof that uses it still verifies, and then no
claim got weaker, or the verify gate fails. The same holds for a private exec helper: the public function's contract
is verified with whatever the helper ensures. A private item that is deleted but still used makes Verus fail. So a
finding on a private proof or exec function is never a weaker guarantee. It is noise, and noise hides the real
findings from the owner who merges past the gate.

## The change

In `stage0/gate_diff.py`, an item at the base revision is checked when one of these is true:

- it is a `struct` or an `enum`;
- it is a `spec` fn, public or private (a private spec fn can be part of a public spec fn's body);
- it is a fn whose modifiers include `pub`, `pub(crate)` or another `pub(...)`, whatever its mode.

Any other item, which means a private `proof` or exec fn, is not checked: its contract, its signature and its removal
give no finding. Nothing else changes. A public item that becomes private still fails, because its signature changed
("signature changed"). New items are still free.

New controls in `stage0/controls/diff/`:

| Control | Expect |
| --- | --- |
| `accept-private-proof-contract-changed` | A private proof fn whose `requires` and `ensures` change, and one that is removed: accept |
| `accept-private-exec-helper-changed` | A private exec fn whose `ensures` is removed: accept |
| `reject-public-proof-ensures-removed` | A `pub proof fn` that loses an `ensures` clause: reject, "ensures clause removed or changed" |
| `reject-private-spec-body-changed` | A private `spec fn` whose body changes: reject, "spec fn body changed" |
| `reject-public-made-private` | A `pub fn` whose `pub` is removed: reject, "signature changed" |

The 13 controls that exist still pass: each of them uses a public fn, a spec fn or a type.

## What changes for the guarantee

No claim gets weaker. Each claim in a report rests on a public contract or on a spec function, and those are still
checked. On pull request 10, the gate with this change gives these 16 findings, and each one is a real change that
decision 0007 asked for:

- the bodies of `spec_plan`, `spec_verdict` and `spec_retry_budget`, and the removed spec helper
  `two_gates_of_the_kind_share_a_name`;
- the `ensures` of the exec functions `plan`, `verdict` and `retry_budget`;
- the `requires` of the public completeness proofs in `complete.rs`;
- the public spec helpers `pair_shares_a_name` and `a_pair_shares_a_name`.

The 30 findings that go away are private proof lemmas in `plan.rs` and `complete.rs`, and three golden cases in
`spec.rs`. The golden cases are private proof functions that show examples of the spec. When one is removed or
changed, the spec body it tests changed too, and that body is still checked.

The method's text needs no change. It asks for "a diff checker against the file before the edit: new axioms, changed
contracts or spec bodies, deleted code". The contracts a proof can rely on are still checked, the axiom gate still
finds new axioms, and Verus fails on deleted code that is still used.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Keep the gate as it is | On every change to a spec, the owner reads about two findings of noise for each real one, and starts to merge past the gate without reading it |
| Skip every proof fn, public or not | The public proofs carry the completeness claim and the tamper lemma. A weaker `ensures` there makes a report claim false while every gate passes |
| Skip only the files `complete.rs` and `plan.rs` | A file name is not a reason. The same lemmas could move to another file, and `complete.rs` holds public claims |
| Let a file list the functions to skip | A file the agent writes could skip the contract it weakened |
| Check golden cases as spec | They are examples of a spec body that is checked already. A new golden case is still free, and the spec writer adds one for each answer of a decision |

## Change History

- 2026-12-20: Draft.
- 2026-12-20: Accepted by the owner in chat ("Accept proposal 0008").
