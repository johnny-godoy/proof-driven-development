// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0007-excerpt.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`"
// pdd-claim: The plan has exactly as many gates as the input has gates whose kinds name the kind (depends on the open choice: a gate whose kinds name the kind twice counts once).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_has_one_place_for_each_gate_that_names_the_kind(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Seq<Gate>,
) -> bool
    decreases gates.len(), if gates.len() > 0 { gates.last().kinds.len() } else { 0 },
{
    if gates.len() == 0 {
        out.len() == 0
    } else if gates.last().kinds.len() == 0 {
        plan_has_one_place_for_each_gate_that_names_the_kind(gates.drop_last(), kind, out)
    } else if gates.last().kinds[0] == kind {
        out.len() > 0 && plan_has_one_place_for_each_gate_that_names_the_kind(gates.drop_last(), kind, out.drop_last())
    } else {
        plan_has_one_place_for_each_gate_that_names_the_kind(
            gates.update(gates.len() - 1, Gate { kinds: gates.last().kinds.drop_first(), ..gates.last() }),
            kind,
            out,
        )
    }
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    plan_has_one_place_for_each_gate_that_names_the_kind_by_length(gates, kind, spec_plan(gates, kind));
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(s: Seq<Gate>, g: Gate)
    ensures insert_by_cost_rank(s, g).len() == s.len() + 1,
    decreases s.len(),
{
    if s.len() > 0 {
        plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(s.drop_first(), g);
    }
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_by_length(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires out.len() == spec_plan(gates, kind).len(),
    ensures plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, out),
    decreases gates.len(), if gates.len() > 0 { gates.last().kinds.len() } else { 0 },
{
    if gates.len() == 0 {
    } else if gates.last().kinds.len() == 0 {
        assert(!names_kind(gates.last().kinds, kind));
        plan_has_one_place_for_each_gate_that_names_the_kind_by_length(gates.drop_last(), kind, out);
    } else if gates.last().kinds[0] == kind {
        assert(names_kind(gates.last().kinds, kind));
        plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(
            spec_plan(gates.drop_last(), kind),
            gates.last(),
        );
        plan_has_one_place_for_each_gate_that_names_the_kind_by_length(gates.drop_last(), kind, out.drop_last());
    } else {
        let g = gates.last();
        let h = Gate { kinds: g.kinds.drop_first(), ..g };
        let g2 = gates.update(gates.len() - 1, h);
        assert(g2.drop_last() =~= gates.drop_last());
        assert(g2.last() == h);
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
        plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(spec_plan(gates.drop_last(), kind), g);
        plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(spec_plan(gates.drop_last(), kind), h);
        assert(spec_plan(g2, kind).len() == spec_plan(gates, kind).len());
        plan_has_one_place_for_each_gate_that_names_the_kind_by_length(g2, kind, out);
    }
}

} // verus!
