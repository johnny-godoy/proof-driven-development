// pdd-mutant: machine/r04
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::AllGatesPass, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: false, repair_valid: true })
// pdd-idea: With review findings that have no disposition the operation stays Gating but the driver merges, releases successors and re-solves.
// pdd-why-wrong: Row "Gating | All gates pass | Every review finding has a disposition | Done | Merge, release successors, re-solve": merging applies only under that guard.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Gating && ev == Event::AllGatesPass && !f.every_finding_disposed {
        StepResult { op: op, action: Action::MergeReleaseSuccessorsResolve }
    } else {
        spec_step(op, ev, f)
    }
}
