// pdd-mutant: unit_loop/agent_send_back_without_rounds_gets_one_round_for_the_new_text
// pdd-input: (5u32, LoopUnit { stage: Stage::StatementReview, text: 7u64, approved: false, rounds_left: 0u32, send_backs_left: 2u32 }, Outcome::ChangeStatements { text: 7u64, by: Sender::Agent })
// pdd-idea: When no round is left, an agent that sends the statements back gets one round, so that the new text can be attacked.
// pdd-why-wrong: "An agent gives no new attack rounds. The rounds that are left stay."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is StatementReview && u.rounds_left == 0 && !u.approved && u.send_backs_left > 0
        && o == (Outcome::ChangeStatements { text: u.text, by: Sender::Agent }) {
        LoopUnit { stage: Stage::Statements, rounds_left: 1, send_backs_left: (u.send_backs_left - 1) as u32, ..u }
    } else {
        spec_after(limit, u, o)
    }
}
