// Two whole-input facts about the operation state machine, checked by Verus.
//
// 1. The statements determine the spec: an output that satisfies all ten statements at an input is the spec's output
//    there. So every one-step mutant that differs from the spec at some input is rejected by some statement at that
//    input, and any implementation that ensures the statements equals spec_step on every input.
// 2. Proven equivalent mutants, if any (docs/method.md, "Classify every mutant that the tests do not kill"). Each is a
//    mechanical mutant of scripts/mutate_spec.py, copied here under its name, with a proof that it equals spec_step on
//    every input. scripts/run_mutants.py checks that each copy still matches the mutant it generates.
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::statements::*;

verus! {

proof fn statements_determine_spec(op: Op, ev: Event, f: Facts, out: StepResult)
    requires
        planned_becomes_ready_when_predecessors_done(op, ev, f, out) &&
        ready_starts_running_when_capacity_free(op, ev, f, out) &&
        running_moves_to_gating_when_result_valid(op, ev, f, out) &&
        running_blocks_on_need_info_or_timeout(op, ev, f, out) &&
        unlisted_events_ignored_except_reopen_on_active_states(op, ev, f, out) &&
        gating_becomes_done_when_gates_pass(op, ev, f, out) &&
        failed_gate_retries_or_blocks(op, ev, f, out) &&
        blocked_returns_to_ready_on_valid_repair(op, ev, f, out) &&
        done_returns_to_planned_when_statement_reopens(op, ev, f, out) &&
        removal_cancels_any_live_operation(op, ev, f, out),
    ensures
        out == spec_step(op, ev, f),
{
}

} // verus!
