// pdd-mutant: gate_plan/verdict_passes_an_empty_plan
// pdd-input: (Seq::<Gate>::empty(), Seq::<GateRun>::empty())
// pdd-idea: A kind with no gate passes, because every gate of its empty plan passed.
// pdd-why-wrong: decision 0007: "A kind with no gate fails: Yes. An empty plan gives fail."
pub open spec fn mutant_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict {
    if plan.len() == 0 { Verdict::Pass } else { spec_verdict(plan, runs) }
}
