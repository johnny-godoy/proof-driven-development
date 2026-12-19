// pdd-status: provisional
// pdd-sha256: ee84ed349e0b84f9a9e54a954f88da18af19dbeb218f79b23d7cc307d5308411
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
// pdd-claim: After an append, every entry of the old chain is unchanged at the same position.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn append_keeps_every_earlier_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() == 0 {
        true
    } else {
        out.len() > 0 && out[0] == chain[0]
            && append_keeps_every_earlier_entry(hash, chain.subrange(1, chain.len() as int), content, out.subrange(1, out.len() as int))
    }
}

proof fn append_keeps_every_earlier_entry_induction(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_keeps_every_earlier_entry(hash, chain, content, spec_append(hash, chain, content)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        let rest = chain.subrange(1, chain.len() as int);
        let out = spec_append(hash, chain, content);
        append_keeps_every_earlier_entry_induction(hash, rest, content);
        assert(rest[rest.len() - 1] == chain[chain.len() - 1]);
        assert(out.subrange(1, out.len() as int) =~= spec_append(hash, rest, content));
    } else if chain.len() == 1 {
        let out = spec_append(hash, chain, content);
        let rest = chain.subrange(1, chain.len() as int);
        assert(rest.len() == 0);
        assert(append_keeps_every_earlier_entry(hash, rest, content, out.subrange(1, out.len() as int)));
    }
}

proof fn append_keeps_every_earlier_entry_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_keeps_every_earlier_entry(hash, chain, content, spec_append(hash, chain, content)),
{
    append_keeps_every_earlier_entry_induction(hash, chain, content);
}

} // verus!
