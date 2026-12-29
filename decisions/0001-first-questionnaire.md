# Decision 0001: Answers to the first questionnaire

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-16 |
| Decider | The owner |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |

A later decision supersedes this one. Nobody edits it after acceptance.

| Question | Answer | Consequence |
| --- | --- | --- |
| Verifier of the driver | Rust with Verus | The core reaches PROVEN ON CODE. Trusted base: Verus, vstd, Z3, rustc. Mechanical mutants need our own operators, because cargo-mutants cannot see inside `verus! { }` |
| Scope of v0 | Operation state machine, hash-chained receipts, gates with negative controls, `pdd.toml` | No scheduler, no multi-unit orchestration, no marketplace package in v0. The open question "CP-SAT in v0" is answered no for v0 |
| Owner's hours | America/Santiago, 19:00-23:00 on weekdays, and weekend mornings | Questions and audits are batched for those hours. Expect answers in the evening, Santiago time |
| Auditor | The owner, who is also the owner of the source | Every report states that the audit is not independent and that seeded review is off. A fresh-context reviewer agent reads each statement against its source first; its findings are evidence, not decisions |
