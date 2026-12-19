// The spec of the gate plan (unit 3).
//
// Source: `docs/method.md` at commit f0cddff61fa0960351b840cf38e5a6e3c682df2e, decision 0002, and the accepted proposal
// `proposals/0007-gate-plan.md`.
//
// Four functions are under mutation: `spec_plan`, `spec_verdict`, `spec_gate_broken` and `spec_retry_budget`.
// Four small helpers are not under mutation, because the plan needs them and a `spec_` function cannot hold them
// without changing its output: `names_kind`, `name_before`, `insert_by_cost_rank` and
// `two_gates_of_the_kind_share_a_name`.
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
/// OPEN: `when` (for example `every-commit`) is left out, so it does not filter the plan in this unit. Source:
/// "whether the `when` field (for example `every-commit`) filters the plan in this unit or in a later one." The
/// simplest reading is that the plan of a kind holds every gate whose `kinds` name it (proposal 0007: "The plan for a
/// kind holds exactly the gates whose `kinds` name it"), and that `when` is for a later unit.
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
/// OPEN: the results of the gate self-test come with each gate run, so that the verdict can see a broken gate.
/// Source: "A gate with no negative control, or with a control that it accepted, is broken, and a broken gate makes
/// the verdict fail" (proposal 0007). The source does not say how the verdict gets the self-test results; carrying
/// them in the run is the simplest form.
///
/// Driver duty: the control results come from a run of the controls through the current version of the gate. The
/// method says "Run them through the gates on every change of the gates"; the core matches results to controls by
/// position only, and cannot see a stale result.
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
/// OPEN: two gates with the same `cost_rank` run in the byte order of their names. Source: "The driver orders the
/// gates of each kind by `cost_rank`" (R-0475), which does not order a tie; proposal 0007 names "by name" as the
/// expected default.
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

/// Helper, not under mutation: whether two gates of `gates` whose `kinds` name `kind` have the same name.
/// A gate that is in `gates` twice counts as two gates with the same name.
pub open spec fn two_gates_of_the_kind_share_a_name(gates: Seq<Gate>, kind: Seq<u8>) -> bool
    decreases gates.len(),
{
    if gates.len() < 2 {
        false
    } else if !names_kind(gates[0].kinds, kind) {
        two_gates_of_the_kind_share_a_name(gates.drop_first(), kind)
    } else if names_kind(gates[1].kinds, kind) && gates[0].name == gates[1].name {
        true
    } else {
        two_gates_of_the_kind_share_a_name(gates.remove(1), kind) || two_gates_of_the_kind_share_a_name(
            gates.drop_first(),
            kind,
        )
    }
}

/// The gates that run for operation kind `kind`, in the order they run: every gate whose `kinds` name `kind`, each
/// once, ordered by `cost_rank` and then by name. A gate of another kind is left out. `None` when two gates whose
/// `kinds` name `kind` have the same name.
///
/// Source: "The driver orders the gates of each kind by `cost_rank`" (R-0475); "Run the cheap gates first." (R-0633);
/// proposal 0007: "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by
/// `cost_rank`".
///
/// OPEN: the plan lists every gate of the kind; it does not stop at the first fail. Source: "whether the plan stops
/// at the first fail, to save the cost of the later gates, or runs every gate and reports all failures", and the
/// gatekeeper row: "Runs every gate". The plan is the list of gates; whether the driver runs the later gates after a
/// fail does not change the verdict, because one fail already gives fail (see `spec_verdict`).
///
/// OPEN: a gate whose `kinds` names the kind twice is in the plan once.
///
/// OPEN: two gates whose `kinds` name the kind and that have the same name give no plan (`None`). Source: proposal 0007,
/// "The plan for a kind holds exactly the gates whose `kinds` name it, each once". Two such gates may differ in cost
/// rank or controls, so a plan could hold both; the reason for `None` is that statements without a helper cannot count
/// copies of a gate, and with two gates of one name a wrong plan (one of them twice, the other not at all) met every
/// statement. `None` keeps the plan fixed by the statements. Two gates with the same name where only one names the
/// kind give a plan, because only that one is in it.
///
/// The `None` appears only when the plan of that kind is asked for. Driver duty: ask for the plan of every kind in
/// `pdd.toml` when it starts, and stop before any agent starts if one is `None`, as for a file that fails its schema.
/// Whether names must also be unique across all kinds, so that the driver can find the gate file of a plan entry by
/// its name, is a question for the owner (questionnaire 0007).
pub open spec fn spec_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>>
    decreases gates.len(),
{
    if two_gates_of_the_kind_share_a_name(gates, kind) {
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
/// OPEN: a control that gave `Unknown` counts as not rejected, so the gate is broken. Source: "require each one to be
/// rejected", and "the control must fail the gate". Only `Fail` is a rejection.
///
/// OPEN: a control with no result (fewer or more results than controls) makes the gate broken. Source: "Run them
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
/// broken. A fail, an unknown, a missing run or a broken gate gives fail.
///
/// Source: "the driver reads only pass or fail" (R-0416); "the gates stay blocking" (R-0812); proposal 0007: "The
/// verdict is pass only when every gate of the plan passed; a fail or a missing result gives fail" and "a broken gate
/// makes the verdict fail".
///
/// OPEN: an `Unknown` result gives fail. Source: "the driver reads only pass or fail"; proposal 0007 names fail as the
/// expected default.
///
/// OPEN: a gate of the plan has no result when `runs` is shorter than the plan or when the run at its place names
/// another gate; both give fail. Runs after the last gate of the plan are not read. Source: "a fail or a missing
/// result gives fail".
///
/// OPEN: an empty plan (a kind that no gate names) gives pass, because every gate of the plan passed. Source: "The
/// verdict is pass only when every gate of the plan passed". The other reading, fail, would stop a kind that has no
/// gate yet; the schema check of `pdd.toml` and the gate files is the place to require at least one gate per kind.
pub open spec fn spec_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict
    decreases plan.len(),
{
    if plan.len() == 0 {
        Verdict::Pass
    } else if runs.len() == 0 {
        Verdict::Fail
    } else if runs[0].name != plan[0].name {
        Verdict::Fail
    } else if runs[0].result != GateResult::Pass {
        Verdict::Fail
    } else if spec_gate_broken(plan[0], runs[0].control_results) {
        Verdict::Fail
    } else {
        spec_verdict(plan.drop_first(), runs.drop_first())
    }
}

/// The retry budget of operation kind `kind`: the number that `[budgets.retries]` gives it, or `None` when the table
/// does not name the kind.
///
/// Source: "pdd.toml sets the number of retries for each kind of operation, in a [budgets.retries] table." (R-0435);
/// decision 0002: "The turn spends its retry budget in pdd.toml; the driver then asks for a split."; proposal 0007:
/// "The retry budget of a kind is the number that `[budgets.retries]` gives it".
///
/// OPEN: a kind that the table does not name has no budget (`None`), and the driver stops before any agent starts,
/// as for a file that fails its schema. Source: proposal 0007, "the retry budget of a kind that `[budgets.retries]`
/// does not name (the expected default: the driver stops before any agent starts...)".
///
/// OPEN: if the table names a kind twice, the first line counts. TOML rejects a repeated key, so the parser never
/// hands the core such a table.
pub open spec fn spec_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32>
    decreases budgets.len(),
{
    if budgets.len() == 0 {
        None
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

// OPEN tie: "The driver orders the gates of each kind by `cost_rank`" does not order a tie; by name is the default.
// Gates "z" and "a" with the same cost rank run "a" first.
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

// OPEN same name: "each once": two gates of kind proof with the same name "a" give no plan.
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

// OPEN same name: two gates with the same name "a", of which only the first names kind proof: the plan of kind proof
// holds that one.
proof fn golden_plan_some_when_only_one_of_two_gates_with_the_same_name_names_the_kind() {
    assert(spec_plan(
        seq![
            Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
            Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 20, negative_controls: seq![seq![b'y']] },
        ],
        seq![b'p'],
    ) == Some(seq![
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
    ])) by (compute);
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

// OPEN unknown: "the driver reads only pass or fail": an unknown result gives fail.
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

// OPEN empty plan: "The verdict is pass only when every gate of the plan passed": with no gate, every gate passed.
proof fn golden_verdict_passes_an_empty_plan() {
    assert(spec_verdict(Seq::<Gate>::empty(), Seq::<GateRun>::empty()) == Verdict::Pass) by (compute);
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

// OPEN unknown control: "require each one to be rejected": a control that gave unknown was not rejected.
proof fn golden_gate_broken_when_a_control_is_unknown() {
    assert(spec_gate_broken(
        Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] },
        seq![GateResult::Unknown],
    )) by (compute);
}

// OPEN missing control result: "Run them through the gates ... and require each one to be rejected": control "y"
// has no result.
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

// OPEN missing budget: "the retry budget of a kind that `[budgets.retries]` does not name": kind "m" has none.
proof fn golden_retry_budget_none_for_a_kind_not_in_the_table() {
    assert(spec_retry_budget(
        seq![
            RetryBudget { kind: seq![b'c'], retries: 2 },
            RetryBudget { kind: seq![b'p'], retries: 5 },
        ],
        seq![b'm'],
    ) == None::<u32>) by (compute);
}

} // verus!
