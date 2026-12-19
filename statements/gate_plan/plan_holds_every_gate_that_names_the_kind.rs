// pdd-status: frozen
// pdd-sha256: 23e134a723dc0fc9a22349fedbb1ee084ff4fbdfbf2af0959d6f08c175447d9e
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`" and decisions/0007-gate-plan.md, "The `when` field of a gate does not filter the plan in this unit: Yes. A later unit decides."
// pdd-claim: When there is a plan, each gate of the input whose kinds name the kind is in it (decision 0007: the `when` field of a gate does not filter the plan in this unit).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_holds_every_gate_that_names_the_kind(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
) -> bool
    decreases
        gates.len(),
        match out {
            Some(p) => p.len(),
            None => 0,
        },
        if gates.len() > 0 { gates[0].kinds.len() } else { 0 },
{
    match out {
        None => true,
        Some(p) => if gates.len() == 0 {
            true
        } else if gates.len() > 1 {
            plan_holds_every_gate_that_names_the_kind(seq![gates[0]], kind, out)
                && plan_holds_every_gate_that_names_the_kind(gates.drop_first(), kind, out)
        } else if p.len() > 0 {
            p[0] == gates[0] || plan_holds_every_gate_that_names_the_kind(gates, kind, Some(p.drop_first()))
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
        },
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    match spec_plan(gates, kind) {
        None => {},
        Some(p) => {
            plan_holds_every_gate_that_names_the_kind_plan_contains(gates, kind, p);
            plan_holds_every_gate_that_names_the_kind_all(gates, kind, p);
        },
    }
}

proof fn plan_holds_every_gate_that_names_the_kind_single(g: Gate, kind: Seq<u8>, out: Seq<Gate>)
    ensures
        plan_holds_every_gate_that_names_the_kind(seq![g], kind, Some(out)) == (out.contains(g) || !names_kind(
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
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, Some(out)),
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

proof fn plan_holds_every_gate_that_names_the_kind_plan_contains(gates: Seq<Gate>, kind: Seq<u8>, p: Seq<Gate>)
    requires spec_plan(gates, kind) == Some(p),
    ensures forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> p.contains(#[trigger] gates[i]),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let d = gates.drop_last();
        match spec_plan(d, kind) {
            None => {},
            Some(q) => {
                plan_holds_every_gate_that_names_the_kind_plan_contains(d, kind, q);
                if names_kind(gates.last().kinds, kind) {
                    plan_holds_every_gate_that_names_the_kind_insert(q, gates.last());
                    assert(p == insert_by_cost_rank(q, gates.last()));
                } else {
                    assert(p == q);
                }
                assert forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) implies p.contains(
                    #[trigger] gates[i],
                ) by {
                    if i < gates.len() - 1 {
                        assert(d[i] == gates[i]);
                        assert(q.contains(d[i]));
                        if names_kind(gates.last().kinds, kind) {
                            let m = choose|m: int| 0 <= m < q.len() && q[m] == d[i];
                            assert(insert_by_cost_rank(q, gates.last()).contains(q[m]));
                        }
                    }
                }
            },
        }
    }
}

} // verus!
