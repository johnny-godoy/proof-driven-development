use vstd::prelude::*;
use crate::receipts::spec::*;
use crate::statements::*;

verus! {

/// One entry of the log, as exec data. It mirrors the spec's `Entry`.
pub struct ExecEntry {
    pub content: Vec<u8>,
    pub prev: Vec<u8>,
}

impl View for ExecEntry {
    type V = Entry;

    open spec fn view(&self) -> Entry {
        Entry { content: self.content@, prev: self.prev@ }
    }
}

/// The view of an exec chain: each exec entry mapped to its spec entry.
pub open spec fn view_chain(c: Seq<ExecEntry>) -> Seq<Entry> {
    c.map_values(|e: ExecEntry| e@)
}

/// The rule "every earlier entry is unchanged" follows when the output is one longer and agrees on every old position.
proof fn lemma_keeps_every_earlier_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>)
    requires
        out.len() == chain.len() + 1,
        forall|i: int| 0 <= i < chain.len() ==> out[i] == chain[i],
    ensures
        append_keeps_every_earlier_entry(hash, chain, content, out),
    decreases chain.len(),
{
    if chain.len() > 0 {
        let c1 = chain.subrange(1, chain.len() as int);
        let o1 = out.subrange(1, out.len() as int);
        assert forall|i: int| 0 <= i < c1.len() implies o1[i] == c1[i] by {
            assert(o1[i] == out[i + 1]);
            assert(c1[i] == chain[i + 1]);
        }
        lemma_keeps_every_earlier_entry(hash, c1, content, o1);
    }
}

/// A chain that verifies has every prefix verify.
proof fn lemma_verify_prefix(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, k: int)
    requires
        0 <= k <= chain.len(),
        spec_verify(hash, chain),
    ensures
        spec_verify(hash, chain.subrange(0, k)),
    decreases chain.len(),
{
    if k == chain.len() {
        assert(chain.subrange(0, k) =~= chain);
    } else {
        let d = chain.drop_last();
        assert(spec_verify(hash, d));
        lemma_verify_prefix(hash, d, k);
        assert(d.subrange(0, k) =~= chain.subrange(0, k));
    }
}

proof fn lemma_verify_accepts(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        lemma_verify_accepts(hash, chain.drop_last());
    }
}

proof fn lemma_verify_rejects_first(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures
        verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        lemma_verify_rejects_first(hash, chain.drop_last());
        assert(chain.drop_last()[0] == chain[0]);
    }
}

proof fn lemma_verify_rejects_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        lemma_verify_rejects_entry(hash, chain.drop_last());
    }
}

/// Byte-by-byte equality of two byte vectors.
fn bytes_eq(a: &Vec<u8>, b: &Vec<u8>) -> (r: bool)
    ensures
        r == (a@ == b@),
{
    if a.len() != b.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a.len()
        invariant
            a.len() == b.len(),
            0 <= i <= a.len(),
            forall|j: int| 0 <= j < i ==> a@[j] == b@[j],
        decreases a.len() - i,
    {
        if a[i] != b[i] {
            return false;
        }
        i = i + 1;
    }
    assert(a@ =~= b@);
    true
}

/// Appends an entry with the given content. The driver computes `last_hash`, the hash of the last entry, outside the
/// core; when the chain is empty, `last_hash` is not read.
pub fn append(Ghost(hash): Ghost<spec_fn(Entry) -> Hash>, chain: Vec<ExecEntry>, content: Vec<u8>, last_hash: Vec<u8>)
    -> (r: Vec<ExecEntry>)
    requires
        chain.len() > 0 ==> last_hash@ == hash(chain@[chain.len() - 1]@),
    ensures
        append_adds_exactly_one_entry(hash, view_chain(chain@), content@, view_chain(r@)),
        append_keeps_every_earlier_entry(hash, view_chain(chain@), content@, view_chain(r@)),
        append_names_the_hash_of_the_last_entry(hash, view_chain(chain@), content@, view_chain(r@)),
        append_stores_the_given_content_in_the_new_entry(hash, view_chain(chain@), content@, view_chain(r@)),
        append_to_empty_chain_names_the_start_value(hash, view_chain(chain@), content@, view_chain(r@)),
        view_chain(r@) == spec_append(hash, view_chain(chain@), content@),
{
    let ghost old_chain = chain@;
    let ghost content_v = content@;
    let prev = if chain.len() == 0 { Vec::new() } else { last_hash };
    let mut r = chain;
    r.push(ExecEntry { content: content, prev: prev });
    proof {
        let vc = view_chain(old_chain);
        let vr = view_chain(r@);
        assert(vr =~= spec_append(hash, vc, content_v));
        assert forall|i: int| 0 <= i < vc.len() implies vr[i] == vc[i] by {
            assert(r@[i] == old_chain[i]);
        }
        lemma_keeps_every_earlier_entry(hash, vc, content_v, vr);
    }
    r
}

/// Checks the chain. The driver passes `hashes[i]`, the hash of entry i, computed outside the core.
pub fn verify(Ghost(hash): Ghost<spec_fn(Entry) -> Hash>, chain: &Vec<ExecEntry>, hashes: &Vec<Vec<u8>>) -> (r: bool)
    requires
        hashes.len() == chain.len(),
        forall|i: int| #![trigger hashes@[i]] 0 <= i < chain.len() ==> hashes@[i]@ == hash(chain@[i]@),
    ensures
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, view_chain(chain@), r),
        verify_accepts_the_empty_chain(hash, view_chain(chain@), r),
        verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, view_chain(chain@), r),
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, view_chain(chain@), r),
        r == spec_verify(hash, view_chain(chain@)),
{
    let ghost v = view_chain(chain@);
    proof {
        // The statements follow from r == spec_verify(hash, v). The exits before the loop use these facts; the loop
        // does not carry them, so the exits in and after it call the lemmas they need again.
        lemma_verify_accepts(hash, v);
        lemma_verify_rejects_first(hash, v);
        lemma_verify_rejects_entry(hash, v);
    }
    if chain.len() == 0 {
        return true;
    }
    if chain[0].prev.len() != 0 {
        proof {
            assert(v[0].prev.len() != 0);
            assert(v[0].prev != Seq::<u8>::empty());
            if spec_verify(hash, v) {
                lemma_verify_prefix(hash, v, 1);
                assert(v.subrange(0, 1)[0] == v[0]);
            }
        }
        return false;
    }
    proof {
        assert(v[0].prev =~= Seq::<u8>::empty());
        assert(v.subrange(0, 1)[0] == v[0]);
    }
    let mut i: usize = 1;
    while i < chain.len()
        invariant
            v == view_chain(chain@),
            hashes.len() == chain.len(),
            forall|k: int| #![trigger hashes@[k]] 0 <= k < chain.len() ==> hashes@[k]@ == hash(chain@[k]@),
            1 <= i <= chain.len(),
            spec_verify(hash, v.subrange(0, i as int)),
        decreases chain.len() - i,
    {
        let ok = bytes_eq(&chain[i].prev, &hashes[i - 1]);
        let ghost p = v.subrange(0, i as int + 1);
        proof {
            assert(p.drop_last() =~= v.subrange(0, i as int));
            assert(p[p.len() - 1] == v[i as int]);
            assert(p[p.len() - 2] == v[i - 1]);
            assert(v[i as int] == chain@[i as int]@);
            assert(v[i - 1] == chain@[i - 1]@);
            assert(hashes@[i - 1]@ == hash(chain@[i - 1]@));
        }
        if !ok {
            proof {
                assert(p[p.len() - 1].prev != hash(p[p.len() - 2]));
                assert(!spec_verify(hash, p));
                if spec_verify(hash, v) {
                    lemma_verify_prefix(hash, v, i as int + 1);
                }
                assert(!spec_verify(hash, v));
                lemma_verify_accepts(hash, v);
            }
            return false;
        }
        i = i + 1;
    }
    proof {
        assert(v.subrange(0, v.len() as int) =~= v);
        lemma_verify_accepts(hash, v);
        lemma_verify_rejects_first(hash, v);
        lemma_verify_rejects_entry(hash, v);
    }
    true
}

} // verus!
