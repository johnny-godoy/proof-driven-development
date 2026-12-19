// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/method-excerpt.md, "**Run the cheap gates first.** Order the gates of each kind by cost: format, parse, build, the fast tests, then proofs and mutants."
// pdd-claim: In the plan, each gate has a cost rank no higher than the cost rank of the gate after it, so the cheap gates run first.
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_runs_cheaper_gates_first(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>) -> bool
    decreases out.len(),
{
    if out.len() < 2 {
        true
    } else {
        out[0].cost_rank <= out[1].cost_rank && plan_runs_cheaper_gates_first(gates, kind, out.drop_first())
    }
}

proof fn plan_runs_cheaper_gates_first_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_runs_cheaper_gates_first(gates, kind, spec_plan(gates, kind)),
{
    plan_runs_cheaper_gates_first_plan_is_sorted(gates, kind);
    plan_runs_cheaper_gates_first_from_sorted(gates, kind, spec_plan(gates, kind));
}

proof fn plan_runs_cheaper_gates_first_from_sorted(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires (forall|i: int| 0 <= i < out.len() - 1 ==> #[trigger] out[i].cost_rank <= out[i + 1].cost_rank),
    ensures plan_runs_cheaper_gates_first(gates, kind, out),
    decreases out.len(),
{
    if out.len() >= 2 {
        assert(out[0].cost_rank <= out[1].cost_rank);
        let t = out.drop_first();
        assert forall|i: int| 0 <= i < t.len() - 1 implies #[trigger] t[i].cost_rank <= t[i + 1].cost_rank by {
            assert(t[i] == out[i + 1]);
            assert(t[i + 1] == out[i + 2]);
        }
        plan_runs_cheaper_gates_first_from_sorted(gates, kind, t);
    }
}

proof fn plan_runs_cheaper_gates_first_insert(s: Seq<Gate>, g: Gate)
    requires (forall|i: int| 0 <= i < s.len() - 1 ==> #[trigger] s[i].cost_rank <= s[i + 1].cost_rank),
    ensures
        (forall|i: int| 0 <= i < insert_by_cost_rank(s, g).len() - 1 ==> #[trigger] insert_by_cost_rank(s, g)[i].cost_rank <= insert_by_cost_rank(s, g)[i + 1].cost_rank),
        insert_by_cost_rank(s, g).len() == s.len() + 1,
        insert_by_cost_rank(s, g)[0] == g || (s.len() > 0 && insert_by_cost_rank(s, g)[0] == s[0]),
    decreases s.len(),
{
    let r = insert_by_cost_rank(s, g);
    if s.len() == 0 {
    } else if g.cost_rank < s[0].cost_rank || (g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name)) {
        assert(r == seq![g] + s);
        assert forall|i: int| 0 <= i < r.len() - 1 implies #[trigger] r[i].cost_rank <= r[i + 1].cost_rank by {
            if i > 0 {
                assert(r[i] == s[i - 1]);
                assert(r[i + 1] == s[i]);
            }
        }
    } else {
        let t = s.drop_first();
        assert forall|i: int| 0 <= i < t.len() - 1 implies #[trigger] t[i].cost_rank <= t[i + 1].cost_rank by {
            assert(t[i] == s[i + 1]);
            assert(t[i + 1] == s[i + 2]);
        }
        plan_runs_cheaper_gates_first_insert(t, g);
        let u = insert_by_cost_rank(t, g);
        assert(r == seq![s[0]] + u);
        if t.len() > 0 {
            assert(t[0] == s[1]);
        }
        assert forall|i: int| 0 <= i < r.len() - 1 implies #[trigger] r[i].cost_rank <= r[i + 1].cost_rank by {
            if i > 0 {
                assert(r[i] == u[i - 1]);
                assert(r[i + 1] == u[i]);
            } else {
                assert(r[1] == u[0]);
            }
        }
    }
}

proof fn plan_runs_cheaper_gates_first_plan_is_sorted(gates: Seq<Gate>, kind: Seq<u8>)
    ensures (forall|i: int| 0 <= i < spec_plan(gates, kind).len() - 1 ==> #[trigger] spec_plan(gates, kind)[i].cost_rank <= spec_plan(gates, kind)[i + 1].cost_rank),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_runs_cheaper_gates_first_plan_is_sorted(gates.drop_last(), kind);
        if names_kind(gates.last().kinds, kind) {
            plan_runs_cheaper_gates_first_insert(spec_plan(gates.drop_last(), kind), gates.last());
        }
    }
}

} // verus!
