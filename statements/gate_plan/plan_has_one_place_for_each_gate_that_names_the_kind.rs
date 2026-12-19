// pdd-status: frozen
// pdd-sha256: c440ee1f04dbc2783a763c2f17c30ee8ccbb3dbd9c2428a86ec7233db795510e
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`" and decisions/0007-gate-plan.md, "A gate that names a kind twice is in its plan once: Yes."
// pdd-claim: When there is a plan, it has exactly as many gates as the input has gates whose kinds name the kind (decision 0007: a gate whose kinds name the kind twice counts once).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_has_one_place_for_each_gate_that_names_the_kind(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
) -> bool
    decreases gates.len(), if gates.len() > 0 { gates.last().kinds.len() } else { 0 },
{
    match out {
        None => true,
        Some(p) => if gates.len() == 0 {
            p.len() == 0
        } else if gates.last().kinds.len() == 0 {
            plan_has_one_place_for_each_gate_that_names_the_kind(gates.drop_last(), kind, out)
        } else if gates.last().kinds[0] == kind {
            p.len() > 0 && plan_has_one_place_for_each_gate_that_names_the_kind(
                gates.drop_last(),
                kind,
                Some(p.drop_last()),
            )
        } else {
            plan_has_one_place_for_each_gate_that_names_the_kind(
                gates.update(gates.len() - 1, Gate { kinds: gates.last().kinds.drop_first(), ..gates.last() }),
                kind,
                out,
            )
        },
    }
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    match spec_plan(gates, kind) {
        None => {},
        Some(q) => {
            plan_has_one_place_for_each_gate_that_names_the_kind_by_length(gates, kind, q, q);
        },
    }
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(s: Seq<Gate>, g: Gate)
    ensures insert_by_cost_rank(s, g).len() == s.len() + 1,
    decreases s.len(),
{
    if s.len() > 0 {
        plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(s.drop_first(), g);
    }
}

// The statement on `d` with gate `g` after it takes one place of `p` for `g` exactly when `g` names the kind.
proof fn plan_has_one_place_for_each_gate_that_names_the_kind_last(d: Seq<Gate>, g: Gate, kind: Seq<u8>, p: Seq<Gate>)
    ensures
        plan_has_one_place_for_each_gate_that_names_the_kind(d.push(g), kind, Some(p)) == if names_kind(
            g.kinds,
            kind,
        ) {
            p.len() > 0 && plan_has_one_place_for_each_gate_that_names_the_kind(d, kind, Some(p.drop_last()))
        } else {
            plan_has_one_place_for_each_gate_that_names_the_kind(d, kind, Some(p))
        },
    decreases g.kinds.len(),
{
    let s = d.push(g);
    assert(s.last() == g);
    assert(s.drop_last() =~= d);
    if g.kinds.len() == 0 {
        assert(!names_kind(g.kinds, kind));
    } else if g.kinds[0] == kind {
        assert(names_kind(g.kinds, kind));
    } else {
        let h = Gate { kinds: g.kinds.drop_first(), ..g };
        assert(s.update(s.len() - 1, h) =~= d.push(h));
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
        plan_has_one_place_for_each_gate_that_names_the_kind_last(d, h, kind, p);
    }
}

proof fn plan_has_one_place_for_each_gate_that_names_the_kind_by_length(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    q: Seq<Gate>,
    p: Seq<Gate>,
)
    requires
        spec_plan(gates, kind) == Some(q),
        p.len() == q.len(),
    ensures plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, Some(p)),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let d = gates.drop_last();
        assert(gates =~= d.push(gates.last()));
        plan_has_one_place_for_each_gate_that_names_the_kind_last(d, gates.last(), kind, p);
        match spec_plan(d, kind) {
            None => {},
            Some(q2) => {
                if names_kind(gates.last().kinds, kind) {
                    plan_has_one_place_for_each_gate_that_names_the_kind_insert_length(q2, gates.last());
                    plan_has_one_place_for_each_gate_that_names_the_kind_by_length(d, kind, q2, p.drop_last());
                } else {
                    plan_has_one_place_for_each_gate_that_names_the_kind_by_length(d, kind, q2, p);
                }
            },
        }
    }
}

} // verus!
