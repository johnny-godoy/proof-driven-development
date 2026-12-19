//! Whole-chain facts of unit 2, which the mutant judge cannot evaluate at one input (proposal 0005).
//!
//! 1. The statements determine the spec: an output that meets every statement about `spec_append` (or
//!    `spec_verify`) equals the spec's output. So an implementation that meets the statements equals the spec, and a
//!    code mutant that still verifies is equivalent.
//! 2. A mechanical mutant that no input can tell apart from the spec, proven equivalent.
//! 3. The tamper lemma: two different chains that both verify and end in the same last hash give two different
//!    entries with the same hash. The proof builds the collision. With SHA-256 as the hash, it reduces a forged
//!    history to a SHA-256 collision; it assumes nothing about collisions (proposal 0005, "What is proved").
use vstd::prelude::*;
use crate::receipts::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------- 1. The statements determine the spec

/// `append_keeps_every_earlier_entry` means: every position of the old chain is the same in `out`.
proof fn kept_entries_are_equal(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>, i: int)
    requires
        append_keeps_every_earlier_entry(hash, chain, content, out),
        0 <= i < chain.len(),
    ensures
        i < out.len(),
        out[i] == chain[i],
    decreases chain.len(),
{
    if i > 0 {
        kept_entries_are_equal(hash, chain.subrange(1, chain.len() as int), content,
            out.subrange(1, out.len() as int), i - 1);
    }
}

pub proof fn append_statements_determine_spec(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>)
    requires
        append_adds_exactly_one_entry(hash, chain, content, out),
        append_keeps_every_earlier_entry(hash, chain, content, out),
        append_stores_the_given_content_in_the_new_entry(hash, chain, content, out),
        append_names_the_hash_of_the_last_entry(hash, chain, content, out),
        append_to_empty_chain_names_the_start_value(hash, chain, content, out),
    ensures
        out == spec_append(hash, chain, content),
{
    let s = spec_append(hash, chain, content);
    assert forall|i: int| 0 <= i < out.len() implies out[i] == s[i] by {
        if i < chain.len() {
            kept_entries_are_equal(hash, chain, content, out, i);
        }
    }
    assert(out =~= s);
}

/// What `verify_rejects_an_entry_that_does_not_name_the_hash_before_it` says when `out` is true: every link is
/// right. With the first entry's start value, that is `spec_verify`.
proof fn linked_chain_verifies(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    requires
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, true),
        chain.len() > 0 ==> chain[0].prev == Seq::<u8>::empty(),
    ensures
        spec_verify(hash, chain),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        let rest = chain.drop_last();
        assert(rest[0] == chain[0]);
        linked_chain_verifies(hash, rest);
    }
}

/// What `verify_accepts_a_chain_where_every_entry_names_the_hash_before_it` says when `out` is false: the chain is
/// broken, so `spec_verify` is false.
proof fn broken_chain_fails(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    requires
        chain.len() > 0,
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, false),
    ensures
        !spec_verify(hash, chain),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        let rest = chain.drop_last();
        if chain[chain.len() - 1].prev == hash(chain[chain.len() - 2]) {
            broken_chain_fails(hash, rest);
        }
    }
}

pub proof fn verify_statements_determine_spec(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, out: bool)
    requires
        verify_accepts_the_empty_chain(hash, chain, out),
        verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, chain, out),
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, out),
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, out),
    ensures
        out == spec_verify(hash, chain),
{
    if out {
        linked_chain_verifies(hash, chain);
    } else if chain.len() > 0 {
        broken_chain_fails(hash, chain);
    }
}

/// Both functions at once; `scripts/mutate_code.py` looks for this name before it calls a verifying code mutant
/// equivalent.
pub proof fn statements_determine_spec(
    hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, appended: Seq<Entry>, checked: bool,
)
    requires
        append_adds_exactly_one_entry(hash, chain, content, appended),
        append_keeps_every_earlier_entry(hash, chain, content, appended),
        append_stores_the_given_content_in_the_new_entry(hash, chain, content, appended),
        append_names_the_hash_of_the_last_entry(hash, chain, content, appended),
        append_to_empty_chain_names_the_start_value(hash, chain, content, appended),
        verify_accepts_the_empty_chain(hash, chain, checked),
        verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, chain, checked),
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, checked),
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, checked),
    ensures
        appended == spec_append(hash, chain, content),
        checked == spec_verify(hash, chain),
{
    append_statements_determine_spec(hash, chain, content, appended);
    verify_statements_determine_spec(hash, chain, checked);
}

/// Proposal 0005, first claim: appending to a chain that verifies gives a chain that verifies. With
/// `append_statements_determine_spec`, it holds of every output that meets the statements, so of `append` in chain.rs.
pub proof fn append_keeps_a_chain_verified(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    requires
        spec_verify(hash, chain),
    ensures
        spec_verify(hash, spec_append(hash, chain, content)),
{
    let out = spec_append(hash, chain, content);
    assert(out.drop_last() =~= chain);
}

// ---------------------------------------------------------------- 2. Proven equivalent mechanical mutants

/// The mechanical mutant keep_only_the_new_entry_at_line_3_in_append: on an empty chain, `seq![e]` in place of
/// `chain.push(e)`. Both are the chain of the one new entry.
pub open spec fn mutant_keep_only_the_new_entry_at_line_3_in_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() == 0 {
        seq![Entry { content: content, prev: Seq::<u8>::empty() }]
    } else {
        chain.push(Entry { content: content, prev: hash(chain[chain.len() - 1]) })
    }
}

proof fn keep_only_the_new_entry_at_line_3_in_append_is_equivalent(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures
        mutant_keep_only_the_new_entry_at_line_3_in_append(hash, chain, content) == spec_append(hash, chain, content),
{
    assert(mutant_keep_only_the_new_entry_at_line_3_in_append(hash, chain, content) =~= spec_append(hash, chain, content));
}

// ---------------------------------------------------------------- 3. A forged chain gives a collision

/// Two different chains that both verify and whose last entries have the same hash give two different entries with
/// the same hash. The one fact about the hash that the proof uses is that it never returns the empty start value; a
/// SHA-256 digest always has 32 bytes. Nothing is assumed about collisions: the result is one.
pub proof fn forged_chain_gives_a_collision(hash: spec_fn(Entry) -> Hash, kept: Seq<Entry>, forged: Seq<Entry>) -> (pair: (Entry, Entry))
    requires
        forall|e: Entry| #[trigger] hash(e) != Seq::<u8>::empty(),
        spec_verify(hash, kept),
        spec_verify(hash, forged),
        kept.len() > 0,
        forged.len() > 0,
        kept != forged,
        hash(kept[kept.len() - 1]) == hash(forged[forged.len() - 1]),
    ensures
        pair.0 != pair.1,
        hash(pair.0) == hash(pair.1),
    decreases kept.len() + forged.len(),
{
    let a = kept[kept.len() - 1];
    let b = forged[forged.len() - 1];
    if a != b {
        return (a, b);
    }
    if kept.len() == 1 && forged.len() == 1 {
        assert(kept =~= forged);
        assert(false);
        return (a, b);
    }
    if kept.len() == 1 {
        // The forged chain's last entry names a hash, the real one's names the start value, and they are one entry.
        assert(hash(forged[forged.len() - 2]) == Seq::<u8>::empty());
        assert(false);
        return (a, b);
    }
    if forged.len() == 1 {
        assert(hash(kept[kept.len() - 2]) == Seq::<u8>::empty());
        assert(false);
        return (a, b);
    }
    let r = kept.drop_last();
    let f = forged.drop_last();
    if r == f {
        assert(kept =~= r.push(a));
        assert(forged =~= f.push(b));
        assert(false);
    }
    assert(r[r.len() - 1] == kept[kept.len() - 2]);
    assert(f[f.len() - 1] == forged[forged.len() - 2]);
    forged_chain_gives_a_collision(hash, r, f)
}

} // verus!
