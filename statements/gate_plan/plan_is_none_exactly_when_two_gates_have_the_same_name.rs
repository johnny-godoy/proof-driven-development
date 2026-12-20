// pdd-status: frozen
// pdd-sha256: 53cc25ad31c0f3b7db149994cc80231e4784b43f6fa20adef95f6baef9da6d64
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`" and decisions/0007-gate-plan.md, "Gate names are unique across all kinds: Yes. Names are unique across all gate files." and "the core also gives no plan for any kind when two gate files share a name"
// pdd-claim: There is no plan exactly when two gates of the input have the same name, whatever their kinds (decision 0007: names are unique across all gate files, and the core rejects a repeat for every kind).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_is_none_exactly_when_two_gates_have_the_same_name(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
) -> bool
    decreases gates.len(),
{
    if gates.len() < 2 {
        out is Some
    } else if gates[0].name == gates[1].name {
        out is None
    } else if out is None {
        plan_is_none_exactly_when_two_gates_have_the_same_name(gates.remove(1), kind, out)
            || plan_is_none_exactly_when_two_gates_have_the_same_name(gates.drop_first(), kind, out)
    } else {
        plan_is_none_exactly_when_two_gates_have_the_same_name(gates.remove(1), kind, out)
            && plan_is_none_exactly_when_two_gates_have_the_same_name(gates.drop_first(), kind, out)
    }
}

proof fn plan_is_none_exactly_when_two_gates_have_the_same_name_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_is_none_exactly_when_two_gates_have_the_same_name(gates, kind, spec_plan(gates, kind)),
{
    plan_is_none_exactly_when_two_gates_have_the_same_name_plan(gates, kind);
    plan_is_none_exactly_when_two_gates_have_the_same_name_by_shape(gates, kind, spec_plan(gates, kind));
}

// Dropping the last gate keeps a repeated name or loses it, never makes one.
proof fn plan_is_none_exactly_when_two_gates_have_the_same_name_drop_last(gates: Seq<Gate>)
    ensures gates.len() > 0 && two_gates_share_a_name(gates.drop_last()) ==> two_gates_share_a_name(gates),
    decreases gates.len(),
{
    if gates.len() >= 3 {
        let d = gates.drop_last();
        assert(d[0] == gates[0]);
        assert(d[1] == gates[1]);
        assert(d.drop_first() =~= gates.drop_first().drop_last());
        assert(d.remove(1) =~= gates.remove(1).drop_last());
        plan_is_none_exactly_when_two_gates_have_the_same_name_drop_last(gates.drop_first());
        plan_is_none_exactly_when_two_gates_have_the_same_name_drop_last(gates.remove(1));
    }
}

// The plan is none exactly when the input repeats a name.
proof fn plan_is_none_exactly_when_two_gates_have_the_same_name_plan(gates: Seq<Gate>, kind: Seq<u8>)
    ensures (spec_plan(gates, kind) is None) == two_gates_share_a_name(gates),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_is_none_exactly_when_two_gates_have_the_same_name_plan(gates.drop_last(), kind);
        plan_is_none_exactly_when_two_gates_have_the_same_name_drop_last(gates);
    }
}

// The statement holds of `out` exactly when `out` is none just when the input repeats a name.
proof fn plan_is_none_exactly_when_two_gates_have_the_same_name_by_shape(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
)
    ensures
        plan_is_none_exactly_when_two_gates_have_the_same_name(gates, kind, out) == ((out is None)
            == two_gates_share_a_name(gates)),
    decreases gates.len(),
{
    if gates.len() >= 2 && gates[0].name != gates[1].name {
        plan_is_none_exactly_when_two_gates_have_the_same_name_by_shape(gates.remove(1), kind, out);
        plan_is_none_exactly_when_two_gates_have_the_same_name_by_shape(gates.drop_first(), kind, out);
    }
}

} // verus!
