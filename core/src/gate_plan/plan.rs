// The exec code of the gate plan (unit 3).
//
// Each of the four exec functions computes the value of its spec function, and the copies of the statements' proofs
// at the end of this file carry each statement from the spec function to the exec result.
use vstd::prelude::*;
use crate::gate_plan::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------
// Exec types and their views.
// ---------------------------------------------------------------------------------------------------------------

/// A gate, as the driver reads it from its gate file. Its view is the spec `Gate`.
pub struct ExecGate {
    pub name: Vec<u8>,
    pub kinds: Vec<Vec<u8>>,
    pub cost_rank: u32,
    pub negative_controls: Vec<Vec<u8>>,
}

/// The run of one gate of the plan. Its view is the spec `GateRun`.
pub struct ExecGateRun {
    pub name: Vec<u8>,
    pub result: GateResult,
    pub control_results: Vec<GateResult>,
}

/// One line of `[budgets.retries]`. Its view is the spec `RetryBudget`.
pub struct ExecRetryBudget {
    pub kind: Vec<u8>,
    pub retries: u32,
}

pub open spec fn byte_strings_view(s: Seq<Vec<u8>>) -> Seq<Seq<u8>> {
    s.map_values(|b: Vec<u8>| b@)
}

impl View for ExecGate {
    type V = Gate;

    open spec fn view(&self) -> Gate {
        Gate {
            name: self.name@,
            kinds: byte_strings_view(self.kinds@),
            cost_rank: self.cost_rank,
            negative_controls: byte_strings_view(self.negative_controls@),
        }
    }
}

impl View for ExecGateRun {
    type V = GateRun;

    open spec fn view(&self) -> GateRun {
        GateRun { name: self.name@, result: self.result, control_results: self.control_results@ }
    }
}

impl View for ExecRetryBudget {
    type V = RetryBudget;

    open spec fn view(&self) -> RetryBudget {
        RetryBudget { kind: self.kind@, retries: self.retries }
    }
}

pub open spec fn gates_view(s: Seq<ExecGate>) -> Seq<Gate> {
    s.map_values(|g: ExecGate| g@)
}

pub open spec fn runs_view(s: Seq<ExecGateRun>) -> Seq<GateRun> {
    s.map_values(|r: ExecGateRun| r@)
}

pub open spec fn budgets_view(s: Seq<ExecRetryBudget>) -> Seq<RetryBudget> {
    s.map_values(|b: ExecRetryBudget| b@)
}

pub open spec fn plan_view(r: Option<Vec<ExecGate>>) -> Option<Seq<Gate>> {
    match r {
        Some(v) => Some(gates_view(v@)),
        None => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The four exec functions.
// ---------------------------------------------------------------------------------------------------------------

/// The gates that run for kind `kind`, in run order, or `None` when two gates of the input have the same name.
pub fn plan(gates: &Vec<ExecGate>, kind: &Vec<u8>) -> (r: Option<Vec<ExecGate>>)
    ensures
        plan_holds_every_gate_that_names_the_kind(gates_view(gates@), kind@, plan_view(r)),
        plan_has_one_place_for_each_gate_that_names_the_kind(gates_view(gates@), kind@, plan_view(r)),
        plan_is_none_exactly_when_two_gates_have_the_same_name(gates_view(gates@), kind@, plan_view(r)),
        plan_orders_gates_by_cost_rank_then_by_name(gates_view(gates@), kind@, plan_view(r)),
{
    let ghost all = gates_view(gates@);
    proof {
        lemma_plan_is_plan_without_check(all, kind@);
        holds_every_holds(all, kind@);
        one_place_holds(all, kind@);
        none_exactly_holds(all, kind@);
        orders_holds(all, kind@);
    }
    if two_gates_have_the_same_name(gates) {
        return None;
    }
    let n = gates.len();
    let mut p: Vec<ExecGate> = Vec::new();
    let mut i: usize = 0;
    while i < n
        invariant
            n == gates.len(),
            i <= n,
            all == gates_view(gates@),
            gates_view(p@) == plan_without_check(all.take(i as int), kind@),
        decreases n - i,
    {
        proof {
            let t = all.take(i as int + 1);
            assert(t.drop_last() =~= all.take(i as int));
            assert(t.last() == all[i as int]);
            assert(all[i as int] == gates@[i as int]@);
        }
        if names_kind_exec(&gates[i].kinds, kind) {
            let g = clone_gate(&gates[i]);
            insert_by_cost_rank_exec(&mut p, g);
        }
        i += 1;
    }
    proof {
        assert(all.take(n as int) =~= all);
    }
    Some(p)
}

/// Pass only when the plan has a gate, and every gate of the plan has a run at its place with its name, the run passed,
/// and the gate is not broken.
pub fn verdict(plan: &Vec<ExecGate>, runs: &Vec<ExecGateRun>) -> (r: Verdict)
    ensures
        verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(gates_view(plan@), runs_view(runs@), r),
        verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken(gates_view(plan@), runs_view(runs@), r),
{
    let ghost ps = gates_view(plan@);
    let ghost rs = runs_view(runs@);
    proof {
        verdict_fails_holds(ps, rs);
        verdict_passes_holds(ps, rs);
        assert(ps.skip(0) =~= ps);
        assert(rs.skip(0) =~= rs);
    }
    let n = plan.len();
    if n == 0 {
        return Verdict::Fail;
    }
    let mut i: usize = 0;
    loop
        invariant
            verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(ps, rs, spec_verdict(ps, rs)),
            verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken(ps, rs, spec_verdict(ps, rs)),
            n == plan.len(),
            i < n,
            i <= runs.len(),
            ps == gates_view(plan@),
            rs == runs_view(runs@),
            spec_verdict(ps, rs) == spec_verdict(ps.skip(i as int), rs.skip(i as int)),
        decreases n - i,
    {
        proof {
            assert(ps.skip(i as int)[0] == ps[i as int]);
            assert(ps[i as int] == plan@[i as int]@);
        }
        if i == runs.len() {
            return Verdict::Fail;
        }
        proof {
            assert(rs.skip(i as int)[0] == rs[i as int]);
            assert(rs[i as int] == runs@[i as int]@);
        }
        let g = &plan[i];
        let run = &runs[i];
        if !eq_bytes(&run.name, &g.name) {
            return Verdict::Fail;
        }
        match &run.result {
            GateResult::Pass => {},
            _ => {
                return Verdict::Fail;
            },
        }
        let broken = gate_broken(g, &run.control_results);
        proof {
            crate::gate_plan::complete::gate_broken_statements_determine_spec(g@, run.control_results@, broken);
        }
        if broken {
            return Verdict::Fail;
        }
        if i + 1 == n {
            return Verdict::Pass;
        }
        proof {
            assert(ps.skip(i as int).drop_first() =~= ps.skip(i as int + 1));
            assert(rs.skip(i as int).drop_first() =~= rs.skip(i as int + 1));
        }
        i += 1;
    }
}


/// Whether the gate is broken: it has no negative control, or a control has no result or did not fail the gate.
pub fn gate_broken(gate: &ExecGate, control_results: &Vec<GateResult>) -> (r: bool)
    ensures
        gate_is_broken_unless_every_negative_control_failed_it(gate@, control_results@, r),
        gate_is_not_broken_when_every_negative_control_failed_it(gate@, control_results@, r),
{
    let ghost g = gate@;
    let ghost cs = control_results@;
    proof {
        broken_unless_holds(g, cs);
        not_broken_when_holds(g, cs);
    }
    let n = gate.negative_controls.len();
    if n == 0 {
        return true;
    }
    if control_results.len() != n {
        return true;
    }
    proof {
        assert(g.negative_controls.skip(0) =~= g.negative_controls);
        assert(cs.skip(0) =~= cs);
        assert(Gate { negative_controls: g.negative_controls.skip(0), ..g } == g);
    }
    let mut i: usize = 0;
    loop
        invariant
            gate_is_broken_unless_every_negative_control_failed_it(g, cs, spec_gate_broken(g, cs)),
            gate_is_not_broken_when_every_negative_control_failed_it(g, cs, spec_gate_broken(g, cs)),
            n == gate.negative_controls.len(),
            n == control_results.len(),
            g == gate@,
            cs == control_results@,
            i < n,
            spec_gate_broken(g, cs) == spec_gate_broken(
                Gate { negative_controls: g.negative_controls.skip(i as int), ..g },
                cs.skip(i as int),
            ),
        decreases n - i,
    {
        proof {
            assert(cs.skip(i as int)[0] == cs[i as int]);
        }
        match &control_results[i] {
            GateResult::Fail => {},
            _ => {
                return true;
            },
        }
        if i + 1 == n {
            return false;
        }
        proof {
            assert(g.negative_controls.skip(i as int).drop_first() =~= g.negative_controls.skip(i as int + 1));
            assert(cs.skip(i as int).drop_first() =~= cs.skip(i as int + 1));
        }
        i += 1;
    }
}


/// `None` when two lines of `[budgets.retries]` name the same kind; else the number of the first line that names
/// `kind`, or 0 when no line names it.
pub fn retry_budget(budgets: &Vec<ExecRetryBudget>, kind: &Vec<u8>) -> (r: Option<u32>)
    ensures
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets_view(budgets@), kind@, r),
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(budgets_view(budgets@), kind@, r),
{
    let ghost bs = budgets_view(budgets@);
    proof {
        budget_none_holds(bs, kind@);
        budget_first_holds(bs, kind@);
        assert(bs.skip(0) =~= bs);
    }
    if two_lines_have_the_same_kind(budgets) {
        return None;
    }
    let mut i: usize = 0;
    while i < budgets.len()
        invariant
            retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(bs, kind@, spec_retry_budget(bs, kind@)),
            retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
                bs,
                kind@,
                spec_retry_budget(bs, kind@),
            ),
            i <= budgets.len(),
            bs == budgets_view(budgets@),
            !two_lines_name_the_same_kind(bs.skip(i as int)),
            spec_retry_budget(bs, kind@) == spec_retry_budget(bs.skip(i as int), kind@),
        decreases budgets.len() - i,
    {
        proof {
            assert(bs.skip(i as int)[0] == bs[i as int]);
            assert(bs[i as int] == budgets@[i as int]@);
        }
        if eq_bytes(&budgets[i].kind, kind) {
            return Some(budgets[i].retries);
        }
        proof {
            assert(bs.skip(i as int).drop_first() =~= bs.skip(i as int + 1));
            budget_drop_first_keeps_distinct_kinds(bs.skip(i as int));
        }
        i += 1;
    }
    proof {
        assert(bs.skip(i as int).len() == 0);
    }
    Some(0)
}


// ---------------------------------------------------------------------------------------------------------------
// Exec helpers.
// ---------------------------------------------------------------------------------------------------------------

fn eq_bytes(a: &Vec<u8>, b: &Vec<u8>) -> (r: bool)
    ensures
        r == (a@ == b@),
{
    if a.len() != b.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a.len()
        invariant
            a.len() == b.len(),
            i <= a.len(),
            forall|k: int| 0 <= k < i ==> a@[k] == b@[k],
        decreases a.len() - i,
    {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    assert(a@ =~= b@);
    true
}

fn clone_bytes(a: &Vec<u8>) -> (r: Vec<u8>)
    ensures
        r@ == a@,
{
    let mut r: Vec<u8> = Vec::new();
    let mut i: usize = 0;
    while i < a.len()
        invariant
            i <= a.len(),
            r@ =~= a@.take(i as int),
        decreases a.len() - i,
    {
        r.push(a[i]);
        i += 1;
    }
    assert(a@.take(a.len() as int) =~= a@);
    r
}

fn clone_byte_strings(a: &Vec<Vec<u8>>) -> (r: Vec<Vec<u8>>)
    ensures
        byte_strings_view(r@) == byte_strings_view(a@),
{
    let mut r: Vec<Vec<u8>> = Vec::new();
    let mut i: usize = 0;
    while i < a.len()
        invariant
            i <= a.len(),
            byte_strings_view(r@) =~= byte_strings_view(a@).take(i as int),
        decreases a.len() - i,
    {
        let b = clone_bytes(&a[i]);
        let ghost before = r@;
        r.push(b);
        proof {
            assert(r@ =~= before.push(b));
            assert(byte_strings_view(r@) =~= byte_strings_view(before).push(a@[i as int]@));
            assert(byte_strings_view(a@).take(i as int + 1) =~= byte_strings_view(a@).take(i as int).push(
                a@[i as int]@,
            ));
        }
        i += 1;
    }
    assert(byte_strings_view(a@).take(a.len() as int) =~= byte_strings_view(a@));
    r
}

fn clone_gate(g: &ExecGate) -> (r: ExecGate)
    ensures
        r@ == g@,
{
    ExecGate {
        name: clone_bytes(&g.name),
        kinds: clone_byte_strings(&g.kinds),
        cost_rank: g.cost_rank,
        negative_controls: clone_byte_strings(&g.negative_controls),
    }
}

fn names_kind_exec(kinds: &Vec<Vec<u8>>, kind: &Vec<u8>) -> (r: bool)
    ensures
        r == names_kind(byte_strings_view(kinds@), kind@),
{
    let ghost ks = byte_strings_view(kinds@);
    proof {
        assert(ks.skip(0) =~= ks);
    }
    let mut i: usize = 0;
    while i < kinds.len()
        invariant
            i <= kinds.len(),
            ks == byte_strings_view(kinds@),
            names_kind(ks, kind@) == names_kind(ks.skip(i as int), kind@),
        decreases kinds.len() - i,
    {
        proof {
            assert(ks.skip(i as int)[0] == ks[i as int]);
        }
        if eq_bytes(&kinds[i], kind) {
            return true;
        }
        proof {
            assert(ks.skip(i as int).drop_first() =~= ks.skip(i as int + 1));
        }
        i += 1;
    }
    false
}

fn name_before_exec(a: &Vec<u8>, b: &Vec<u8>) -> (r: bool)
    ensures
        r == name_before(a@, b@),
{
    proof {
        assert(a@.skip(0) =~= a@);
        assert(b@.skip(0) =~= b@);
    }
    let mut i: usize = 0;
    loop
        invariant
            i <= a.len(),
            i <= b.len(),
            name_before(a@, b@) == name_before(a@.skip(i as int), b@.skip(i as int)),
        decreases a.len() - i,
    {
        if i == b.len() {
            return false;
        }
        if i == a.len() {
            return true;
        }
        proof {
            assert(a@.skip(i as int)[0] == a@[i as int]);
            assert(b@.skip(i as int)[0] == b@[i as int]);
        }
        if a[i] != b[i] {
            return a[i] < b[i];
        }
        proof {
            assert(a@.skip(i as int).drop_first() =~= a@.skip(i as int + 1));
            assert(b@.skip(i as int).drop_first() =~= b@.skip(i as int + 1));
        }
        i += 1;
    }
}

/// Whether gate `g` goes before gate `h` in a plan: a lower cost rank, or the same cost rank and an earlier name.
pub open spec fn goes_before(g: Gate, h: Gate) -> bool {
    g.cost_rank < h.cost_rank || (g.cost_rank == h.cost_rank && name_before(g.name, h.name))
}

fn goes_before_exec(g: &ExecGate, h: &ExecGate) -> (r: bool)
    ensures
        r == goes_before(g@, h@),
{
    if g.cost_rank < h.cost_rank {
        true
    } else if g.cost_rank == h.cost_rank {
        name_before_exec(&g.name, &h.name)
    } else {
        false
    }
}

/// The place where `insert_by_cost_rank` puts `g`: the first gate of `p` that `g` goes before, or the end.
fn place_of(p: &Vec<ExecGate>, g: &ExecGate) -> (k: usize)
    ensures
        k <= p.len(),
        forall|m: int| 0 <= m < k ==> !goes_before(g@, #[trigger] gates_view(p@)[m]),
        k == p.len() || goes_before(g@, gates_view(p@)[k as int]),
{
    let mut k: usize = 0;
    while k < p.len()
        invariant
            k <= p.len(),
            forall|m: int| 0 <= m < k ==> !goes_before(g@, #[trigger] gates_view(p@)[m]),
        decreases p.len() - k,
    {
        proof {
            assert(gates_view(p@)[k as int] == p@[k as int]@);
        }
        if goes_before_exec(g, &p[k]) {
            return k;
        }
        k += 1;
    }
    k
}

fn insert_by_cost_rank_exec(p: &mut Vec<ExecGate>, g: ExecGate)
    ensures
        gates_view(final(p)@) == insert_by_cost_rank(gates_view(old(p)@), g@),
{
    let k = place_of(p, &g);
    let ghost before = gates_view(p@);
    let ghost gv = g@;
    proof {
        lemma_insert_by_cost_rank_at_place(before, gv, k as int);
    }
    p.insert(k, g);
    assert(gates_view(p@) =~= before.insert(k as int, gv));
}

/// Whether two gates of `gates` have the same name, whatever their kinds.
fn two_gates_have_the_same_name(gates: &Vec<ExecGate>) -> (r: bool)
    ensures
        r == two_gates_share_a_name(gates_view(gates@)),
{
    let ghost all = gates_view(gates@);
    proof {
        lemma_share_a_name_iff_a_pair_shares_a_name(all);
    }
    let n = gates.len();
    let mut i: usize = 0;
    while i < n
        invariant
            n == gates.len(),
            i <= n,
            all == gates_view(gates@),
            two_gates_share_a_name(all) == a_pair_shares_a_name(all),
            forall|a: int, b: int| 0 <= a < i && a < b < n ==> !#[trigger] pair_shares_a_name(all, a, b),
        decreases n - i,
    {
        let mut j: usize = i + 1;
        while j < n
            invariant
                n == gates.len(),
                i < n,
                i < j <= n,
                all == gates_view(gates@),
                two_gates_share_a_name(all) == a_pair_shares_a_name(all),
                forall|a: int, b: int| 0 <= a < i && a < b < n ==> !#[trigger] pair_shares_a_name(all, a, b),
                forall|b: int| i < b < j ==> !#[trigger] pair_shares_a_name(all, i as int, b),
            decreases n - j,
        {
            proof {
                assert(all[i as int] == gates@[i as int]@);
                assert(all[j as int] == gates@[j as int]@);
            }
            if eq_bytes(&gates[j].name, &gates[i].name) {
                assert(pair_shares_a_name(all, i as int, j as int));
                return true;
            }
            j += 1;
        }
        i += 1;
    }
    false
}

/// Whether two lines of `budgets` name the same kind.
fn two_lines_have_the_same_kind(budgets: &Vec<ExecRetryBudget>) -> (r: bool)
    ensures
        r == two_lines_name_the_same_kind(budgets_view(budgets@)),
{
    let ghost all = budgets_view(budgets@);
    proof {
        lemma_same_kind_iff_a_pair_names_the_same_kind(all);
    }
    let n = budgets.len();
    let mut i: usize = 0;
    while i < n
        invariant
            n == budgets.len(),
            i <= n,
            all == budgets_view(budgets@),
            two_lines_name_the_same_kind(all) == a_pair_names_the_same_kind(all),
            forall|a: int, b: int| 0 <= a < i && a < b < n ==> !#[trigger] pair_names_the_same_kind(all, a, b),
        decreases n - i,
    {
        let mut j: usize = i + 1;
        while j < n
            invariant
                n == budgets.len(),
                i < n,
                i < j <= n,
                all == budgets_view(budgets@),
                two_lines_name_the_same_kind(all) == a_pair_names_the_same_kind(all),
                forall|a: int, b: int| 0 <= a < i && a < b < n ==> !#[trigger] pair_names_the_same_kind(all, a, b),
                forall|b: int| i < b < j ==> !#[trigger] pair_names_the_same_kind(all, i as int, b),
            decreases n - j,
        {
            proof {
                assert(all[i as int] == budgets@[i as int]@);
                assert(all[j as int] == budgets@[j as int]@);
            }
            if eq_bytes(&budgets[j].kind, &budgets[i].kind) {
                assert(pair_names_the_same_kind(all, i as int, j as int));
                return true;
            }
            j += 1;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------
// Proofs that tie the exec code to the spec functions.
// ---------------------------------------------------------------------------------------------------------------

/// The plan without the check for a repeated name: the gates that name the kind, inserted one by one.
pub open spec fn plan_without_check(gates: Seq<Gate>, kind: Seq<u8>) -> Seq<Gate>
    decreases gates.len(),
{
    if gates.len() == 0 {
        Seq::empty()
    } else if names_kind(gates.last().kinds, kind) {
        insert_by_cost_rank(plan_without_check(gates.drop_last(), kind), gates.last())
    } else {
        plan_without_check(gates.drop_last(), kind)
    }
}

/// Gates `i` and `j` of `s` have the same name.
pub open spec fn pair_shares_a_name(s: Seq<Gate>, i: int, j: int) -> bool {
    s[i].name == s[j].name
}

pub open spec fn a_pair_shares_a_name(s: Seq<Gate>) -> bool {
    exists|i: int, j: int| 0 <= i < j < s.len() && #[trigger] pair_shares_a_name(s, i, j)
}

proof fn lemma_share_a_name_iff_a_pair_shares_a_name(s: Seq<Gate>)
    ensures
        two_gates_share_a_name(s) == a_pair_shares_a_name(s),
    decreases s.len(),
{
    if s.len() < 2 {
    } else if s[0].name == s[1].name {
        assert(pair_shares_a_name(s, 0, 1));
    } else {
        let a = s.remove(1);
        let t = s.drop_first();
        lemma_share_a_name_iff_a_pair_shares_a_name(a);
        lemma_share_a_name_iff_a_pair_shares_a_name(t);
        if a_pair_shares_a_name(s) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < s.len() && #[trigger] pair_shares_a_name(s, i, j);
            if i == 0 {
                assert(j >= 2);
                assert(a[0] == s[0] && a[j - 1] == s[j]);
                assert(pair_shares_a_name(a, 0, j - 1));
            } else {
                assert(t[i - 1] == s[i] && t[j - 1] == s[j]);
                assert(pair_shares_a_name(t, i - 1, j - 1));
            }
        }
        if a_pair_shares_a_name(a) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < a.len() && #[trigger] pair_shares_a_name(a, i, j);
            let i2 = if i == 0 { 0 } else { i + 1 };
            assert(a[i] == s[i2] && a[j] == s[j + 1]);
            assert(pair_shares_a_name(s, i2, j + 1));
        }
        if a_pair_shares_a_name(t) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < t.len() && #[trigger] pair_shares_a_name(t, i, j);
            assert(t[i] == s[i + 1] && t[j] == s[j + 1]);
            assert(pair_shares_a_name(s, i + 1, j + 1));
        }
    }
}

/// Lines `i` and `j` of `s` name the same kind.
pub open spec fn pair_names_the_same_kind(s: Seq<RetryBudget>, i: int, j: int) -> bool {
    s[i].kind == s[j].kind
}

pub open spec fn a_pair_names_the_same_kind(s: Seq<RetryBudget>) -> bool {
    exists|i: int, j: int| 0 <= i < j < s.len() && #[trigger] pair_names_the_same_kind(s, i, j)
}

proof fn lemma_same_kind_iff_a_pair_names_the_same_kind(s: Seq<RetryBudget>)
    ensures
        two_lines_name_the_same_kind(s) == a_pair_names_the_same_kind(s),
    decreases s.len(),
{
    if s.len() < 2 {
    } else if s[0].kind == s[1].kind {
        assert(pair_names_the_same_kind(s, 0, 1));
    } else {
        let a = s.remove(1);
        let t = s.drop_first();
        lemma_same_kind_iff_a_pair_names_the_same_kind(a);
        lemma_same_kind_iff_a_pair_names_the_same_kind(t);
        if a_pair_names_the_same_kind(s) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < s.len() && #[trigger] pair_names_the_same_kind(s, i, j);
            if i == 0 {
                assert(j >= 2);
                assert(a[0] == s[0] && a[j - 1] == s[j]);
                assert(pair_names_the_same_kind(a, 0, j - 1));
            } else {
                assert(t[i - 1] == s[i] && t[j - 1] == s[j]);
                assert(pair_names_the_same_kind(t, i - 1, j - 1));
            }
        }
        if a_pair_names_the_same_kind(a) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < a.len() && #[trigger] pair_names_the_same_kind(a, i, j);
            let i2 = if i == 0 { 0 } else { i + 1 };
            assert(a[i] == s[i2] && a[j] == s[j + 1]);
            assert(pair_names_the_same_kind(s, i2, j + 1));
        }
        if a_pair_names_the_same_kind(t) {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < t.len() && #[trigger] pair_names_the_same_kind(t, i, j);
            assert(t[i] == s[i + 1] && t[j] == s[j + 1]);
            assert(pair_names_the_same_kind(s, i + 1, j + 1));
        }
    }
}

/// A table with no repeated kind keeps none after its first line is dropped.
proof fn budget_drop_first_keeps_distinct_kinds(s: Seq<RetryBudget>)
    requires
        s.len() > 0,
        !two_lines_name_the_same_kind(s),
    ensures
        !two_lines_name_the_same_kind(s.drop_first()),
{
    if s.len() >= 2 {
        assert(s[0].kind != s[1].kind);
    }
}

proof fn lemma_plan_is_plan_without_check(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        spec_plan(gates, kind) == if two_gates_share_a_name(gates) {
            None
        } else {
            Some(plan_without_check(gates, kind))
        },
    decreases gates.len(),
{
    if gates.len() > 0 {
        lemma_plan_is_plan_without_check(gates.drop_last(), kind);
        none_exactly_drop_last(gates);
    }
}

proof fn lemma_insert_by_cost_rank_at_place(s: Seq<Gate>, g: Gate, k: int)
    requires
        0 <= k <= s.len(),
        forall|m: int| 0 <= m < k ==> !goes_before(g, #[trigger] s[m]),
        k == s.len() || goes_before(g, s[k]),
    ensures
        insert_by_cost_rank(s, g) == s.insert(k, g),
    decreases k,
{
    if s.len() == 0 {
        assert(s.insert(k, g) =~= seq![g]);
    } else if k == 0 {
        assert(s.insert(k, g) =~= seq![g] + s);
    } else {
        let t = s.drop_first();
        assert(!goes_before(g, s[0]));
        assert forall|m: int| 0 <= m < k - 1 implies !goes_before(g, #[trigger] t[m]) by {
            assert(t[m] == s[m + 1]);
        }
        if k < s.len() {
            assert(t[k - 1] == s[k]);
        }
        lemma_insert_by_cost_rank_at_place(t, g, k - 1);
        assert(s.insert(k, g) =~= seq![s[0]] + t.insert(k - 1, g));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Copies of the statements' proofs about the spec, under new names.
// ---------------------------------------------------------------------------------------------------------------

// Copied from the statement `gate_is_broken_unless_every_negative_control_failed_it`.
proof fn broken_unless_holds(gate: Gate, control_results: Seq<GateResult>)
    ensures gate_is_broken_unless_every_negative_control_failed_it(gate, control_results, spec_gate_broken(gate, control_results)),
{
    broken_unless_by_induction(gate, control_results);
}

proof fn broken_unless_by_induction(
    gate: Gate,
    control_results: Seq<GateResult>,
)
    ensures
        gate_is_broken_unless_every_negative_control_failed_it(
            gate,
            control_results,
            spec_gate_broken(gate, control_results),
        ),
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail && control_results.len() > 1 {
        broken_unless_by_induction(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
        );
    }
}


// Copied from the statement `gate_is_not_broken_when_every_negative_control_failed_it`.
proof fn not_broken_when_holds(gate: Gate, control_results: Seq<GateResult>)
    ensures gate_is_not_broken_when_every_negative_control_failed_it(gate, control_results, spec_gate_broken(gate, control_results)),
{
    not_broken_when_by_induction(gate, control_results);
}

proof fn not_broken_when_by_induction(
    gate: Gate,
    control_results: Seq<GateResult>,
)
    ensures
        gate_is_not_broken_when_every_negative_control_failed_it(
            gate,
            control_results,
            spec_gate_broken(gate, control_results),
        ),
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail && control_results.len() > 1 {
        not_broken_when_by_induction(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
        );
    }
}


// Copied from the statement `plan_has_one_place_for_each_gate_that_names_the_kind`.
proof fn one_place_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_has_one_place_for_each_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    match spec_plan(gates, kind) {
        None => {},
        Some(q) => {
            one_place_by_length(gates, kind, q, q);
        },
    }
}

proof fn one_place_insert_length(s: Seq<Gate>, g: Gate)
    ensures insert_by_cost_rank(s, g).len() == s.len() + 1,
    decreases s.len(),
{
    if s.len() > 0 {
        one_place_insert_length(s.drop_first(), g);
    }
}

// The statement on `d` with gate `g` after it takes one place of `p` for `g` exactly when `g` names the kind.
proof fn one_place_last(d: Seq<Gate>, g: Gate, kind: Seq<u8>, p: Seq<Gate>)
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
        one_place_last(d, h, kind, p);
    }
}

proof fn one_place_by_length(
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
        one_place_last(d, gates.last(), kind, p);
        match spec_plan(d, kind) {
            None => {},
            Some(q2) => {
                if names_kind(gates.last().kinds, kind) {
                    one_place_insert_length(q2, gates.last());
                    one_place_by_length(d, kind, q2, p.drop_last());
                } else {
                    one_place_by_length(d, kind, q2, p);
                }
            },
        }
    }
}


// Copied from the statement `plan_holds_every_gate_that_names_the_kind`.
proof fn holds_every_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, spec_plan(gates, kind)),
{
    match spec_plan(gates, kind) {
        None => {},
        Some(p) => {
            holds_every_plan_contains(gates, kind, p);
            holds_every_all(gates, kind, p);
        },
    }
}

proof fn holds_every_single(g: Gate, kind: Seq<u8>, out: Seq<Gate>)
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
        holds_every_single(g, kind, t);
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
        holds_every_single(h, kind, out);
        assert(names_kind(h.kinds, kind) == names_kind(g.kinds, kind));
    }
}

proof fn holds_every_all(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> out.contains(#[trigger] gates[i]),
    ensures plan_holds_every_gate_that_names_the_kind(gates, kind, Some(out)),
    decreases gates.len(),
{
    if gates.len() == 1 {
        assert(gates =~= seq![gates[0]]);
        holds_every_single(gates[0], kind, out);
    } else if gates.len() > 1 {
        holds_every_single(gates[0], kind, out);
        let t = gates.drop_first();
        assert forall|i: int| 0 <= i < t.len() && names_kind(t[i].kinds, kind) implies out.contains(#[trigger] t[i]) by {
            assert(t[i] == gates[i + 1]);
        }
        holds_every_all(t, kind, out);
    }
}

proof fn holds_every_insert(s: Seq<Gate>, g: Gate)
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
        holds_every_insert(t, g);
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

proof fn holds_every_plan_contains(gates: Seq<Gate>, kind: Seq<u8>, p: Seq<Gate>)
    requires spec_plan(gates, kind) == Some(p),
    ensures forall|i: int| 0 <= i < gates.len() && names_kind(gates[i].kinds, kind) ==> p.contains(#[trigger] gates[i]),
    decreases gates.len(),
{
    if gates.len() > 0 {
        let d = gates.drop_last();
        match spec_plan(d, kind) {
            None => {},
            Some(q) => {
                holds_every_plan_contains(d, kind, q);
                if names_kind(gates.last().kinds, kind) {
                    holds_every_insert(q, gates.last());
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


// Copied from the statement `plan_is_none_exactly_when_two_gates_have_the_same_name`.
proof fn none_exactly_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures
        plan_is_none_exactly_when_two_gates_have_the_same_name(gates, kind, spec_plan(gates, kind)),
{
    none_exactly_plan(gates, kind);
    none_exactly_by_shape(gates, kind, spec_plan(gates, kind));
}

// Dropping the last gate keeps a repeated name or loses it, never makes one.
proof fn none_exactly_drop_last(gates: Seq<Gate>)
    ensures
        gates.len() > 0 && two_gates_share_a_name(gates.drop_last()) ==> two_gates_share_a_name(gates),
    decreases gates.len(),
{
    if gates.len() >= 3 {
        let d = gates.drop_last();
        assert(d[0] == gates[0]);
        assert(d[1] == gates[1]);
        assert(d.drop_first() =~= gates.drop_first().drop_last());
        assert(d.remove(1) =~= gates.remove(1).drop_last());
        none_exactly_drop_last(gates.drop_first());
        none_exactly_drop_last(gates.remove(1));
    }
}

// The plan is none exactly when two gates of the input have the same name.
proof fn none_exactly_plan(gates: Seq<Gate>, kind: Seq<u8>)
    ensures (spec_plan(gates, kind) is None) == two_gates_share_a_name(gates),
    decreases gates.len(),
{
    if gates.len() > 0 {
        none_exactly_plan(gates.drop_last(), kind);
        none_exactly_drop_last(gates);
    }
}

// The statement holds of `out` exactly when `out` is none just when two gates of the input have the same name.
proof fn none_exactly_by_shape(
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
        none_exactly_by_shape(gates.remove(1), kind, out);
        none_exactly_by_shape(gates.drop_first(), kind, out);
    }
}


// Copied from the statement `plan_orders_gates_by_cost_rank_then_by_name`.
proof fn orders_holds(gates: Seq<Gate>, kind: Seq<u8>)
    ensures plan_orders_gates_by_cost_rank_then_by_name(gates, kind, spec_plan(gates, kind)),
{
    match spec_plan(gates, kind) {
        None => {},
        Some(p) => {
            orders_plan_is_sorted(gates, kind, p);
            orders_from_sorted(gates, kind, p);
        },
    }
}

proof fn orders_asymmetric(a: Seq<u8>, b: Seq<u8>)
    requires name_before(a, b),
    ensures !name_before(b, a),
    decreases a.len(),
{
    if a.len() > 0 && b.len() > 0 && a[0] == b[0] {
        orders_asymmetric(a.drop_first(), b.drop_first());
    }
}

proof fn orders_pair(gates: Seq<Gate>, kind: Seq<u8>, a: Gate, b: Gate)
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
        orders_pair(gates, kind, a2, b2);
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

proof fn orders_from_sorted(gates: Seq<Gate>, kind: Seq<u8>, out: Seq<Gate>)
    requires
        forall|i: int|
            0 <= i < out.len() - 1 ==> #[trigger] out[i].cost_rank < out[i + 1].cost_rank || (out[i].cost_rank
                == out[i + 1].cost_rank && !name_before(out[i + 1].name, out[i].name)),
    ensures plan_orders_gates_by_cost_rank_then_by_name(gates, kind, Some(out)),
    decreases out.len(),
{
    if out.len() >= 2 {
        let t = out.drop_first();
        assert forall|i: int| 0 <= i < t.len() - 1 implies #[trigger] t[i].cost_rank < t[i + 1].cost_rank || (
        t[i].cost_rank == t[i + 1].cost_rank && !name_before(t[i + 1].name, t[i].name)) by {
            assert(t[i] == out[i + 1]);
            assert(t[i + 1] == out[i + 2]);
        }
        orders_from_sorted(gates, kind, t);
        orders_pair(gates, kind, out[0], out[1]);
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

proof fn orders_insert(s: Seq<Gate>, g: Gate)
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
            orders_asymmetric(g.name, s[0].name);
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
        orders_insert(t, g);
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

proof fn orders_plan_is_sorted(gates: Seq<Gate>, kind: Seq<u8>, p: Seq<Gate>)
    requires spec_plan(gates, kind) == Some(p),
    ensures
        forall|i: int|
            0 <= i < p.len() - 1 ==> #[trigger] p[i].cost_rank < p[i + 1].cost_rank || (p[i].cost_rank
                == p[i + 1].cost_rank && !name_before(p[i + 1].name, p[i].name)),
    decreases gates.len(),
{
    if gates.len() > 0 {
        match spec_plan(gates.drop_last(), kind) {
            None => {},
            Some(q) => {
                orders_plan_is_sorted(gates.drop_last(), kind, q);
                if names_kind(gates.last().kinds, kind) {
                    orders_insert(q, gates.last());
                }
            },
        }
    }
}


// Copied from the statement `retry_budget_is_none_exactly_when_two_lines_name_the_same_kind`.
proof fn budget_none_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets, kind, spec_retry_budget(budgets, kind)),
{
    budget_none_budget(budgets, kind);
    budget_none_by_shape(budgets, kind, spec_retry_budget(budgets, kind));
}

proof fn budget_none_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures (spec_retry_budget(budgets, kind) is None) == two_lines_name_the_same_kind(budgets),
    decreases budgets.len(),
{
    if budgets.len() > 0 {
        budget_none_budget(budgets.drop_first(), kind);
    }
}

proof fn budget_none_by_shape(budgets: Seq<RetryBudget>, kind: Seq<u8>, out: Option<u32>)
    ensures
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets, kind, out) == ((out is None)
            == two_lines_name_the_same_kind(budgets)),
    decreases budgets.len(),
{
    if budgets.len() >= 2 && budgets[0].kind != budgets[1].kind {
        budget_none_by_shape(budgets.remove(1), kind, out);
        budget_none_by_shape(budgets.drop_first(), kind, out);
    }
}


// Copied from the statement `retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero`.
proof fn budget_first_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
            budgets,
            kind,
            spec_retry_budget(budgets, kind),
        ),
{
    budget_first_by_induction(budgets, kind);
}

proof fn budget_first_by_induction(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
            budgets,
            kind,
            spec_retry_budget(budgets, kind),
        ),
    decreases budgets.len(),
{
    if !two_lines_name_the_same_kind(budgets) && budgets.len() > 0 && budgets[0].kind != kind {
        budget_first_by_induction(budgets.drop_first(), kind);
    }
}


// Copied from the statement `verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken`.
proof fn verdict_fails_holds(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan, runs, spec_verdict(plan, runs)),
{
    verdict_fails_by_induction(plan, runs);
}

proof fn verdict_fails_by_induction(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan, runs, spec_verdict(plan, runs)),
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
    } else if runs[0].control_results.len() == 1 {
        if plan.len() > 1 {
            verdict_fails_by_induction(plan.drop_first(), runs.drop_first());
        }
    } else {
        let p2 = plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] });
        let r2 = runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] });
        assert(p2.drop_first() =~= plan.drop_first());
        assert(r2.drop_first() =~= runs.drop_first());
        assert(spec_gate_broken(plan[0], runs[0].control_results) == spec_gate_broken(p2[0], r2[0].control_results));
        assert(spec_verdict(plan, runs) == spec_verdict(p2, r2));
        verdict_fails_by_induction(p2, r2);
    }
}


// Copied from the statement `verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken`.
proof fn verdict_passes_holds(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken(plan, runs, spec_verdict(plan, runs)),
{
    verdict_passes_by_induction(plan, runs);
}

proof fn verdict_passes_by_induction(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken(plan, runs, spec_verdict(plan, runs)),
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
    } else if runs[0].control_results.len() == 1 {
        if plan.len() > 1 {
            verdict_passes_by_induction(plan.drop_first(), runs.drop_first());
        }
    } else {
        let p2 = plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] });
        let r2 = runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] });
        assert(p2.drop_first() =~= plan.drop_first());
        assert(r2.drop_first() =~= runs.drop_first());
        assert(spec_gate_broken(plan[0], runs[0].control_results) == spec_gate_broken(p2[0], r2[0].control_results));
        assert(spec_verdict(plan, runs) == spec_verdict(p2, r2));
        verdict_passes_by_induction(p2, r2);
    }
}


} // verus!
