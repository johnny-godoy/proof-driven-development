//! The spec of the hash chain of receipts (unit 2).
//!
//! Source: `docs/method.md` at commit f0cddff, section "Running it on Claude Code", line 578:
//! "Every gate writes a receipt: the gate, the input hashes, the tool versions, the result and the time. Append each
//! receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."
//! Shape: accepted proposal 0005. The hash function is a parameter, so the spec works for any hash function. The spec
//! computes no real hash: the driver computes SHA-256 outside the core.
use vstd::prelude::*;

verus! {

/// A hash value, as bytes. The driver gives the SHA-256 digest (32 bytes); the spec does not fix the length.
/// An exec implementation mirrors it with `Vec<u8>`.
pub type Hash = Seq<u8>;

/// One entry of the log `events.jsonl`: the content the driver wrote, plus the hash of the previous entry.
///
/// Decision 0006, "the hash of an entry covers its whole line": the content is the bytes of the entry as the driver
/// encoded them, whatever their kind (a receipt or any other record). The source says "Append each receipt to
/// `events.jsonl` with the hash of the previous entry" and does not say how an entry becomes bytes. The spec assumes
/// only that the hash function is applied to the whole `Entry` (content and previous hash together); the driver fixes
/// the byte encoding (for example the JSON line with the previous hash as a field) and hands the core each entry with
/// its hash.
pub struct Entry {
    pub content: Seq<u8>,
    pub prev: Hash,
}

/// A receipt, with the fields the source names. The chain functions below do not use this type: a receipt is one kind
/// of content, and the chain covers every entry whatever its kind.
///
/// Source, line 578: "Every gate writes a receipt: the gate, the input hashes, the tool versions, the result and the
/// time." Source, line 410: "Record the model in the receipt".
///
/// Decision 0006, "the types of the receipt fields": the source names the fields but not their types; the gate, the
/// result and the model are text (UTF-8 bytes); the input hashes are a list of hashes; the tool versions are a list of
/// text lines (for example "verus 0.2026.12.13"); the time is a count of seconds since the Unix epoch in a `u64`.
pub struct Receipt {
    pub gate: Seq<u8>,
    pub input_hashes: Seq<Hash>,
    pub tool_versions: Seq<Seq<u8>>,
    pub result: Seq<u8>,
    pub time: u64,
    pub model: Seq<u8>,
}

/// The chain after one more entry with the given content is appended to it. The new entry names the hash of the
/// previous last entry, or the start value when the chain is empty. Nothing else changes.
///
/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry".
///
/// Decision 0006, "the first entry names an empty value": the start value is the empty byte sequence. The source does
/// not name one. The empty sequence needs no constant, and no SHA-256 digest equals it, because a digest always has 32
/// bytes.
pub open spec fn spec_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() == 0 {
        chain.push(Entry { content: content, prev: Seq::<u8>::empty() })
    } else {
        chain.push(Entry { content: content, prev: hash(chain[chain.len() - 1]) })
    }
}

/// True exactly when every entry names the hash of the entry before it, and the first entry names the start value.
///
/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of
/// history breaks the chain."
///
/// Decision 0006, "an empty log passes the check": the empty chain verifies. The source says nothing about an empty
/// log; it has no entry that names a wrong hash, and appending to it must give a chain that verifies.
/// Decision 0006: the start value is the empty byte sequence (see `spec_append`).
/// Decision 0006, "the chain check does not look at the time": the check does not reject a time that goes backwards.
/// The source asks only for the hash of the previous entry, and the chain covers entries of every kind, so the check
/// does not read the content.
pub open spec fn spec_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() == 0 {
        true
    } else if chain.len() == 1 {
        chain[0].prev == Seq::<u8>::empty()
    } else {
        chain[chain.len() - 1].prev == hash(chain[chain.len() - 2])
            && spec_verify(hash, chain.drop_last())
    }
}

/// Test fixture, not the real hash: the real hash is SHA-256, computed by the driver outside the core.
/// A position-weighted fold of bytes modulo 65521, used by `example_hash`.
pub open spec fn example_fold(bytes: Seq<u8>, seed: nat) -> nat
    decreases bytes.len(),
{
    if bytes.len() == 0 {
        seed
    } else {
        ((example_fold(bytes.drop_last(), seed) * 31 + bytes[bytes.len() - 1] + 1) % 65521) as nat
    }
}

/// Test fixture, not the real hash. A small hash for the golden cases, cheap under `by (compute)`. It is not
/// injective, but two entries that differ in one field usually get different values. Its value is two bytes, so it
/// never equals the empty start value.
pub open spec fn example_hash(e: Entry) -> Hash {
    let v1 = example_fold(e.content, 7);
    let v2 = example_fold(e.prev, ((v1 * 17 + e.content.len() + 5) % 65521) as nat);
    seq![(v2 / 256) as u8, (v2 % 256) as u8]
}

// Golden cases. The fixture values: example_hash({content [1], prev []}) == [14, 145], and
// example_hash({content [2], prev [14, 145]}) == [243, 175].

/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry". An empty log has no
/// entry that breaks the chain (decision 0006: the empty chain verifies).
proof fn golden_empty_chain_verifies() {
    assert(spec_verify(|e: Entry| example_hash(e), Seq::<Entry>::empty())) by (compute);
}

/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry". The first entry has
/// no previous entry, so it names the start value (decision 0006: the empty byte sequence).
proof fn golden_append_to_empty_names_start_value() {
    assert(spec_append(|e: Entry| example_hash(e), Seq::<Entry>::empty(), seq![1u8])
        =~= seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }]) by (compute);
}

/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry". The third entry names
/// the hash of the second, and the first two stay as they were.
proof fn golden_append_to_chain_of_two_names_hash_of_last() {
    assert(spec_append(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
            Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
        ],
        seq![3u8],
    ) =~= seq![
        Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
        Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
        Entry { content: seq![3u8], prev: seq![243u8, 175u8] },
    ]) by (compute);
}

/// Source, line 578: "with the hash of the previous entry". A chain of two built by appending verifies.
proof fn golden_chain_of_two_verifies() {
    assert(spec_verify(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
            Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
        ],
    )) by (compute);
}

/// Source, line 578: "so a rewrite of history breaks the chain". The second entry names a wrong hash, so the chain
/// does not verify.
proof fn golden_second_entry_with_wrong_hash_fails() {
    assert(!spec_verify(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
            Entry { content: seq![2u8], prev: seq![14u8, 146u8] },
        ],
    )) by (compute);
}

/// Source, line 578: "so a rewrite of history breaks the chain". The first entry of the content changed after the
/// second was written: the second entry names the hash of the old first entry, so the chain does not verify.
proof fn golden_changed_first_content_fails() {
    assert(!spec_verify(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![9u8], prev: Seq::<u8>::empty() },
            Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
        ],
    )) by (compute);
}

/// Source, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry". The first entry
/// names a value other than the start value (decision 0006: the empty byte sequence), so the chain does not verify.
proof fn golden_first_entry_with_wrong_start_value_fails() {
    assert(!spec_verify(
        |e: Entry| example_hash(e),
        seq![Entry { content: seq![1u8], prev: seq![0u8] }],
    )) by (compute);
}

/// Source, line 578: "so a rewrite of history breaks the chain". The two entries of a chain that verifies, swapped,
/// give a chain that does not verify.
proof fn golden_two_entries_swapped_fails() {
    assert(!spec_verify(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
            Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
        ],
    )) by (compute);
}

/// Source, line 578: "so a rewrite of history breaks the chain". The last entry removed from a chain of three that
/// verifies leaves a chain that still verifies: the chain shows a rewrite of history, not a truncation of its end
/// (proposal 0005 puts the last hash outside the chain, "still ending in the same last hash").
proof fn golden_prefix_of_valid_chain_verifies() {
    assert(spec_verify(
        |e: Entry| example_hash(e),
        seq![
            Entry { content: seq![1u8], prev: Seq::<u8>::empty() },
            Entry { content: seq![2u8], prev: seq![14u8, 145u8] },
            Entry { content: seq![3u8], prev: seq![243u8, 175u8] },
        ].drop_last(),
    )) by (compute);
}

/// Source, line 578: "so a rewrite of history breaks the chain". The first entry removed from a chain of two: the
/// remaining entry names a hash, not the start value, so the chain does not verify.
proof fn golden_first_entry_removed_fails() {
    assert(!spec_verify(
        |e: Entry| example_hash(e),
        seq![Entry { content: seq![2u8], prev: seq![14u8, 145u8] }],
    )) by (compute);
}

} // verus!
