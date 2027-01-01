## Proposals in the style of Python's PEPs

Every change to the trust root (a frozen statement, a gate, a holdout, the trusted base, a public API) goes through a written proposal shaped like a Python Enhancement Proposal. PEPs give each design decision one durable record with its reasons, its rejected alternatives and its decider. Agents need exactly that, because they forget between sessions and propose the same rejected idea again.

### The sections of a proposal

The sections follow [PEP 1](https://peps.python.org/pep-0001/), mapped to this method.

| PEP section | In this method |
| --- | --- |
| Abstract (about 200 words) | What changes in the trust root, in plain words |
| Motivation | The evidence message, failed check or owner request that started it |
| Specification | The exact new or changed statement, gate or trusted item |
| Rationale | Why this design, the alternatives considered, and each objection that the attacker or a reviewer raised |
| Backwards Compatibility | Which proofs, statements, clients and public APIs break, and the migration. A proposal without it is returned unread, as PEP 1 allows |
| Security Implications | What the change opens or closes, especially a new trusted item |
| How to Teach This | The auditor report: a video, a short illustrated report, or a precise statement |
| Reference Implementation | Required before the proposal is Final, not before it is Accepted: the spec is accepted before the code exists |
| Rejected Ideas | Each alternative not adopted, with its reason. The orchestrator gives this list to every agent that works in the area, so no agent proposes a rejected idea again without new evidence |
| Open Issues | Questions still open. A statement cannot freeze while this list is not empty |
| Change History | Newest first |

### Statuses, roles and records

- **Statuses.** Use the PEP statuses as the proposal states: Draft, Accepted, Provisional, Final, Deferred, Rejected, Withdrawn, Superseded, and Active for standing process documents. Final means frozen, and records that the implementation and its proof exist.
- **No edits after Final.** PEPs are "no longer substantially modified" once Accepted, Final, Rejected or Superseded. A frozen statement changes only through a new proposal that carries a Replaces header; the old one carries Superseded-By.
- **One key proposal each.** PEP 1 recommends "a single key proposal or new idea" per PEP, and its editors may reject a proposal that is too broad. This matches the rule to keep every unit small.
- **Editors are not deciders.** PEP editors check form and "don't pass judgment on PEPs"; the Steering Council or a named PEP-Delegate decides. Here the orchestrator acts as editor, and the owner, or a delegate the owner names per area, decides. The proposal names its decider in a header.
- **Record the decision and the debate.** Each proposal links to its discussion and to the message that resolved it ([PEP 12](https://peps.python.org/pep-0012/): Discussions-To, Post-History, Resolution). The author records dissent; it does not disappear when the proposal is accepted.
- **Headers are graph edges.** Requires, Replaces and Superseded-By become edges of the plan DAG, so the scheduler sees which proposals depend on which.
- **Provisional areas.** PEP 1 has a Provisional status, and [PEP 387](https://peps.python.org/pep-0387/) exempts provisional APIs from its compatibility policy. Give unstable areas the same status: the gates run, but a statement there may still change without a deprecation.

### Accepted divergences

Python names the cases where breaking a rule is the right call, and who may grant an exception. Do the same: an exception without a listed reason is a defect.

| Python's rule | The accepted divergence | In this method |
| --- | --- | --- |
| [PEP 8](https://peps.python.org/pep-0008/), "A Foolish Consistency is the Hobgoblin of Little Minds" | Ignore a guideline when it makes code less readable; for consistency with surrounding code that breaks it; for code that predates the guideline with no other reason to touch it; for compatibility with older versions | A guard exception must cite one of these four reasons, with an expiry date. Code that predates a guard stays at its level until the characterize path brings it in |
| PEP 8: "do not break backwards compatibility just to comply with this PEP" | Style never justifies a break | A guard or a size limit never justifies changing a frozen statement or a public API |
| [PEP 387](https://peps.python.org/pep-0387/) deprecation: at least two years of warnings before removal | Only the Steering Council grants an exception, "only for extreme situations such as dangerously broken or insecure features or features no one could reasonably be depending on" | Only the owner grants an exception to a gate or to the deprecation of a public API, and only for the same two reasons. The exception is a proposal with its own record |
| PEP 387 soft deprecation | Documentation only: no warning, no scheduled removal | A statement marked for review in the docs that does not yet block anything |

The parallel is close, but not exact. A PEP debate runs for weeks among people; here, most of the drafting and objection is done by agents in hours. Keep the human decision points of PEPs (the decider, the resolution, the dissent on record), and let agents do the drafting, the editor's checks and the Rejected Ideas lookups.

