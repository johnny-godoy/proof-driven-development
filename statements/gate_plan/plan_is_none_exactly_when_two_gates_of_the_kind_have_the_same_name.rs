// pdd-status: provisional
// pdd-sha256: 55c51a58a36db6ac642c69700e5d38faa5343819b46505dab75e23ff19c7e7ff
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`"
// pdd-claim: There is no plan exactly when two gates of the input whose kinds name the kind have the same name (depends on the open choice: two gate files of the kind with one name stop the driver, as a gate file that fails its schema does).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
) -> bool
    decreases
        gates.len(),
        if gates.len() > 0 { gates[0].kinds.len() } else { 0 },
        if gates.len() > 1 { gates[1].kinds.len() } else { 0 },
{
    if gates.len() < 2 {
        out is Some
    } else if gates[0].kinds.len() == 0 {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates.drop_first(), kind, out)
    } else if gates[0].kinds[0] != kind {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(
            gates.update(0, Gate { kinds: gates[0].kinds.drop_first(), ..gates[0] }),
            kind,
            out,
        )
    } else if gates[1].name == gates[0].name && gates[1].kinds.len() > 0 && gates[1].kinds[0] == kind {
        out is None
    } else if gates[1].name == gates[0].name && gates[1].kinds.len() > 0 {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(
            gates.update(1, Gate { kinds: gates[1].kinds.drop_first(), ..gates[1] }),
            kind,
            out,
        )
    } else if out is None {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates.remove(1), kind, out)
            || plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates.drop_first(), kind, out)
    } else {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates.remove(1), kind, out)
            && plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates.drop_first(), kind, out)
    }
}

proof fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates, kind, spec_plan(gates, kind)),
{
    plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_plan(gates, kind);
    plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(gates, kind, spec_plan(gates, kind));
}

// Dropping the last gate keeps a repeated name or loses it, never makes one.
proof fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_drop_last(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        gates.len() > 0 && two_gates_of_the_kind_share_a_name(gates.drop_last(), kind)
            ==> two_gates_of_the_kind_share_a_name(gates, kind),
    decreases gates.len(),
{
    if gates.len() >= 3 {
        let d = gates.drop_last();
        assert(d[0] == gates[0]);
        assert(d[1] == gates[1]);
        assert(d.drop_first() =~= gates.drop_first().drop_last());
        assert(d.remove(1) =~= gates.remove(1).drop_last());
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_drop_last(gates.drop_first(), kind);
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_drop_last(gates.remove(1), kind);
    }
}

// The plan is none exactly when the input repeats a name of the kind.
proof fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_plan(gates: Seq<Gate>, kind: Seq<u8>)
    ensures (spec_plan(gates, kind) is None) == two_gates_of_the_kind_share_a_name(gates, kind),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_plan(gates.drop_last(), kind);
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_drop_last(gates, kind);
    }
}

// Two inputs with the same names and the same answer to "names the kind" at each place repeat a name alike.
proof fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_alike(
    s: Seq<Gate>,
    t: Seq<Gate>,
    kind: Seq<u8>,
)
    requires
        s.len() == t.len(),
        forall|i: int|
            0 <= i < s.len() ==> #[trigger] s[i].name == t[i].name && names_kind(s[i].kinds, kind) == names_kind(
                t[i].kinds,
                kind,
            ),
    ensures two_gates_of_the_kind_share_a_name(s, kind) == two_gates_of_the_kind_share_a_name(t, kind),
    decreases s.len(),
{
    if s.len() >= 2 {
        assert(s[0].name == t[0].name && names_kind(s[0].kinds, kind) == names_kind(t[0].kinds, kind));
        assert(s[1].name == t[1].name && names_kind(s[1].kinds, kind) == names_kind(t[1].kinds, kind));
        let s1 = s.drop_first();
        let t1 = t.drop_first();
        assert forall|i: int| 0 <= i < s1.len() implies #[trigger] s1[i].name == t1[i].name && names_kind(
            s1[i].kinds,
            kind,
        ) == names_kind(t1[i].kinds, kind) by {
            assert(s1[i] == s[i + 1]);
            assert(t1[i] == t[i + 1]);
            assert(s[i + 1].name == t[i + 1].name);
        }
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_alike(s1, t1, kind);
        let s2 = s.remove(1);
        let t2 = t.remove(1);
        assert forall|i: int| 0 <= i < s2.len() implies #[trigger] s2[i].name == t2[i].name && names_kind(
            s2[i].kinds,
            kind,
        ) == names_kind(t2[i].kinds, kind) by {
            if i == 0 {
                assert(s2[0] == s[0]);
                assert(t2[0] == t[0]);
            } else {
                assert(s2[i] == s[i + 1]);
                assert(t2[i] == t[i + 1]);
                assert(s[i + 1].name == t[i + 1].name);
            }
        }
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_alike(s2, t2, kind);
    }
}

// The statement holds of `out` exactly when `out` is none just when the input repeats a name of the kind.
proof fn plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    out: Option<Seq<Gate>>,
)
    ensures
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates, kind, out) == ((out is None)
            == two_gates_of_the_kind_share_a_name(gates, kind)),
    decreases
        gates.len(),
        if gates.len() > 0 { gates[0].kinds.len() } else { 0 },
        if gates.len() > 1 { gates[1].kinds.len() } else { 0 },
{
    if gates.len() < 2 {
    } else if gates[0].kinds.len() == 0 {
        assert(!names_kind(gates[0].kinds, kind));
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(gates.drop_first(), kind, out);
    } else if gates[0].kinds[0] != kind {
        let h = Gate { kinds: gates[0].kinds.drop_first(), ..gates[0] };
        let g2 = gates.update(0, h);
        assert(names_kind(h.kinds, kind) == names_kind(gates[0].kinds, kind));
        assert forall|i: int| 0 <= i < g2.len() implies #[trigger] g2[i].name == gates[i].name && names_kind(
            g2[i].kinds,
            kind,
        ) == names_kind(gates[i].kinds, kind) by {
            if i == 0 {
                assert(g2[0] == h);
            } else {
                assert(g2[i] == gates[i]);
            }
        }
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_alike(g2, gates, kind);
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(g2, kind, out);
    } else {
        assert(names_kind(gates[0].kinds, kind));
        if gates[1].name == gates[0].name && gates[1].kinds.len() > 0 && gates[1].kinds[0] == kind {
            assert(names_kind(gates[1].kinds, kind));
        } else if gates[1].name == gates[0].name && gates[1].kinds.len() > 0 {
            let h = Gate { kinds: gates[1].kinds.drop_first(), ..gates[1] };
            let g2 = gates.update(1, h);
            assert(names_kind(h.kinds, kind) == names_kind(gates[1].kinds, kind));
            assert forall|i: int| 0 <= i < g2.len() implies #[trigger] g2[i].name == gates[i].name && names_kind(
                g2[i].kinds,
                kind,
            ) == names_kind(gates[i].kinds, kind) by {
                if i == 1 {
                    assert(g2[1] == h);
                } else {
                    assert(g2[i] == gates[i]);
                }
            }
            plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_alike(g2, gates, kind);
            plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(g2, kind, out);
        } else {
            if gates[1].kinds.len() == 0 {
                assert(!names_kind(gates[1].kinds, kind));
            }
            plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(gates.remove(1), kind, out);
            plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name_by_shape(gates.drop_first(), kind, out);
        }
    }
}

} // verus!
