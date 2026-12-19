//! Whole-function facts of unit 3, which the mutant judge cannot evaluate at one input (proposal 0007).
//!
//! The statements determine the spec: an output that meets every statement about a function equals the spec's output.
//! So an implementation that meets the statements equals the spec, and a code mutant that still verifies is
//! equivalent.
use vstd::prelude::*;
use crate::gate_plan::spec::*;
use crate::statements::*;
use vstd::set_lib::*;

verus! {

// ---------------------------------------------------------------- The retry budget

pub proof fn retry_budget_statements_determine_spec(budgets: Seq<RetryBudget>, kind: Seq<u8>, out: Option<u32>)
    requires
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind(budgets, kind, out),
        retry_budget_is_none_for_a_kind_that_no_line_names(budgets, kind, out),
    ensures
        out == spec_retry_budget(budgets, kind),
    decreases budgets.len(),
{
    if budgets.len() > 0 && budgets[0].kind != kind {
        retry_budget_statements_determine_spec(budgets.drop_first(), kind, out);
    }
}

// ---------------------------------------------------------------- The broken gate

pub proof fn gate_broken_statements_determine_spec(gate: Gate, control_results: Seq<GateResult>, out: bool)
    requires
        gate_is_broken_unless_every_negative_control_failed_it(gate, control_results, out),
        gate_is_not_broken_when_every_negative_control_failed_it(gate, control_results, out),
    ensures
        out == spec_gate_broken(gate, control_results),
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail && control_results.len() > 1 {
        gate_broken_statements_determine_spec(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
            out,
        );
    }
}

// ---------------------------------------------------------------- The verdict

pub proof fn verdict_statements_determine_spec(plan: Seq<Gate>, runs: Seq<GateRun>, out: Verdict)
    requires
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan, runs, out),
        verdict_fails_when_a_gate_of_the_plan_did_not_pass_or_is_broken(plan, runs, out),
    ensures
        out == spec_verdict(plan, runs),
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 || runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
    } else if runs[0].control_results.len() == 1 {
        verdict_statements_determine_spec(plan.drop_first(), runs.drop_first(), out);
    } else {
        let g = Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] };
        let r = GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] };
        let plan2 = plan.update(0, g);
        let runs2 = runs.update(0, r);
        verdict_statements_determine_spec(plan2, runs2, out);
        assert(plan2[0] == g && runs2[0] == r);
        assert(plan2.drop_first() =~= plan.drop_first());
        assert(runs2.drop_first() =~= runs.drop_first());
        assert(spec_gate_broken(g, r.control_results) == spec_gate_broken(plan[0], runs[0].control_results));
    }
}

// ---------------------------------------------------------------- The plan

/// No two gates that name the kind have the same name. It follows when `two_gates_of_the_kind_share_a_name` is false.
spec fn gates_of_the_kind_have_distinct_names(gates: Seq<Gate>, kind: Seq<u8>) -> bool {
    forall|i: int, j: int| 0 <= i < j < gates.len() && names_kind(gates[i].kinds, kind)
        && names_kind(gates[j].kinds, kind) ==> gates[i].name != gates[j].name
}

/// The strict order of the plan: a lower cost rank, or the same cost rank and a name that comes first.
spec fn runs_before(a: Gate, b: Gate) -> bool {
    a.cost_rank < b.cost_rank || (a.cost_rank == b.cost_rank && name_before(a.name, b.name))
}

/// Each gate has a lower cost rank than the next, or the same cost rank and a name that does not come after.
spec fn each_neighbour_is_in_order_or_tied(s: Seq<Gate>) -> bool {
    forall|i: int|
        0 <= i < s.len() - 1 ==> #[trigger] s[i].cost_rank < s[i + 1].cost_rank || (s[i].cost_rank
            == s[i + 1].cost_rank && !name_before(s[i + 1].name, s[i].name))
}

/// Every gate runs strictly before every later gate.
spec fn strictly_in_plan_order(s: Seq<Gate>) -> bool {
    forall|i: int, j: int| 0 <= i < j < s.len() ==> runs_before(#[trigger] s[i], #[trigger] s[j])
}

/// The plan as `spec_plan` builds it when no two gates of the kind share a name.
spec fn plan_of_the_kind(gates: Seq<Gate>, kind: Seq<u8>) -> Seq<Gate>
    decreases gates.len(),
{
    if gates.len() == 0 {
        Seq::empty()
    } else if names_kind(gates.last().kinds, kind) {
        insert_by_cost_rank(plan_of_the_kind(gates.drop_last(), kind), gates.last())
    } else {
        plan_of_the_kind(gates.drop_last(), kind)
    }
}

/// The set of the gates whose kinds name the kind.
spec fn gates_that_name_the_kind(gates: Seq<Gate>, kind: Seq<u8>) -> Set<Gate>
    decreases gates.len(),
{
    if gates.len() == 0 {
        Set::empty()
    } else if names_kind(gates.last().kinds, kind) {
        gates_that_name_the_kind(gates.drop_last(), kind).insert(gates.last())
    } else {
        gates_that_name_the_kind(gates.drop_last(), kind)
    }
}

/// The number of places in the input of gates whose kinds name the kind.
spec fn number_of_gates_that_name_the_kind(gates: Seq<Gate>, kind: Seq<u8>) -> nat
    decreases gates.len(),
{
    if gates.len() == 0 {
        0
    } else if names_kind(gates.last().kinds, kind) {
        number_of_gates_that_name_the_kind(gates.drop_last(), kind) + 1
    } else {
        number_of_gates_that_name_the_kind(gates.drop_last(), kind)
    }
}

// ---- The order of names and of the plan

proof fn no_name_comes_before_itself(a: Seq<u8>)
    ensures
        !name_before(a, a),
    decreases a.len(),
{
    if a.len() > 0 {
        no_name_comes_before_itself(a.drop_first());
    }
}

proof fn name_order_is_asymmetric(a: Seq<u8>, b: Seq<u8>)
    requires
        name_before(a, b),
    ensures
        !name_before(b, a),
    decreases a.len(),
{
    if a.len() > 0 && b.len() > 0 && a[0] == b[0] {
        name_order_is_asymmetric(a.drop_first(), b.drop_first());
    }
}

proof fn name_order_is_transitive(a: Seq<u8>, b: Seq<u8>, c: Seq<u8>)
    requires
        name_before(a, b),
        name_before(b, c),
    ensures
        name_before(a, c),
    decreases a.len(),
{
    if a.len() > 0 && b.len() > 0 && c.len() > 0 && a[0] == b[0] && b[0] == c[0] {
        name_order_is_transitive(a.drop_first(), b.drop_first(), c.drop_first());
    }
}

proof fn distinct_names_are_ordered_one_way_or_the_other(a: Seq<u8>, b: Seq<u8>)
    requires
        a != b,
    ensures
        name_before(a, b) || name_before(b, a),
    decreases a.len(),
{
    if a.len() == 0 && b.len() == 0 {
        assert(a =~= b);
    } else if a.len() > 0 && b.len() > 0 && a[0] == b[0] {
        if a.drop_first() == b.drop_first() {
            assert(a.len() == a.drop_first().len() + 1 && b.len() == b.drop_first().len() + 1);
            assert forall|i: int| 0 <= i < a.len() implies a[i] == b[i] by {
                if i > 0 {
                    assert(a[i] == a.drop_first()[i - 1]);
                    assert(b[i] == b.drop_first()[i - 1]);
                }
            }
            assert(a =~= b);
        }
        distinct_names_are_ordered_one_way_or_the_other(a.drop_first(), b.drop_first());
    }
}

proof fn no_gate_runs_before_itself(a: Gate)
    ensures
        !runs_before(a, a),
{
    no_name_comes_before_itself(a.name);
}

proof fn plan_order_is_asymmetric(a: Gate, b: Gate)
    requires
        runs_before(a, b),
    ensures
        !runs_before(b, a),
{
    if a.cost_rank == b.cost_rank {
        name_order_is_asymmetric(a.name, b.name);
    }
}

proof fn plan_order_is_transitive(a: Gate, b: Gate, c: Gate)
    requires
        runs_before(a, b),
        runs_before(b, c),
    ensures
        runs_before(a, c),
{
    if a.cost_rank == b.cost_rank && b.cost_rank == c.cost_rank {
        name_order_is_transitive(a.name, b.name, c.name);
    }
}

proof fn a_chain_of_neighbours_in_plan_order_puts_the_first_before_the_last(s: Seq<Gate>, i: int, j: int)
    requires
        forall|k: int| 0 <= k < s.len() - 1 ==> runs_before(#[trigger] s[k], s[k + 1]),
        0 <= i < j < s.len(),
    ensures
        runs_before(s[i], s[j]),
    decreases j - i,
{
    if j > i + 1 {
        a_chain_of_neighbours_in_plan_order_puts_the_first_before_the_last(s, i, j - 1);
        assert(runs_before(s[j - 1], s[j]));
        plan_order_is_transitive(s[i], s[j - 1], s[j]);
    }
}

proof fn neighbours_in_plan_order_give_a_strict_order(s: Seq<Gate>)
    requires
        forall|k: int| 0 <= k < s.len() - 1 ==> runs_before(#[trigger] s[k], s[k + 1]),
    ensures
        strictly_in_plan_order(s),
{
    assert forall|i: int, j: int| 0 <= i < j < s.len() implies runs_before(#[trigger] s[i], #[trigger] s[j]) by {
        a_chain_of_neighbours_in_plan_order_puts_the_first_before_the_last(s, i, j);
    }
}

proof fn sorted_sequences_with_the_same_gates_are_equal(s: Seq<Gate>, t: Seq<Gate>)
    requires
        strictly_in_plan_order(s),
        strictly_in_plan_order(t),
        s.len() == t.len(),
        forall|x: Gate| s.contains(x) <==> t.contains(x),
    ensures
        s == t,
    decreases s.len(),
{
    if s.len() > 0 {
        assert(s[0] == s[0]);
        assert(s.contains(s[0]));
        let j = choose|j: int| 0 <= j < t.len() && t[j] == s[0];
        assert(t[0] == t[0]);
        assert(t.contains(t[0]));
        let i = choose|i: int| 0 <= i < s.len() && s[i] == t[0];
        if i > 0 && j > 0 {
            assert(runs_before(s[0], s[i]));
            assert(runs_before(t[0], t[j]));
            plan_order_is_asymmetric(s[0], t[0]);
        }
        assert(s[0] == t[0]);
        let s2 = s.drop_first();
        let t2 = t.drop_first();
        assert forall|a: int, b: int| 0 <= a < b < s2.len() implies runs_before(#[trigger] s2[a], #[trigger] s2[b]) by {
            assert(s2[a] == s[a + 1]);
            assert(s2[b] == s[b + 1]);
        }
        assert forall|a: int, b: int| 0 <= a < b < t2.len() implies runs_before(#[trigger] t2[a], #[trigger] t2[b]) by {
            assert(t2[a] == t[a + 1]);
            assert(t2[b] == t[b + 1]);
        }
        assert forall|x: Gate| s2.contains(x) <==> t2.contains(x) by {
            no_gate_runs_before_itself(x);
            if s2.contains(x) {
                let k = choose|k: int| 0 <= k < s2.len() && s2[k] == x;
                assert(s[k + 1] == x);
                assert(runs_before(s[0], s[k + 1]));
                assert(t.contains(x));
                let m = choose|m: int| 0 <= m < t.len() && t[m] == x;
                assert(m != 0);
                assert(t2[m - 1] == x);
            }
            if t2.contains(x) {
                let k = choose|k: int| 0 <= k < t2.len() && t2[k] == x;
                assert(t[k + 1] == x);
                assert(runs_before(t[0], t[k + 1]));
                assert(s.contains(x));
                let m = choose|m: int| 0 <= m < s.len() && s[m] == x;
                assert(m != 0);
                assert(s2[m - 1] == x);
            }
        }
        sorted_sequences_with_the_same_gates_are_equal(s2, t2);
        assert forall|k: int| 0 <= k < s.len() implies s[k] == t[k] by {
            if k > 0 {
                assert(s[k] == s2[k - 1]);
                assert(t[k] == t2[k - 1]);
            }
        }
        assert(s =~= t);
    }
}

// ---- Counting the gates of the kind

proof fn gates_of_the_kind_are_counted_once_under_distinct_names(gates: Seq<Gate>, kind: Seq<u8>)
    requires
        gates_of_the_kind_have_distinct_names(gates, kind),
    ensures
        gates_that_name_the_kind(gates, kind).len() == number_of_gates_that_name_the_kind(gates, kind),
        forall|x: Gate|
            #[trigger] gates_that_name_the_kind(gates, kind).contains(x) ==> exists|i: int|
                0 <= i < gates.len() && gates[i] == x && names_kind(x.kinds, kind),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let n = gates.len() - 1;
        let d = gates.drop_last();
        assert forall|i: int, j: int|
            0 <= i < j < d.len() && names_kind(d[i].kinds, kind) && names_kind(
                d[j].kinds,
                kind,
            ) implies d[i].name != d[j].name by {
            assert(d[i] == gates[i]);
            assert(d[j] == gates[j]);
        }
        gates_of_the_kind_are_counted_once_under_distinct_names(d, kind);
        let k = gates_that_name_the_kind(d, kind);
        if names_kind(gates.last().kinds, kind) {
            if k.contains(gates.last()) {
                let i = choose|i: int| 0 <= i < d.len() && d[i] == gates.last() && names_kind(gates.last().kinds, kind);
                assert(gates[i] == d[i]);
                assert(gates[i].name != gates[n].name);
            }
        }
        assert forall|x: Gate| #[trigger] gates_that_name_the_kind(gates, kind).contains(x) implies exists|i: int|
            0 <= i < gates.len() && gates[i] == x && names_kind(x.kinds, kind) by {
            if k.contains(x) {
                let i = choose|i: int| 0 <= i < d.len() && d[i] == x && names_kind(x.kinds, kind);
                assert(gates[i] == d[i]);
            } else {
                assert(gates[n] == x);
            }
        }
    }
}

proof fn a_sequence_with_one_place_per_gate_of_the_kind_that_holds_them_all_holds_only_them(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    s: Seq<Gate>,
)
    requires
        gates_of_the_kind_have_distinct_names(gates, kind),
        s.len() == number_of_gates_that_name_the_kind(gates, kind),
        forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> s.contains(#[trigger] gates[i]),
    ensures
        s.no_duplicates(),
        forall|x: Gate| s.contains(x) <==> #[trigger] gates_that_name_the_kind(gates, kind).contains(x),
{
    gates_of_the_kind_are_counted_once_under_distinct_names(gates, kind);
    let k = gates_that_name_the_kind(gates, kind);
    let st = s.to_set();
    assert forall|x: Gate| k.contains(x) implies st.contains(x) by {
        let i = choose|i: int| 0 <= i < gates.len() && gates[i] == x && names_kind(x.kinds, kind);
        assert(s.contains(gates[i]));
    }
    assert(k.subset_of(st));
    s.lemma_cardinality_of_set();
    lemma_len_subset(k, st);
    assert(st.len() == s.len());
    assert forall|x: Gate| s.contains(x) implies k.contains(x) by {
        assert(st.contains(x));
        if !k.contains(x) {
            assert(k.subset_of(st.remove(x)));
            lemma_len_subset(k, st.remove(x));
        }
    }
    if !s.no_duplicates() {
        let (i, j) = choose|i: int, j: int| 0 <= i < s.len() && 0 <= j < s.len() && i != j && s[i] == s[j];
        let r = s.remove(j);
        assert forall|x: Gate| st.contains(x) implies r.to_set().contains(x) by {
            assert(s.contains(x));
            let m = choose|m: int| 0 <= m < s.len() && s[m] == x;
            let m2 = if m == j { i } else { m };
            assert(s[m2] == x);
            if m2 < j {
                assert(r[m2] == x);
            } else {
                assert(r[m2 - 1] == x);
            }
        }
        assert(st.subset_of(r.to_set()));
        r.lemma_cardinality_of_set();
        lemma_len_subset(st, r.to_set());
    }
}


// ---- What the statements give for any plan

proof fn length_statement_gives_one_place_per_gate_of_the_kind(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, Some(out)),
    ensures
        out.len() == number_of_gates_that_name_the_kind(gates, kind),
    decreases gates.len(), if gates.len() > 0 { gates.last().kinds.len() } else { 0 },
{
    if gates.len() == 0 {
    } else if gates.last().kinds.len() == 0 {
        assert(!names_kind(gates.last().kinds, kind));
        length_statement_gives_one_place_per_gate_of_the_kind(gates.drop_last(), kind, out);
    } else if gates.last().kinds[0] == kind {
        assert(names_kind(gates.last().kinds, kind));
        length_statement_gives_one_place_per_gate_of_the_kind(gates.drop_last(), kind, out.drop_last());
    } else {
        let g = gates.last();
        let h = Gate { kinds: g.kinds.drop_first(), ..g };
        let g2 = gates.update(gates.len() - 1, h);
        assert(g2.drop_last() =~= gates.drop_last());
        assert(g2.last() == h);
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
        length_statement_gives_one_place_per_gate_of_the_kind(g2, kind, out);
    }
}

proof fn holds_statement_for_one_gate_means_the_output_contains_it(g: Gate, kind: Seq<u8>, out: Seq<Gate>)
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
        holds_statement_for_one_gate_means_the_output_contains_it(g, kind, t);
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
        holds_statement_for_one_gate_means_the_output_contains_it(h, kind, out);
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
    }
}

proof fn holds_statement_gives_each_gate_of_the_kind(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        plan_holds_every_gate_that_names_the_kind(gates, kind, Some(out)),
    ensures
        forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> out.contains(#[trigger] gates[i]),
    decreases gates.len(),
{
    if gates.len() == 1 {
        assert(gates =~= seq![gates[0]]);
        holds_statement_for_one_gate_means_the_output_contains_it(gates[0], kind, out);
    } else if gates.len() > 1 {
        holds_statement_for_one_gate_means_the_output_contains_it(gates[0], kind, out);
        let t = gates.drop_first();
        holds_statement_gives_each_gate_of_the_kind(t, kind, out);
        assert forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) implies out.contains(
            #[trigger] gates[i],
        ) by {
            if i > 0 {
                assert(gates[i] == t[i - 1]);
            }
        }
    }
}

proof fn order_statement_for_two_gates_means_they_are_in_order_or_tied(gates: Seq<Gate>, kind: Seq<u8>, a: Gate, b: Gate)
    ensures
        plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(seq![a, b])) == (a.cost_rank < b.cost_rank
            || (a.cost_rank == b.cost_rank && !name_before(b.name, a.name))),
    decreases a.name.len(),
{
    let s = seq![a, b];
    assert(s[0] == a);
    assert(s[1] == b);
    assert(s.drop_first() =~= seq![b]);
    assert(plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(seq![b])));
    if a.cost_rank == b.cost_rank && a.name.len() > 0 && b.name.len() > 0 && a.name[0] == b.name[0] {
        let a2 = Gate { name: a.name.drop_first(), ..a };
        let b2 = Gate { name: b.name.drop_first(), ..b };
        order_statement_for_two_gates_means_they_are_in_order_or_tied(gates, kind, a2, b2);
        assert(name_before(b.name, a.name) == name_before(b2.name, a2.name));
        assert(plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(s))
            == plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(seq![a2, b2])));
    } else if a.cost_rank == b.cost_rank && a.name.len() > 0 && b.name.len() > 0 {
        assert(name_before(b.name, a.name) == (b.name[0] < a.name[0]));
    } else if a.cost_rank == b.cost_rank && a.name.len() == 0 {
        assert(!name_before(b.name, a.name));
    } else if a.cost_rank == b.cost_rank {
        assert(name_before(b.name, a.name));
    }
}

proof fn order_statement_puts_each_neighbour_in_order_or_tied(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(out)),
    ensures
        each_neighbour_is_in_order_or_tied(out),
    decreases out.len(),
{
    if out.len() >= 2 {
        let t = out.drop_first();
        order_statement_puts_each_neighbour_in_order_or_tied(gates, kind, t);
        order_statement_for_two_gates_means_they_are_in_order_or_tied(gates, kind, out[0], out[1]);
        let s = seq![out[0], out[1]];
        assert(s[0] == out[0]);
        assert(s[1] == out[1]);
        assert(s.drop_first() =~= seq![out[1]]);
        assert(plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(seq![out[1]])));
        assert forall|i: int| 0 <= i < out.len() - 1 implies #[trigger] out[i].cost_rank < out[i + 1].cost_rank || (
        out[i].cost_rank == out[i + 1].cost_rank && !name_before(out[i + 1].name, out[i].name)) by {
            if i > 0 {
                assert(out[i] == t[i - 1]);
                assert(out[i + 1] == t[i]);
            }
        }
    }
}

proof fn gates_of_the_kind_in_order_without_duplicates_are_strictly_in_order(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    s: Seq<Gate>,
)
    requires
        gates_of_the_kind_have_distinct_names(gates, kind),
        s.no_duplicates(),
        forall|x: Gate| s.contains(x) ==> #[trigger] gates_that_name_the_kind(gates, kind).contains(x),
        each_neighbour_is_in_order_or_tied(s),
    ensures
        strictly_in_plan_order(s),
{
    gates_of_the_kind_are_counted_once_under_distinct_names(gates, kind);
    assert forall|i: int| 0 <= i < s.len() - 1 implies runs_before(#[trigger] s[i], s[i + 1]) by {
        let a = s[i];
        let b = s[i + 1];
        assert(s.contains(a));
        assert(s.contains(b));
        assert(gates_that_name_the_kind(gates, kind).contains(a));
        assert(gates_that_name_the_kind(gates, kind).contains(b));
        let p = choose|p: int| 0 <= p < gates.len() && gates[p] == a && names_kind(a.kinds, kind);
        let q = choose|q: int| 0 <= q < gates.len() && gates[q] == b && names_kind(b.kinds, kind);
        assert(a != b);
        if p < q {
            assert(gates[p].name != gates[q].name);
        } else {
            assert(gates[q].name != gates[p].name);
        }
        distinct_names_are_ordered_one_way_or_the_other(a.name, b.name);
    }
    neighbours_in_plan_order_give_a_strict_order(s);
}

// ---- What the spec's plan is (copied from the proofs in the statement files)

proof fn inserting_a_gate_adds_one_place(s: Seq<Gate>, g: Gate)
    ensures
        insert_by_cost_rank(s, g).len() == s.len() + 1,
    decreases s.len(),
{
    if s.len() > 0 {
        inserting_a_gate_adds_one_place(s.drop_first(), g);
    }
}

proof fn plan_has_one_place_per_gate_of_the_kind(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        plan_of_the_kind(gates, kind).len() == number_of_gates_that_name_the_kind(gates, kind),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_has_one_place_per_gate_of_the_kind(gates.drop_last(), kind);
        inserting_a_gate_adds_one_place(plan_of_the_kind(gates.drop_last(), kind), gates.last());
    }
}

proof fn inserting_a_gate_keeps_it_and_every_other_gate(s: Seq<Gate>, g: Gate)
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
        inserting_a_gate_keeps_it_and_every_other_gate(t, g);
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

proof fn plan_contains_each_gate_that_names_the_kind(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        forall|i: int|
            0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> plan_of_the_kind(gates, kind).contains(
                #[trigger] gates[i],
            ),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let d = gates.drop_last();
        plan_contains_each_gate_that_names_the_kind(d, kind);
        let p = plan_of_the_kind(d, kind);
        if names_kind(gates.last().kinds, kind) {
            inserting_a_gate_keeps_it_and_every_other_gate(p, gates.last());
        }
        assert forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) implies plan_of_the_kind(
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

proof fn inserting_a_gate_keeps_each_neighbour_in_order_or_tied(s: Seq<Gate>, g: Gate)
    requires
        each_neighbour_is_in_order_or_tied(s),
    ensures
        each_neighbour_is_in_order_or_tied(insert_by_cost_rank(s, g)),
        insert_by_cost_rank(s, g).len() == s.len() + 1,
        insert_by_cost_rank(s, g)[0] == g || (s.len() > 0 && insert_by_cost_rank(s, g)[0] == s[0]),
    decreases s.len(),
{
    let r = insert_by_cost_rank(s, g);
    if s.len() == 0 {
    } else if g.cost_rank < s[0].cost_rank || (g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name)) {
        assert(r == seq![g] + s);
        if g.cost_rank == s[0].cost_rank && name_before(g.name, s[0].name) {
            name_order_is_asymmetric(g.name, s[0].name);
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
        inserting_a_gate_keeps_each_neighbour_in_order_or_tied(t, g);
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

proof fn plan_puts_each_neighbour_in_order_or_tied(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        each_neighbour_is_in_order_or_tied(plan_of_the_kind(gates, kind)),
    decreases gates.len(),
{
    if gates.len() > 0 {
        plan_puts_each_neighbour_in_order_or_tied(gates.drop_last(), kind);
        if names_kind(gates.last().kinds, kind) {
            inserting_a_gate_keeps_each_neighbour_in_order_or_tied(plan_of_the_kind(gates.drop_last(), kind), gates.last());
        }
    }
}


// ---- When the plan is none (copied from the proofs in the statement file of the none statement)

proof fn dropping_the_last_gate_never_makes_a_shared_name(gates: Seq<Gate>, kind: Seq<u8>)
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
        dropping_the_last_gate_never_makes_a_shared_name(gates.drop_first(), kind);
        dropping_the_last_gate_never_makes_a_shared_name(gates.remove(1), kind);
    }
}

proof fn inputs_alike_in_names_and_kind_share_a_name_alike(s: Seq<Gate>, t: Seq<Gate>, kind: Seq<u8>)
    requires
        s.len() == t.len(),
        forall|i: int|
            0 <= i < s.len() ==> #[trigger] s[i].name == t[i].name && names_kind(s[i].kinds, kind) == names_kind(
                t[i].kinds,
                kind,
            ),
    ensures
        two_gates_of_the_kind_share_a_name(s, kind) == two_gates_of_the_kind_share_a_name(t, kind),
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
        inputs_alike_in_names_and_kind_share_a_name_alike(s1, t1, kind);
        let s2 = s.remove(1);
        let t2 = t.remove(1);
        assert(s2.len() == t2.len());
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
                assert(names_kind(s[i + 1].kinds, kind) == names_kind(t[i + 1].kinds, kind));
            }
        }
        inputs_alike_in_names_and_kind_share_a_name_alike(s2, t2, kind);
    }
}

proof fn none_statement_means_none_exactly_when_two_gates_share_a_name(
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
        none_statement_means_none_exactly_when_two_gates_share_a_name(gates.drop_first(), kind, out);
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
        inputs_alike_in_names_and_kind_share_a_name_alike(g2, gates, kind);
        none_statement_means_none_exactly_when_two_gates_share_a_name(g2, kind, out);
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
            inputs_alike_in_names_and_kind_share_a_name_alike(g2, gates, kind);
            none_statement_means_none_exactly_when_two_gates_share_a_name(g2, kind, out);
        } else {
            if gates[1].kinds.len() == 0 {
                assert(!names_kind(gates[1].kinds, kind));
            }
            none_statement_means_none_exactly_when_two_gates_share_a_name(gates.remove(1), kind, out);
            none_statement_means_none_exactly_when_two_gates_share_a_name(gates.drop_first(), kind, out);
        }
    }
}

// ---- The spec's plan without a shared name

proof fn two_gates_of_the_kind_with_one_name_share_a_name(gates: Seq<Gate>, kind: Seq<u8>, i: int, j: int)
    requires
        0 <= i < j < gates.len(),
        names_kind(gates[i].kinds, kind),
        names_kind(gates[j].kinds, kind),
        gates[i].name == gates[j].name,
    ensures
        two_gates_of_the_kind_share_a_name(gates, kind),
    decreases gates.len(),
{
    let t = gates.drop_first();
    if i > 0 {
        assert(t[i - 1] == gates[i]);
        assert(t[j - 1] == gates[j]);
        two_gates_of_the_kind_with_one_name_share_a_name(t, kind, i - 1, j - 1);
        if names_kind(gates[0].kinds, kind) && !(names_kind(gates[1].kinds, kind) && gates[0].name == gates[1].name) {
            assert(two_gates_of_the_kind_share_a_name(t, kind));
        }
    } else if j > 1 {
        let r = gates.remove(1);
        assert(r[0] == gates[0]);
        assert(r[j - 1] == gates[j]);
        two_gates_of_the_kind_with_one_name_share_a_name(r, kind, 0, j - 1);
    }
}

proof fn no_shared_name_gives_distinct_names(gates: Seq<Gate>, kind: Seq<u8>)
    requires
        !two_gates_of_the_kind_share_a_name(gates, kind),
    ensures
        gates_of_the_kind_have_distinct_names(gates, kind),
{
    assert forall|i: int, j: int|
        0 <= i < j < gates.len() && names_kind(gates[i].kinds, kind) && names_kind(
            gates[j].kinds,
            kind,
        ) implies gates[i].name != gates[j].name by {
        if gates[i].name == gates[j].name {
            two_gates_of_the_kind_with_one_name_share_a_name(gates, kind, i, j);
        }
    }
}

proof fn spec_plan_is_none_exactly_when_two_gates_share_a_name_and_else_the_plan_of_the_kind(
    gates: Seq<Gate>,
    kind: Seq<u8>,
)
    ensures
        (spec_plan(gates, kind) is None) == two_gates_of_the_kind_share_a_name(gates, kind),
        !two_gates_of_the_kind_share_a_name(gates, kind) ==> spec_plan(gates, kind) == Some(
            plan_of_the_kind(gates, kind),
        ),
    decreases gates.len(),
{
    if gates.len() > 0 {
        spec_plan_is_none_exactly_when_two_gates_share_a_name_and_else_the_plan_of_the_kind(gates.drop_last(), kind);
        dropping_the_last_gate_never_makes_a_shared_name(gates, kind);
    }
}

// ---- The theorem

proof fn plan_statements_determine_the_plan_under_distinct_names(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        gates_of_the_kind_have_distinct_names(gates, kind),
        plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, Some(out)),
        plan_holds_every_gate_that_names_the_kind(gates, kind, Some(out)),
        plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(out)),
    ensures
        out == plan_of_the_kind(gates, kind),
{
    let plan = plan_of_the_kind(gates, kind);
    length_statement_gives_one_place_per_gate_of_the_kind(gates, kind, out);
    plan_has_one_place_per_gate_of_the_kind(gates, kind);
    holds_statement_gives_each_gate_of_the_kind(gates, kind, out);
    plan_contains_each_gate_that_names_the_kind(gates, kind);
    a_sequence_with_one_place_per_gate_of_the_kind_that_holds_them_all_holds_only_them(gates, kind, out);
    a_sequence_with_one_place_per_gate_of_the_kind_that_holds_them_all_holds_only_them(gates, kind, plan);
    order_statement_puts_each_neighbour_in_order_or_tied(gates, kind, out);
    plan_puts_each_neighbour_in_order_or_tied(gates, kind);
    gates_of_the_kind_in_order_without_duplicates_are_strictly_in_order(gates, kind, out);
    gates_of_the_kind_in_order_without_duplicates_are_strictly_in_order(gates, kind, plan);
    assert forall|x: Gate| out.contains(x) <==> plan.contains(x) by {
        assert(out.contains(x) <==> gates_that_name_the_kind(gates, kind).contains(x));
        assert(plan.contains(x) <==> gates_that_name_the_kind(gates, kind).contains(x));
    }
    sorted_sequences_with_the_same_gates_are_equal(out, plan);
}

pub proof fn plan_statements_determine_spec(gates: Seq<Gate>, kind: Seq<u8>, out: Option<Seq<Gate>>)
    requires
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates, kind, out),
        plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, out),
        plan_holds_every_gate_that_names_the_kind(gates, kind, out),
        plan_orders_gates_by_cost_rank_then_by_name(gates, kind, out),
    ensures
        out == spec_plan(gates, kind),
{
    none_statement_means_none_exactly_when_two_gates_share_a_name(gates, kind, out);
    spec_plan_is_none_exactly_when_two_gates_share_a_name_and_else_the_plan_of_the_kind(gates, kind);
    match out {
        None => {},
        Some(p) => {
            no_shared_name_gives_distinct_names(gates, kind);
            plan_statements_determine_the_plan_under_distinct_names(gates, kind, p);
        },
    }
}

// ---------------------------------------------------------------- All four functions

pub proof fn statements_determine_spec(
    gates: Seq<Gate>,
    kind: Seq<u8>,
    plan_out: Option<Seq<Gate>>,
    plan: Seq<Gate>,
    runs: Seq<GateRun>,
    verdict_out: Verdict,
    gate: Gate,
    control_results: Seq<GateResult>,
    broken_out: bool,
    budgets: Seq<RetryBudget>,
    budget_kind: Seq<u8>,
    budget_out: Option<u32>,
)
    requires
        plan_is_none_exactly_when_two_gates_of_the_kind_have_the_same_name(gates, kind, plan_out),
        plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, plan_out),
        plan_holds_every_gate_that_names_the_kind(gates, kind, plan_out),
        plan_orders_gates_by_cost_rank_then_by_name(gates, kind, plan_out),
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan, runs, verdict_out),
        verdict_fails_when_a_gate_of_the_plan_did_not_pass_or_is_broken(plan, runs, verdict_out),
        gate_is_broken_unless_every_negative_control_failed_it(gate, control_results, broken_out),
        gate_is_not_broken_when_every_negative_control_failed_it(gate, control_results, broken_out),
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind(budgets, budget_kind, budget_out),
        retry_budget_is_none_for_a_kind_that_no_line_names(budgets, budget_kind, budget_out),
    ensures
        plan_out == spec_plan(gates, kind),
        verdict_out == spec_verdict(plan, runs),
        broken_out == spec_gate_broken(gate, control_results),
        budget_out == spec_retry_budget(budgets, budget_kind),
{
    plan_statements_determine_spec(gates, kind, plan_out);
    verdict_statements_determine_spec(plan, runs, verdict_out);
    gate_broken_statements_determine_spec(gate, control_results, broken_out);
    retry_budget_statements_determine_spec(budgets, budget_kind, budget_out);
}

} // verus!
