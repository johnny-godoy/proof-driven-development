// pdd-mutant: machine/late_result_file_on_gating_rechecks_schema
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::ResultFileWritten, all_false())
// pdd-idea: A late "result file written" on Gating is checked again and an invalid schema stops the operation.
// pdd-why-wrong: source/decision-0004.md, table: "Any other event that no row lists for Ready, Running, Gating or Blocked, except \"an upstream statement reopens\" | Error | Ignored"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::ResultFileWritten) => if f.schema_valid { spec_step(op, ev, f) } else { error(op) },
        _ => spec_step(op, ev, f),
    }
}
