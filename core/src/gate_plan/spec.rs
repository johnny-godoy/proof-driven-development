// The spec of the gate plan (unit 3).
//
// Source: `docs/method.md` at commit f0cddff61fa0960351b840cf38e5a6e3c682df2e, decision 0002, the accepted proposal
// `proposals/0007-gate-plan.md`, and decision 0007 (`decisions/0007-gate-plan.md`), the owner's answers to the open
// choices of this unit. Decision 0007 ranks above the method where they conflict.
//
// Four functions are under mutation: `spec_plan`, `spec_verdict`, `spec_gate_broken` and `spec_retry_budget`.
// Five small helpers are not under mutation, because the plan and the budget need them and a `spec_` function cannot
// hold them without changing its output: `names_kind`, `name_before`, `insert_by_cost_rank`, `two_gates_share_a_name`
// and `two_lines_name_the_same_kind`.
use vstd::prelude::*;

verus! {

/// A gate, as the decisions of this unit read it from its gate file.
///
/// Source: "A gate is one file." with the fields `name`, `kinds`, `when`, `cost_rank`, `command`, `inputs` and
/// `negative_controls` (R-0474).
///
/// Left out: `command` and `inputs`. The driver runs the command on the inputs and hands the core only the result
/// (proposal 0007, "Outside the core"), so no decision of this unit reads them.
///
/// Decision 0007: the `when` field of a gate does not filter the plan in this unit; a later unit decides. So `when`
/// (for example `every-commit`) is left out. Source: "whether the `when` field (for example `every-commit`) filters
/// the plan in this unit or in a later one." and proposal 0007: "The plan for a kind holds exactly the gates whose
/// `kinds` name it".
///
/// OPEN: names and kinds match only on exact bytes, so a gate with kinds ["Proof"] is in no plan for "proof"; a gate
/// with no kinds is in no plan and never runs; a cost rank is a `u32`, so a gate file cannot give a negative rank; and a
/// control name listed twice counts as two controls. The source says none of these; the schema check of the gate files
/// is the place to reject the cases that are mistakes.
pub struct Gate {
    /// The gate name, as bytes. Example: "axiom-audit".
    pub name: Seq<u8>,
    /// The kinds of operation that this gate runs for. Example: ["proof"].
    pub kinds: Seq<Seq<u8>>,
    /// The cost rank. A lower rank is cheaper and runs first. Example: 30.
    ///
    /// Source: "Order the gates of each kind by cost: format, parse, build, the fast tests, then proofs and mutants."
    /// (R-0633). The gate files carry that cost order as their `cost_rank` numbers; the core reads only the numbers.
    pub cost_rank: u32,
    /// The names of the negative controls of this gate. Example: ["uses-sorry", "custom-axiom"].
    pub negative_controls: Seq<Seq<u8>>,
}

/// The result of one gate run, or of one negative control run through a gate.
///
/// Source: a verifier adapter states "how its output maps to pass, fail and unknown".
pub enum GateResult {
    Pass,
    Fail,
    Unknown,
}

/// What the driver hands the core for one gate of the plan: the gate name, the result of the gate on the candidate,
/// and the results of the gate self-test, one per negative control, in the order of `negative_controls`.
///
/// Decision 0007: the self-test results of a gate come with its run, in the order of the gate file. Source: "A gate
/// with no negative control, or with a control that it accepted, is broken, and a broken gate makes the verdict fail"
/// (proposal 0007).
///
/// Decision 0007, driver duty: control results come from the current version of the gate. The driver reruns the
/// controls on every change of a gate and hands over only fresh results. The method says "Run them through the gates
/// on every change of the gates"; the core matches results to controls by position only, and cannot see a stale
/// result.
pub struct GateRun {
    pub name: Seq<u8>,
    pub result: GateResult,
    pub control_results: Seq<GateResult>,
}

/// The one pass or fail that the driver reads.
///
/// Source: "Runs every gate; the driver reads only pass or fail" (R-0416).
pub enum Verdict {
    Pass,
    Fail,
}

/// One line of the `[budgets.retries]` table of `pdd.toml`. Example: `proof = 5`.
///
/// Source: "pdd.toml sets the number of retries for each kind of operation, in a [budgets.retries] table." (R-0435)
pub struct RetryBudget {
    pub kind: Seq<u8>,
    pub retries: u32,
}

/// Helper, not under mutation: whether `kinds` names `kind`.
pub open spec fn names_kind(kinds: Seq<Seq<u8>>, kind: Seq<u8>) -> bool
    decreases kinds.len(),
{
    if kinds.len() == 0 {
        false
    } else if kinds[0] == kind {
        true
    } else {
        names_kind(kinds.drop_first(), kind)
    }
}

/// Helper, not under mutation: whether name `a` comes strictly before name `b` in byte order (a prefix comes first).
pub open spec fn name_before(a: Seq<u8>, b: Seq<u8>) -> bool
    decreases a.len(),
{
    if b.len() == 0 {
        false
    } else if a.len() == 0 {
        true
    } else if a[0] != b[0] {
        a[0] < b[0]
    } else {
        name_before(a.drop_first(), b.drop_first())
    }
}

/// Helper, not under mutation: inserts gate `g` into `sorted`, which is ordered by cost rank and then by name.
/// A gate goes after every gate that is not strictly after it, so two equal gates keep their input order.
///
/// Decision 0007: a tie in cost rank runs in the byte order of the names. Source: "The driver orders the gates of each
/// kind by `cost_rank`" (R-0475), which does not order a tie; proposal 0007 names "by name" as the expected default.
pub open spec fn insert_by_cost_rank(sorted: Seq<Gate>, g: Gate) -> Seq<Gate>
    decreases sorted.len(),
{
    if sorted.len() == 0 {
        seq![g]
    } else if g.cost_rank < sorted[0].cost_rank || (g.cost_rank == sorted[0].cost_rank && name_before(
        g.name,
        sorted[0].name,
    )) {
        seq![g] + sorted
    } else {
        seq![sorted[0]] + insert_by_cost_rank(sorted.drop_first(), g)
    }
}

/// Helper, not under mutation: whether two gates of `gates` have the same name, whatever their kinds.
/// A gate that is in `gates` twice counts as two gates with the same name.
pub open spec fn two_gates_share_a_name(gates: Seq<Gate>) -> bool
    decreases gates.len(),
{
    if gates.len() < 2 {
        false
    } else if gates[0].name == gates[1].name {
        true
    } else {
        two_gates_share_a_name(gates.remove(1)) || two_gates_share_a_name(gates.drop_first())
    }
}

/// Helper, not under mutation: whether two lines of `budgets` name the same kind.
pub open spec fn two_lines_name_the_same_kind(budgets: Seq<RetryBudget>) -> bool
    decreases budgets.len(),
{
    if budgets.len() < 2 {
        false
    } else if budgets[0].kind == budgets[1].kind {
        true
    } else {
        two_lines_name_the_same_kind(budgets.remove(1)) || two_lines_name_the_same_kind(budgets.drop_first())
    }
}

/// The gates that run for operation kind `kind`, in the order they run: every gate whose `kinds` name `kind`, each
/// once, ordered by `cost_rank` and then by name. A gate of another kind is left out. `None` when two gates of the
/// input have the same name, whatever their kinds.
///
/// Source: "The driver orders the gates of each kind by `cost_rank`" (R-0475); "Run the cheap gates first." (R-0633);
/// proposal 0007: "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by
/// `cost_rank`".
///
/// Decision 0007: the plan lists every gate of the kind, and the verdict does not depend on whether the later gates
/// ran. Source: "whether the plan stops at the first fail, to save the cost of the later gates, or runs every gate and
/// reports all failures", and the gatekeeper row: "Runs every gate". One fail already gives fail (see `spec_verdict`).
///
/// Decision 0007: a gate that names a kind twice is in its plan once.
///
/// Decision 0007: gate names are unique across all gate files, and the core rejects a repeat itself: two gates of the
/// input with the same name give no plan (`None`) for any kind, also when only one of them, or neither, names the
/// kind. The driver finds a gate file by its name. Source: proposal 0007, "The plan for a kind holds exactly the gates
/// whose `kinds` name it, each once". Because the core checks the names itself, the statements fix the plan with no
/// assumption on the input.
///
/// Decision 0007, driver duty: check the gate files against their schema, unique names included; ask for the plan of
/// every kind at start, and stop before any agent starts when the core gives no plan.
pub open spec fn spec_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>>
    decreases gates.len(),
{
    if two_gates_share_a_name(gates) {
        None
    } else if gates.len() == 0 {
        Some(Seq::empty())
    } else {
        match spec_plan(gates.drop_last(), kind) {
            None => None,
            Some(p) => if names_kind(gates.last().kinds, kind) {
                Some(insert_by_cost_rank(p, gates.last()))
            } else {
                Some(p)
            },
        }
    }
}

/// Whether gate `gate` is broken, from the results of running its negative controls through it.
/// `control_results[i]` is the result of control `gate.negative_controls[i]`.
///
/// A gate is broken when it has no negative control, or when a control did not fail it.
///
/// Source: "A gate that accepts a negative control is broken, whatever it says about real work." (R-0635);
/// "A gate file and at least one negative control" / "the control must fail the gate" (R-0477); proposal 0007: "A
/// gate with no negative control, or with a control that it accepted, is broken".
///
/// Decision 0007: a negative control that gives `Unknown` leaves the gate broken; only `Fail` is a rejection. Source:
/// "require each one to be rejected", and "the control must fail the gate".
///
/// Decision 0007: a missing or extra control result leaves the gate broken. Source: "Run them
/// through the gates on every change of the gates, and require each one to be rejected." A control that did not run
/// was not shown to be rejected.
pub open spec fn spec_gate_broken(gate: Gate, control_results: Seq<GateResult>) -> bool
    decreases control_results.len(),
{
    if gate.negative_controls.len() == 0 {
        true
    } else if control_results.len() != gate.negative_controls.len() {
        true
    } else if control_results[0] != GateResult::Fail {
        true
    } else if control_results.len() == 1 {
        false
    } else {
        spec_gate_broken(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
        )
    }
}

/// The one pass or fail that the driver reads, from the plan and the runs of its gates.
/// `runs[i]` is the run of gate `plan[i]`: the driver runs the gates in plan order.
///
/// The verdict is pass only when every gate of the plan has a run with its name, the run passed, and the gate is not
/// broken, and the plan has at least one gate. An empty plan, a fail, an unknown, a missing run or a broken gate gives
/// fail.
///
/// Source: "the driver reads only pass or fail" (R-0416); "the gates stay blocking" (R-0812); proposal 0007: "The
/// verdict is pass only when every gate of the plan passed; a fail or a missing result gives fail" and "a broken gate
/// makes the verdict fail".
///
/// Decision 0007: an unknown result gives fail. Source: "the driver reads only pass or fail"; proposal 0007 names fail
/// as the expected default.
///
/// Decision 0007: a missing or misplaced result gives fail. A gate of the plan has no result when `runs` is shorter
/// than the plan or when the run at its place names another gate. Source: "a fail or a missing result gives fail".
///
/// Decision 0007: extra runs are ignored. Runs after the last gate of the plan are not read.
///
/// Decision 0007: a kind with no gate fails; an empty plan gives fail. Source: "The verdict is pass only when every
/// gate of the plan passed". The recursion stops at the last gate of the plan, so the empty rest after it does not
/// read as an empty plan.
pub open spec fn spec_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict
    decreases plan.len(),
{
    if plan.len() == 0 {
        Verdict::Fail
    } else if runs.len() == 0 {
        Verdict::Fail
    } else if runs[0].name != plan[0].name {
        Verdict::Fail
    } else if runs[0].result != GateResult::Pass {
        Verdict::Fail
    } else if spec_gate_broken(plan[0], runs[0].control_results) {
        Verdict::Fail
    } else if plan.len() == 1 {
        Verdict::Pass
    } else {
        spec_verdict(plan.drop_first(), runs.drop_first())
    }
}

/// The retry budget of operation kind `kind`: the number of the first line of `[budgets.retries]` that names it, or 0
/// when no line names it. `None` when two lines of the table name the same kind: the core rejects the table, for every
/// kind.
///
/// Source: "pdd.toml sets the number of retries for each kind of operation, in a [budgets.retries] table." (R-0435);
/// decision 0002: "The turn spends its retry budget in pdd.toml; the driver then asks for a split."; proposal 0007:
/// "The retry budget of a kind is the number that `[budgets.retries]` gives it".
///
/// Decision 0007: a kind that the retry table does not name has the default budget of 0 retries. The operation runs
/// once, and its first failure goes to the orchestrator. Source: proposal 0007, "the retry budget of a kind that
/// `[budgets.retries]` does not name"; the owner chose the default 0 in place of a stop.
///
/// Decision 0007: if the retry table names a kind twice, the core rejects the table (`None`, whatever kind is asked
/// for). TOML rejects a repeated key, so the parser should never hand the core such a table; the core checks it
/// anyway. Driver duty: stop before any agent starts when the core rejects the retry table.
pub open spec fn spec_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32>
    decreases budgets.len(),
{
    if two_lines_name_the_same_kind(budgets) {
        None
    } else if budgets.len() == 0 {
        Some(0)
    } else if budgets[0].kind == kind {
        Some(budgets[0].retries)
    } else {
        spec_retry_budget(budgets.drop_first(), kind)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Golden cases. Names and kinds are short byte strings: kind "p" is proof, kind "c" is code; gates "a", "b", "z";
// controls "x", "y".
// ---------------------------------------------------------------------------------------------------------------

// "The driver orders the gates of each kind by `cost_rank`": two gates of kind proof, given in the wrong order, run
// cheap first.
proof fn golden_plan_orders_two_gates_of_one_kind_by_cost_rank() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 30, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![b'p'],
    ) == Some(seq![
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 30, negative_controls: seq![seq![b'x']] },
    ])) by (compute);
}

// "The plan for a kind holds exactly the gates whose `kinds` name it": a gate of kind code is left out of the plan of
// kind proof.
proof fn golden_plan_leaves_out_a_gate_of_another_kind() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] },
        ],
        seq![b'p'],
    ) == Some(seq![
        Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] },
    ])) by (compute);
}

// "The plan for a kind holds exactly the gates whose `kinds` name it": a gate whose kinds are [code, proof] is in the
// plan of kind proof, once.
proof fn golden_plan_keeps_a_gate_that_names_the_kind_second() {
    assert(spec_plan(
        seq![
            Gate {
                name: seq![b'a'],
                kinds: seq![seq![b'c'], seq![b'p']],
                cost_rank: 10,
                negative_controls: seq![seq![b'x']],
            },
        ],
        seq![b'p'],
    ) == Some(seq![
        Gate {
            name: seq![b'a'],
            kinds: seq![seq![b'c'], seq![b'p']],
            cost_rank: 10,
            negative_controls: seq![seq![b'x']],
        },
    ])) by (compute);
}

// Decision 0007: a tie in cost rank runs in the byte order of the names. Gates "z" and "a" with the same cost rank
// run "a" first.
proof fn golden_plan_orders_a_tie_in_cost_rank_by_name() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'z'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![b'p'],
    ) == Some(seq![
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        Gate { name: seq![b'z'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
    ])) by (compute);
}

// Decision 0007: the core rejects a repeated name: two gates of kind proof with the same name "a" give no plan.
proof fn golden_plan_none_when_two_gates_of_the_kind_have_the_same_name() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] },
            Gate {
                name: seq![b'a'],
                kinds: seq![seq![b'c'], seq![b'p']],
                cost_rank: 30,
                negative_controls: seq![seq![b'y']],
            },
        ],
        seq![b'p'],
    ) == None::<Seq<Gate>>) by (compute);
}

// Decision 0007: names are unique across all gate files: two gates with the same name "a", of which only the first
// names kind proof, give no plan of kind proof.
proof fn golden_plan_none_when_two_gates_of_different_kinds_have_the_same_name() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 20, negative_controls: seq![seq![b'y']] },
        ],
        seq![b'p'],
    ) == None::<Seq<Gate>>) by (compute);
}

// Decision 0007: the core rejects a repeated name for every kind: two gates of kind code with the same name "a" also
// give no plan of kind proof, which neither of them names.
proof fn golden_plan_none_when_two_gates_of_another_kind_have_the_same_name() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 20, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 30, negative_controls: seq![seq![b'y']] },
        ],
        seq![b'p'],
    ) == None::<Seq<Gate>>) by (compute);
}

// "The verdict is pass only when every gate of the plan passed": two gates that pass, each with a control that failed
// it, give pass.
proof fn golden_verdict_passes_when_every_gate_passed() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'y']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
            GateRun { name: seq![b'b'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Pass) by (compute);
}

// "a fail or a missing result gives fail": the second gate fails, so the verdict is fail.
proof fn golden_verdict_fails_when_a_gate_fails() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'y']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
            GateRun { name: seq![b'b'], result: GateResult::Fail, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Fail) by (compute);
}

// "a fail or a missing result gives fail": the second gate of the plan has no run, so the verdict is fail.
proof fn golden_verdict_fails_when_a_result_is_missing() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'y']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Fail) by (compute);
}

// "a fail or a missing result gives fail": the run at the place of gate "a" names gate "b", so "a" has no result.
proof fn golden_verdict_fails_when_the_run_names_another_gate() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![
            GateRun { name: seq![b'b'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Fail) by (compute);
}

// Decision 0007: an unknown result gives fail.
proof fn golden_verdict_fails_when_a_gate_is_unknown() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Unknown, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Fail) by (compute);
}

// "a broken gate makes the verdict fail": the gate passed, but it accepted its negative control.
proof fn golden_verdict_fails_when_a_passing_gate_is_broken() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Pass] },
        ],
    ) == Verdict::Fail) by (compute);
}

// Decision 0007: a kind with no gate fails: an empty plan gives fail.
proof fn golden_verdict_fails_an_empty_plan() {
    assert(spec_verdict(Seq::<Gate>::empty(), Seq::<GateRun>::empty()) == Verdict::Fail) by (compute);
}

// Decision 0007: an empty plan gives fail, also when the driver hands over runs.
proof fn golden_verdict_fails_an_empty_plan_with_runs() {
    assert(spec_verdict(
        Seq::<Gate>::empty(),
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Fail) by (compute);
}

// "The verdict is pass only when every gate of the plan passed": a plan of one gate that passed, with a control that
// failed it, gives pass. The empty rest of the plan after its last gate is not an empty plan.
proof fn golden_verdict_passes_a_one_gate_plan_that_passed() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
        ],
    ) == Verdict::Pass) by (compute);
}

// Decision 0007: extra runs are ignored: a run after the last gate of the plan does not change a pass.
proof fn golden_verdict_ignores_a_run_after_the_last_gate() {
    assert(spec_verdict(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        ],
        seq![
            GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] },
            GateRun { name: seq![b'z'], result: GateResult::Fail, control_results: Seq::<GateResult>::empty() },
        ],
    ) == Verdict::Pass) by (compute);
}

// "A gate with no negative control ... is broken" / "A gate file and at least one negative control".
proof fn golden_gate_broken_when_it_has_no_negative_control() {
    assert(spec_gate_broken(
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: Seq::<Seq<u8>>::empty() },
        Seq::<GateResult>::empty(),
    )) by (compute);
}

// "A gate that accepts a negative control is broken, whatever it says about real work.": the second of two controls
// passed the gate.
proof fn golden_gate_broken_when_it_accepted_a_control() {
    assert(spec_gate_broken(
        Gate {
            name: seq![b'a'],
            kinds: seq![seq![b'p']],
            cost_rank: 10,
            negative_controls: seq![seq![b'x'], seq![b'y']],
        },
        seq![GateResult::Fail, GateResult::Pass],
    )) by (compute);
}

// "the control must fail the gate": every control failed the gate, so the gate is not broken.
proof fn golden_gate_not_broken_when_every_control_failed_it() {
    assert(!spec_gate_broken(
        Gate {
            name: seq![b'a'],
            kinds: seq![seq![b'p']],
            cost_rank: 10,
            negative_controls: seq![seq![b'x'], seq![b'y']],
        },
        seq![GateResult::Fail, GateResult::Fail],
    )) by (compute);
}

// Decision 0007: a negative control that gives unknown leaves the gate broken.
proof fn golden_gate_broken_when_a_control_is_unknown() {
    assert(spec_gate_broken(
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        seq![GateResult::Unknown],
    )) by (compute);
}

// Decision 0007: a negative control with no result leaves the gate broken: control "y" has no result.
proof fn golden_gate_broken_when_a_control_result_is_missing() {
    assert(spec_gate_broken(
        Gate {
            name: seq![b'a'],
            kinds: seq![seq![b'p']],
            cost_rank: 10,
            negative_controls: seq![seq![b'x'], seq![b'y']],
        },
        seq![GateResult::Fail],
    )) by (compute);
}

// "[budgets.retries] code = 2 proof = 5": the kind proof has a budget of 5.
proof fn golden_retry_budget_of_a_kind_in_the_table() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 5 },
        ],
        seq![b'p'],
    ) == Some(5u32)) by (compute);
}

// "[budgets.retries] code = 2 proof = 5": the kind code has a budget of 2.
proof fn golden_retry_budget_of_the_first_kind_in_the_table() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 5 },
        ],
        seq![b'c'],
    ) == Some(2u32)) by (compute);
}

// Decision 0007: a kind that the retry table does not name has the default budget of 0 retries: kind "m" gets 0.
proof fn golden_retry_budget_zero_for_a_kind_not_in_the_table() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 5 },
        ],
        seq![b'm'],
    ) == Some(0u32)) by (compute);
}

// Decision 0007: the default budget of 0 retries holds also for an empty table.
proof fn golden_retry_budget_zero_for_an_empty_table() {
    assert(spec_retry_budget(Seq::<RetryBudget>::empty(), seq![b'p']) == Some(0u32)) by (compute);
}

// Decision 0007: the core rejects a table that names a kind twice: "proof = 5" and "proof = 7" give no budget for
// kind proof.
proof fn golden_retry_budget_none_when_the_table_names_the_kind_twice() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'p'], retries: 5 },
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 7 },
        ],
        seq![b'p'],
    ) == None::<u32>) by (compute);
}

// Decision 0007: the core rejects the table for every kind: a table that names proof twice gives no budget for kind
// code either.
proof fn golden_retry_budget_none_for_every_kind_when_the_table_names_a_kind_twice() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'p'], retries: 5 },
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 7 },
        ],
        seq![b'c'],
    ) == None::<u32>) by (compute);
}

} // verus!
