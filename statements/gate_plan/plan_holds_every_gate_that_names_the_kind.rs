// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0007-excerpt.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`"
// pdd-claim: Each gate of the input whose kinds name the kind is in the plan.
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_holds_every_gate_that_names_the_kind(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>) -> bool
    decreases gates.len(), out.len(), if gates.len() > 0 { gates[0].kinds.len() } else { 0 },
{
    if gates.len() == 0 {
        true
    } else if gates.len() > 1 {
        plan_holds_every_gate_that_names_the_kind(seq![gates[0]], kind, out)
            && plan_holds_every_gate_that_names_the_kind(gates.drop_first(), kind, out)
    } else if out.len() > 0 {
        out[0] == gates[0] || plan_holds_every_gate_that_names_the_kind(gates, kind, out.drop_first())
    } else if gates[0].kinds.len() == 0 {
        true
    } else if gates[0].kinds[0] == kind {
        false
    } else {
        plan_holds_every_gate_that_names_the_kind(
            seq![Gate { kinds: gates[0].kinds.drop_first(), ..gates[0] }],
            kind,
            out,
        )
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    plan_holds_every_gate_that_names_the_kind_plan_contains(gates, kind);
    plan_holds_every_gate_that_names_the_kind_all(gates, kind, spec_plan(gates, kind));
}

proof fn plan_holds_every_gate_that_names_the_kind_single(g: Gate, kind: Seq<u8>, out: Seq<Gate>)
    ensures
        plan_holds_every_gate_that_names_the_kind(seq![g], kind, out) == (out.contains(g) || !names_kind(
            g.kinds,
            kind,
        )),
    decreases out.len(), g.kinds.len(),
{
    let s = seq![g];
    assert(s[0] == g);
    if out.len() > 0 {
        let t = out.drop_first();
        plan_holds_every_gate_that_names_the_kind_single(g, kind, t);
        if out[0] == g {
            assert(out.contains(g));
        } else if t.contains(g) {
            let k = choose|k: int| 0 <= k < t.len() && t[k] == g;
            assert(out[k + 1] == g);
        } else {
            assert forall|k: int| 0 <= k < out.len() implies out[k] != g by {
                if k > 0 {
                    assert(out[k] == t[k - 1]);
                }
            }
        }
    } else if g.kinds.len() == 0 {
    } else if g.kinds[0] == kind {
    } else {
        let h = Gate { kinds: g.kinds.drop_first(), ..g };
        plan_holds_every_gate_that_names_the_kind_single(h, kind, out);
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_all(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> out.contains(#[trigger] gates[i]),
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, out),
    decreases gates.len(),
{
    if gates.len() == 1 {
        assert(gates =~= seq![gates[0]]);
        plan_holds_every_gate_that_names_the_kind_single(gates[0], kind, out);
    } else if gates.len() > 1 {
        plan_holds_every_gate_that_names_the_kind_single(gates[0], kind, out);
        let t = gates.drop_first();
        assert forall|i: int| 0 <= i < t.len() && names_kind(t[i].kinds, kind) implies out.contains(#[trigger] t[i]) by {
            assert(t[i] == gates[i + 1]);
        }
        plan_holds_every_gate_that_names_the_kind_all(t, kind, out);
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_insert(s: Seq<Gate>, g: Gate)
    ensures
        insert_by_cost_rank(s, g).contains(g),
        forall|j: int| 0 <= j < s.len() ==> insert_by_cost_rank(s, g).contains(#[trigger] s[j]),
    decreases s.len(),
{
    let r = insert_by_cost_rank(s, g);
    if s.len() == 0 {
        assert(r[0] == g);
    } else if g.cost_rank < s[0].cost_rank || (g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name)) {
        assert(r == seq![g] + s);
        assert(r[0] == g);
        assert forall|j: int| 0 <= j < s.len() implies r.contains(#[trigger] s[j]) by {
            assert(r[j + 1] == s[j]);
        }
    } else {
        let t = s.drop_first();
        plan_holds_every_gate_that_names_the_kind_insert(t, g);
        let u = insert_by_cost_rank(t, g);
        assert(r == seq![s[0]] + u);
        let k = choose|k: int| 0 <= k < u.len() && u[k] == g;
        assert(r[k + 1] == g);
        assert forall|j: int| 0 <= j < s.len() implies r.contains(#[trigger] s[j]) by {
            if j == 0 {
                assert(r[0] == s[0]);
            } else {
                assert(t[j - 1] == s[j]);
                assert(u.contains(t[j - 1]));
                let m = choose|m: int| 0 <= m < u.len() && u[m] == t[j - 1];
                assert(r[m + 1] == s[j]);
            }
        }
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_plan_contains(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        forall|i: int|
            0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> spec_plan(gates, kind).contains(
                #[trigger] gates[i],
            ),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let d = gates.drop_last();
        plan_holds_every_gate_that_names_the_kind_plan_contains(d, kind);
        let p = spec_plan(d, kind);
        if names_kind(gates.last().kinds, kind) {
            plan_holds_every_gate_that_names_the_kind_insert(p, gates.last());
        }
        assert forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) implies spec_plan(
            gates,
            kind,
        ).contains(#[trigger] gates[i]) by {
            if i < gates.len() - 1 {
                assert(d[i] == gates[i]);
                assert(p.contains(d[i]));
                if names_kind(gates.last().kinds, kind) {
                    let m = choose|m: int| 0 <= m < p.len() && p[m] == d[i];
                    assert(insert_by_cost_rank(p, gates.last()).contains(p[m]));
                }
            }
        }
    }
}

} // verus!
