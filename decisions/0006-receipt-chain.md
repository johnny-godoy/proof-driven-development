# Decision 0006: Answers to questionnaire 0006

| Header | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-12-19 |
| Decider | The owner, who is also the auditor (not independent) |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e` |
| Questionnaire | `questionnaires/0006-receipt-chain.toml` |
| Unit | 2, the hash chain of receipts (proposal 0005) |

A later decision supersedes this one. Nobody edits it after acceptance. This decision ranks above the method where they
conflict, for the receipts unit.

## Answers

The owner answered in chat: "On questionnaire, my answer agrees with all defaults." So every question takes its
recommended answer. Changed from the recommended answer: none.

- **The first entry names an empty value as its previous hash:** Yes. The first entry names the empty value.
- **An empty log passes the check:** Yes. An empty log passes the check.
- **The chain check does not look at the time in a receipt:** Yes. The chain check reads only the links, not the times.
- **The chain alone cannot see that its last entries were cut off:** Yes. The chain accepts this limit; the signature and the protected branch cover it.
- **Appending takes only the new content, and computes the link itself:** Yes. Append takes the content and computes the link.
- **The hash of an entry covers its whole line, in an encoding where two different entries never give the same bytes:** Yes. The hash covers the whole line, and the encoding never gives two entries the same line.
- **The driver is tested to hand the core the hash of each line:** Yes. The driver unit tests that it hashes each line and hands over the result at the right position.
- **The types of the receipt fields:** Yes. These types.
- **The check that every receipt holds its fields moves to the driver unit:** Yes. The driver unit checks the fields; this unit reports the claim as missing.

## What follows

- **The spec stays as it is.** Its five open choices are now the owner's: the first entry names the empty value, an
  empty log passes the check, the check does not read times, a cut-off end is left to the CI signature and the
  protected branch, and `spec_append` takes the content and computes the link. The `OPEN:` comments in
  `core/src/receipts/spec.rs` now cite this decision.
- **Statements.** The nine statements of `statements/receipts/` become final. Before they freeze, their `pdd-source`
  lines cite this decision where they depend on one of its answers, and the method excerpt by its sentence, not by a
  line of `docs/method.md` (review finding R11 of the unit 2 report). Their predicates do not change.
- **Duties of the driver unit.** The answers on the hash and the receipt fields are duties of the unit that builds the
  driver, which must state and test them:
  - encode each entry as one line of canonical JSON, with the content and the link as separate fields, so that two
    different entries never give the same line, and test it by reading each line back;
  - hand the core the SHA-256 of line i at position i, and test it on real logs, including one with a changed line;
  - write receipts against a schema with the gate, the input hashes, the tool versions, the result, the time (Unix
    seconds) and the model, and test that a receipt without a field is refused.
- **Claim levels.** The tamper claim stays at PROVEN ON MODEL, given H (no SHA-256 collision), E (the encoding) and N
  (a hash is never empty), until the driver unit tests E and N. The receipt fields and the driver's hashes stay MISSING
  until the driver unit.
