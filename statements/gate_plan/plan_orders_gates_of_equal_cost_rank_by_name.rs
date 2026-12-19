// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0007-excerpt.md, "the order of two gates with the same `cost_rank` (by name is the expected default)"
// pdd-claim: In the plan, of two neighbouring gates with the same cost rank, the first has a name that comes no later in byte order than the name of the second (depends on the open choice: a tie in cost rank runs in the byte order of the names).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_orders_gates_of_equal_cost_rank_by_name(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>) -> bool
    decreases out.len(), if out.len() > 0 { out[0].name.len() } else { 0 },
{
    if out.len() < 2 {
        true
    } else {
        let a = out[0];
        let b = out[1];
        let pair_in_order = if a.cost_rank != b.cost_rank {
            true
        } else if a.name.len() == 0 {
            true
        } else if b.name.len() == 0 {
            false
        } else if a.name[0] != b.name[0] {
            a.name[0] < b.name[0]
        } else {
            plan_orders_gates_of_equal_cost_rank_by_name(
                gates,
                kind,
                seq![Gate { name: a.name.drop_first(), ..a }, Gate { name: b.name.drop_first(), ..b }],
            )
        };
        pair_in_order && plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, out.drop_first())
    }
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, spec_plan(gates, kind)),
{
    plan_orders_gates_of_equal_cost_rank_by_name_plan_is_sorted(gates, kind);
    plan_orders_gates_of_equal_cost_rank_by_name_from_sorted(gates, kind, spec_plan(gates, kind));
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_asymmetric(a: Seq<u8>, b: Seq<u8>)
    requires name_before(a, b),
    ensures !name_before(b, a),
    decreases a.len(),
{
    if a.len() > 0 && b.len() > 0 && a[0] == b[0] {
        plan_orders_gates_of_equal_cost_rank_by_name_asymmetric(a.drop_first(), b.drop_first());
    }
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_pair(gates: Seq<Gate>, kind: Seq<u8>, a: Gate, b: Gate)
    ensures
        plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, seq![a, b]) == (a.cost_rank != b.cost_rank
            || !name_before(b.name, a.name)),
    decreases a.name.len(),
{
    let s = seq![a, b];
    assert(s[0] == a);
    assert(s[1] == b);
    assert(s.drop_first() =~= seq![b]);
    assert(plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, seq![b]));
    if a.cost_rank == b.cost_rank && a.name.len() > 0 && b.name.len() > 0 && a.name[0] == b.name[0] {
        let a2 = Gate { name: a.name.drop_first(), ..a };
        let b2 = Gate { name: b.name.drop_first(), ..b };
        plan_orders_gates_of_equal_cost_rank_by_name_pair(gates, kind, a2, b2);
        assert(name_before(b.name, a.name) == name_before(b2.name, a2.name));
        assert(plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, s) == plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, seq![a2, b2]));
    } else if a.cost_rank == b.cost_rank && a.name.len() > 0 && b.name.len() > 0 {
        assert(name_before(b.name, a.name) == (b.name[0] < a.name[0]));
    } else if a.cost_rank == b.cost_rank && a.name.len() == 0 {
        assert(!name_before(b.name, a.name));
    } else if a.cost_rank == b.cost_rank {
        assert(name_before(b.name, a.name));
    }
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_from_sorted(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        forall|i: int|
            0 <= i < out.len() - 1 ==> #[trigger] out[i].cost_rank < out[i + 1].cost_rank || (out[i].cost_rank
                == out[i + 1].cost_rank && !name_before(out[i + 1].name, out[i].name)),
    ensures plan_orders_gates_of_equal_cost_rank_by_name(gates, kind, out),
    decreases out.len(),
{
    if out.len() >= 2 {
        let t = out.drop_first();
        assert forall|i: int| 0 <= i < t.len() - 1 implies #[trigger] t[i].cost_rank < t[i + 1].cost_rank || (
        t[i].cost_rank == t[i + 1].cost_rank && !name_before(t[i + 1].name, t[i].name)) by {
            assert(t[i] == out[i + 1]);
            assert(t[i + 1] == out[i + 2]);
        }
        plan_orders_gates_of_equal_cost_rank_by_name_from_sorted(gates, kind, t);
        plan_orders_gates_of_equal_cost_rank_by_name_pair(gates, kind, out[0], out[1]);
        assert(out[0].cost_rank < out[1].cost_rank || (out[0].cost_rank == out[1].cost_rank && !name_before(
            out[1].name,
            out[0].name,
        )));
        let s = seq![out[0], out[1]];
        assert(s[0] == out[0]);
        assert(s[1] == out[1]);
        assert(s.drop_first() =~= seq![out[1]]);
    }
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_insert(s: Seq<Gate>, g: Gate)
    requires
        forall|i: int|
            0 <= i < s.len() - 1 ==> #[trigger] s[i].cost_rank < s[i + 1].cost_rank || (s[i].cost_rank == s[i
                + 1].cost_rank && !name_before(s[i + 1].name, s[i].name)),
    ensures
        forall|i: int|
            0 <= i < insert_by_cost_rank(s, g).len() - 1 ==> #[trigger] insert_by_cost_rank(s, g)[i].cost_rank
                < insert_by_cost_rank(s, g)[i + 1].cost_rank || (insert_by_cost_rank(s, g)[i].cost_rank
                == insert_by_cost_rank(s, g)[i + 1].cost_rank && !name_before(
                insert_by_cost_rank(s, g)[i + 1].name,
                insert_by_cost_rank(s, g)[i].name,
            )),
        insert_by_cost_rank(s, g).len() == s.len() + 1,
        insert_by_cost_rank(s, g)[0] == g || (s.len() > 0 && insert_by_cost_rank(s, g)[0] == s[0]),
    decreases s.len(),
{
    let r = insert_by_cost_rank(s, g);
    if s.len() == 0 {
    } else if g.cost_rank < s[0].cost_rank || (g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name)) {
        assert(r == seq![g] + s);
        if g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name) {
            plan_orders_gates_of_equal_cost_rank_by_name_asymmetric(g.name, s[0].name);
        }
        assert forall|i: int| 0 <= i < r.len() - 1 implies #[trigger] r[i].cost_rank < r[i + 1].cost_rank || (
        r[i].cost_rank == r[i + 1].cost_rank && !name_before(r[i + 1].name, r[i].name)) by {
            if i > 0 {
                assert(r[i] == s[i - 1]);
                assert(r[i + 1] == s[i]);
            } else {
                assert(r[0] == g);
                assert(r[1] == s[0]);
            }
        }
    } else {
        let t = s.drop_first();
        assert forall|i: int| 0 <= i < t.len() - 1 implies #[trigger] t[i].cost_rank < t[i + 1].cost_rank || (
        t[i].cost_rank == t[i + 1].cost_rank && !name_before(t[i + 1].name, t[i].name)) by {
            assert(t[i] == s[i + 1]);
            assert(t[i + 1] == s[i + 2]);
        }
        plan_orders_gates_of_equal_cost_rank_by_name_insert(t, g);
        let u = insert_by_cost_rank(t, g);
        assert(r == seq![s[0]] + u);
        if t.len() > 0 {
            assert(t[0] == s[1]);
        }
        assert forall|i: int| 0 <= i < r.len() - 1 implies #[trigger] r[i].cost_rank < r[i + 1].cost_rank || (
        r[i].cost_rank == r[i + 1].cost_rank && !name_before(r[i + 1].name, r[i].name)) by {
            if i > 0 {
                assert(r[i] == u[i - 1]);
                assert(r[i + 1] == u[i]);
            } else {
                assert(r[0] == s[0]);
                assert(r[1] == u[0]);
            }
        }
    }
}

proof fn plan_orders_gates_of_equal_cost_rank_by_name_plan_is_sorted(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        forall|i: int|
            0 <= i < spec_plan(gates, kind).len() - 1 ==> #[trigger] spec_plan(gates, kind)[i].cost_rank < spec_plan(
                gates,
                kind,
            )[i + 1].cost_rank || (spec_plan(gates, kind)[i].cost_rank == spec_plan(gates, kind)[i + 1].cost_rank
                && !name_before(spec_plan(gates, kind)[i + 1].name, spec_plan(gates, kind)[i].name)),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_orders_gates_of_equal_cost_rank_by_name_plan_is_sorted(gates.drop_last(), kind);
        if names_kind(gates.last().kinds, kind) {
            plan_orders_gates_of_equal_cost_rank_by_name_insert(spec_plan(gates.drop_last(), kind), gates.last());
        }
    }
}

} // verus!
