//! Spec of the loop of one unit (unit 7): which work comes next, and what a result changes.
//!
//! Source: proposals/0014-full-loop-in-the-driver.md (accepted), "The steps of a unit" and section 2, "Who decides the
//! next step", with its four rules:
//! - R1: "No code is written before a whole attack round had no survivor."
//! - R2: "A unit is finished only when you approved every statement, and the approved text is the text that the code
//!   was proved against."
//! - R3: "A changed statement sends the unit back to the attack."
//! - R4: "The loop always ends: with a finished unit, or with a question for you."
//! decisions/0011-full-loop.md (D11) and decisions/0012-code-may-start-before-approval.md (D12) rank above the
//! proposal, and so does decisions/0013-next-step-of-a-unit.md (D13), which answers the choices of this unit.
//! Method: docs/method.md at commit f0cddff61fa0960351b840cf38e5a6e3c682df2e.
//!
//! The first review and the red team of this unit changed it: reports/2026-12-25-unit7.md names their findings.
//!
//! The requirements step comes before this loop: a unit enters it when its requirements are confirmed or its source is
//! named.
//!
//! How the driver uses it: it stores one `LoopUnit` for each unit, from `spec_new_unit`. It asks `spec_next_work` what
//! to start. When the operation of that work is Done (its gates passed), or the owner decided something, it hands the
//! outcome to `spec_after` and stores the new value. The retries, the time limit and the questions of one operation
//! stay with the operation state machine (unit 1): a session that cannot finish blocks its operation, and that is a
//! question for the owner too.
//!
//! Driver duties that the core cannot check:
//! - T1, a text number names one hand-in: the driver counts them up from 1. The number belongs to the spec and the
//!   statements together, and a hand-in with the same words as an older one gets a new number too. The core takes only
//!   a larger one.
//! - T2, an outcome is true. `RoundDone { survivors: false }` comes only after a whole round: the mechanical mutants, a
//!   new red team and every earlier mutant, without those that are proved equal to the spec. `Approved` comes only when
//!   the owner approved every statement of that text and that text is in the branch that the owner merges into (D11).
//!   `BranchChecked` comes only when all gates passed on the whole branch, on top of that merge.
//! - T3, an outcome comes from the live work, once: the event filter (unit 4) drops the result of an older session, and
//!   an answer of the owner carries the block or the page that it answers. `SpecDone` names no text, so the core cannot
//!   tell an old one.
//! - T4, the sender is true. `Sender::Owner` comes only from an answer of the owner. `Sender::Agent` comes only from an
//!   open finding of a reviewer or a failed check of the whole branch, and only when `agent_may` allows it at the
//!   moment the finding arrives: the owner may have approved the text during the review. Else the finding is a question
//!   for the owner, and so is a session that cannot finish. `MoreRounds` and `Approved` come from the owner alone. R4
//!   rests on this.
//! - T5, an answer of the owner never gets lost. `ChangeStatements` and `ChangeSpec` of the owner count when their text
//!   is the current one, and `RedoCode` when the unit is also in the code step or later. The driver tests that, and
//!   does not compare the units: an answer that counts can leave the unit equal, when it is at that stage already. An
//!   answer that counts stops the session that works, except that a reason for the statements does not stop the spec
//!   writer. The driver keeps each reason until the session that it is for has read it. An answer that does not count
//!   (it is about an older text, an agent sent the unit back while the owner approved, or the owner wants other code
//!   while the unit is before the code step) is not dropped in silence: the driver says so and asks again when the unit
//!   is there. The reason of an agent goes to the session in the same way.
//! - T6, old work goes away: when the statements or the spec change, the driver takes the code and its proof out of the
//!   branch of the unit, also when they were merged before, so that a statement writer finds no code there. After
//!   `RedoCode` the code stays, and the implementer changes it. The driver never deletes a mutant, because every later
//!   round needs all of them (T2). A position that must not see them gets a folder without them. After a change of the
//!   spec, a mutant that does not fit the new spec any more is reported, not dropped in silence.
//! - T7, the marks: after the statement review the driver marks the statements `provisional`, after the approval and
//!   the merge `frozen`, and after a change `red`.
//! - T8, the number of allowed rounds is at least 1. The driver refuses 0 in `pdd.toml`.
//! - T9, an ignored outcome: when `spec_after` gives the same value for the outcome of the work that was named, the
//!   driver made an error, and it stops the unit with a message.
//! - T10, the stored value is one that `spec_after` gave. The proofs in complete.rs are about such values only, so the
//!   driver detects a change of its file by others (own_writes.rs) before it uses the value.
use vstd::prelude::*;

verus! {

/// Where a unit is. One value for each step 2 to 9 of the table "The steps of a unit", and `Done`.
pub enum Stage {
    Spec,
    Statements,
    Attack,
    Kill,
    StatementReview,
    Code,
    CodeReview,
    BranchCheck,
    Done,
}

/// What the driver keeps for one unit.
pub struct LoopUnit {
    pub stage: Stage,
    /// The number of the text that the unit works on (T1), and 0 before the first statements.
    pub text: u64,
    /// The owner approved every statement of `text` and merged them.
    pub approved: bool,
    /// The attack rounds that may still start before the driver asks the owner.
    pub rounds_left: u32,
    /// How often an agent may still send the unit back before the driver asks the owner (D13).
    pub send_backs_left: u32,
}

/// Who sends a unit back.
pub enum Sender {
    Owner,
    Agent,
}

/// What happened. The first seven are steps that passed. The next three send the unit back, and the last two come from
/// the owner alone (T4).
pub enum Outcome {
    /// Step 2 passed.
    SpecDone,
    /// Step 3 or step 5 passed, and this is the text now. A kill that changes no statement, because each survivor is
    /// proved equal to the spec, hands in a new number too (T1).
    NewText { text: u64 },
    /// One round of step 4 ended on this text. "Survivors are allowed: they are the result."
    RoundDone { text: u64, survivors: bool },
    /// Step 6 passed for this text: every finding is decided.
    StatementsReviewed { text: u64 },
    /// Step 7 passed: the code is proved against this text.
    CodeDone { text: u64 },
    /// Step 8 passed for the code of this text: every finding is decided.
    CodeReviewed { text: u64 },
    /// Step 9 passed: all gates pass on the whole branch.
    BranchChecked { text: u64 },
    /// The statements of this text are rejected or must change: "the unit goes back to step 3 with your reason".
    ChangeStatements { text: u64, by: Sender },
    /// The spec of this text must change.
    ChangeSpec { text: u64, by: Sender },
    /// The code for this text must change, and the statements stay.
    RedoCode { text: u64, by: Sender },
    /// The owner approved every statement of this text and merged it (T2).
    Approved { text: u64 },
    /// The owner lets the unit go on with this text after the last allowed round.
    MoreRounds { text: u64 },
}

/// The work that the driver does next for the unit.
pub enum Work {
    WriteSpec,
    WriteStatements,
    AttackStatements,
    KillSurvivors,
    ReviewStatements,
    WriteCode,
    ReviewCode,
    /// "All gates pass on the whole branch, and the approved statements are in your branch."
    CheckBranch,
    /// No work: the allowed rounds are used, and the owner decides (`MoreRounds`, `ChangeStatements` or `ChangeSpec`).
    AskAfterLastRound,
    /// No work: only the approval of the statements is missing before the last check.
    WaitForApproval,
    /// "Then you merge the code."
    Finished,
}

/// What an agent may do with a finding, without the owner (D13).
pub enum AgentMay {
    /// Every finding is a question for the owner.
    AskOnly,
    /// `RedoCode`. Only the owner changes the statements: they are approved, or no attack round is left.
    RedoCode,
    /// `ChangeStatements` and `ChangeSpec`. In the code review also `RedoCode`; before it there is no code.
    SendBack,
}

/// The next work, whether the page with the statements waits for the owner at the same time (D12), and what an agent
/// may do with a finding.
pub struct Next {
    pub work: Work,
    pub approval_open: bool,
    pub agent_may: AgentMay,
}

/// A unit that enters the loop, when `limit` attack rounds are allowed. D13: an agent may send it back twice.
pub open spec fn spec_new_unit(limit: u32) -> LoopUnit {
    LoopUnit { stage: Stage::Spec, text: 0, approved: false, rounds_left: limit, send_backs_left: 2 }
}

/// What comes next for a unit.
///
/// - Attack and kill: "The driver stops and asks you after five rounds, because a unit that still has survivors then is
///   probably too big." D13: the driver asks right after the last round, before it kills the survivors of that round,
///   because a kill without a new round after it shows nothing.
/// - D12: the code starts without the approval, so the page is open from the code step on, beside the work.
/// - R2: the last check needs the approval, because "the approved statements are in your branch".
/// - D13: "An agent may send it back, but at most twice, and then it asks me." Only a review and the last check have
///   findings. Readings: what the owner approved, an agent does not change, and without an attack round left it changes
///   only the code.
pub open spec fn spec_next_work(u: LoopUnit) -> Next {
    match u.stage {
        Stage::Spec => Next { work: Work::WriteSpec, approval_open: false, agent_may: AgentMay::AskOnly },
        Stage::Statements => Next { work: Work::WriteStatements, approval_open: false, agent_may: AgentMay::AskOnly },
        Stage::Attack => if u.rounds_left > 0 {
            Next { work: Work::AttackStatements, approval_open: false, agent_may: AgentMay::AskOnly }
        } else {
            Next { work: Work::AskAfterLastRound, approval_open: false, agent_may: AgentMay::AskOnly }
        },
        Stage::Kill => if u.rounds_left > 0 {
            Next { work: Work::KillSurvivors, approval_open: false, agent_may: AgentMay::AskOnly }
        } else {
            Next { work: Work::AskAfterLastRound, approval_open: false, agent_may: AgentMay::AskOnly }
        },
        Stage::StatementReview => Next {
            work: Work::ReviewStatements,
            approval_open: false,
            agent_may: if u.send_backs_left > 0 && u.rounds_left > 0 && !u.approved {
                AgentMay::SendBack
            } else {
                AgentMay::AskOnly
            },
        },
        Stage::Code => Next { work: Work::WriteCode, approval_open: !u.approved, agent_may: AgentMay::AskOnly },
        Stage::CodeReview => Next {
            work: Work::ReviewCode,
            approval_open: !u.approved,
            agent_may: if u.send_backs_left == 0 {
                AgentMay::AskOnly
            } else if u.approved || u.rounds_left == 0 {
                AgentMay::RedoCode
            } else {
                AgentMay::SendBack
            },
        },
        Stage::BranchCheck => if u.approved {
            Next {
                work: Work::CheckBranch,
                approval_open: false,
                agent_may: if u.send_backs_left > 0 { AgentMay::RedoCode } else { AgentMay::AskOnly },
            }
        } else {
            Next { work: Work::WaitForApproval, approval_open: true, agent_may: AgentMay::AskOnly }
        },
        Stage::Done => Next { work: Work::Finished, approval_open: false, agent_may: AgentMay::AskOnly },
    }
}

/// The unit after an outcome. `limit` is the number of attack rounds that the owner allows now; it counts only where
/// the rounds start again, so a change of the number in `pdd.toml` does not touch the rounds that a unit has left
/// (reading). An outcome that does not fit the stage, or that is about another text, changes nothing.
///
/// - `NewText`: R3. Every new text goes to the attack, and the approval does not carry over. "After a kill, a new red
///   team attacks again." Only a larger number counts, so no late approval or result can fit a later text by chance.
/// - `RoundDone`: each round counts. "The loop ends when a whole round has no survivor": only then the statements are
///   reviewed, and only after that review the code starts (R1).
/// - `Approved`: counts from the end of the statement review on, and only for the text that the unit works on (R2). The
///   page opens only then, so no approval comes before.
/// - `BranchChecked`: finishes the unit, and only with the approval (R2).
/// - `ChangeStatements`: "the unit goes back to step 3 with your reason, and the code that was built on it starts
///   again." D12 says "back to the attack": the changed statements go there next. In the spec stage the stage stays,
///   because new statements follow anyway, but the rounds start again as for every such change. D13: the owner can send
///   back a finished unit too. The same holds for `ChangeSpec`.
/// - `RedoCode`: D13: the statements did not change, so the approval stays. Reading: the rounds stay too, and the
///   answer counts from the code step on. A fault that the statements allow is not a case for it: the method wants "a
///   statement that excludes the fault", which is `ChangeStatements`.
/// - By an agent: only from a review or the last check (which runs only after the approval), only while it has a
///   send-back left, and it uses one. Readings: the rounds do not start again; without a round left it cannot change
///   the statements, because nobody would attack the new ones ("Ask at once"); and an approved text goes back only for
///   its code. After the owner sent the unit back, an agent has two again, because the owner has just looked at the
///   unit.
/// - `MoreRounds`: D13: the owner allows as many rounds again. Reading: the send-backs of an agent stay as they are.
pub open spec fn spec_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::SpecDone => if u.stage is Spec {
            LoopUnit { stage: Stage::Statements, ..u }
        } else {
            u
        },
        Outcome::NewText { text } => {
            if (u.stage is Statements || (u.stage is Kill && u.rounds_left > 0)) && text > u.text {
                LoopUnit { stage: Stage::Attack, text, approved: false, ..u }
            } else {
                u
            }
        },
        Outcome::RoundDone { text, survivors } => if u.stage is Attack && u.rounds_left > 0 && text == u.text {
            LoopUnit {
                stage: if survivors { Stage::Kill } else { Stage::StatementReview },
                rounds_left: (u.rounds_left - 1) as u32,
                ..u
            }
        } else {
            u
        },
        Outcome::StatementsReviewed { text } => if u.stage is StatementReview && text == u.text {
            LoopUnit { stage: Stage::Code, ..u }
        } else {
            u
        },
        Outcome::CodeDone { text } => if u.stage is Code && text == u.text {
            LoopUnit { stage: Stage::CodeReview, ..u }
        } else {
            u
        },
        Outcome::CodeReviewed { text } => if u.stage is CodeReview && text == u.text {
            LoopUnit { stage: Stage::BranchCheck, ..u }
        } else {
            u
        },
        Outcome::BranchChecked { text } => if u.stage is BranchCheck && u.approved && text == u.text {
            LoopUnit { stage: Stage::Done, ..u }
        } else {
            u
        },
        Outcome::ChangeStatements { text, by } => {
            if text != u.text {
                u
            } else if by is Owner {
                LoopUnit {
                    stage: if u.stage is Spec { Stage::Spec } else { Stage::Statements },
                    text: u.text,
                    approved: false,
                    rounds_left: limit,
                    send_backs_left: 2,
                }
            } else if u.approved || u.send_backs_left == 0 || u.rounds_left == 0 {
                u
            } else if u.stage is StatementReview || u.stage is CodeReview {
                LoopUnit {
                    stage: Stage::Statements,
                    text: u.text,
                    approved: false,
                    rounds_left: u.rounds_left,
                    send_backs_left: (u.send_backs_left - 1) as u32,
                }
            } else {
                u
            }
        },
        Outcome::ChangeSpec { text, by } => {
            if text != u.text {
                u
            } else if by is Owner {
                LoopUnit {
                    stage: Stage::Spec,
                    text: u.text,
                    approved: false,
                    rounds_left: limit,
                    send_backs_left: 2,
                }
            } else if u.approved || u.send_backs_left == 0 || u.rounds_left == 0 {
                u
            } else if u.stage is StatementReview || u.stage is CodeReview {
                LoopUnit {
                    stage: Stage::Spec,
                    text: u.text,
                    approved: false,
                    rounds_left: u.rounds_left,
                    send_backs_left: (u.send_backs_left - 1) as u32,
                }
            } else {
                u
            }
        },
        Outcome::RedoCode { text, by } => {
            if text != u.text {
                u
            } else if by is Owner {
                if u.stage is Code || u.stage is CodeReview || u.stage is BranchCheck || u.stage is Done {
                    LoopUnit { stage: Stage::Code, send_backs_left: 2, ..u }
                } else {
                    u
                }
            } else if (u.stage is CodeReview || (u.stage is BranchCheck && u.approved)) && u.send_backs_left > 0 {
                LoopUnit { stage: Stage::Code, send_backs_left: (u.send_backs_left - 1) as u32, ..u }
            } else {
                u
            }
        },
        Outcome::Approved { text } => {
            if (u.stage is Code || u.stage is CodeReview || u.stage is BranchCheck) && text == u.text {
                LoopUnit { approved: true, ..u }
            } else {
                u
            }
        },
        Outcome::MoreRounds { text } => {
            if (u.stage is Attack || u.stage is Kill) && u.rounds_left == 0 && text == u.text {
                LoopUnit { rounds_left: limit, ..u }
            } else {
                u
            }
        },
    }
}

/// A short form for the golden cases: a unit that an agent did not send back yet.
pub open spec fn at(stage: Stage, text: u64, approved: bool, rounds_left: u32) -> LoopUnit {
    LoopUnit { stage: stage, text: text, approved: approved, rounds_left: rounds_left, send_backs_left: 2 }
}

/// The same unit with another number of send-backs left.
pub open spec fn with_send_backs(u: LoopUnit, n: u32) -> LoopUnit {
    LoopUnit { send_backs_left: n, ..u }
}

// ---- Golden cases: spec_new_unit and spec_next_work ----

// "The driver stops and asks you after five rounds"; decision 0011: "Five rounds, then ask."
proof fn golden_new_unit_has_all_rounds_and_no_approval() {
    assert(spec_new_unit(5) == at(Stage::Spec, 0, false, 5));
}

// Table "The steps of a unit", steps 2 and 3. Without rounds left these steps go on.
proof fn golden_unit_starts_with_the_spec_and_then_the_statements() {
    assert(spec_next_work(at(Stage::Spec, 0, false, 5))
        == Next { work: Work::WriteSpec, approval_open: false, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::Statements, 0, false, 0))
        == Next { work: Work::WriteStatements, approval_open: false, agent_may: AgentMay::AskOnly });
}

// "Steps 4 and 5 repeat." "The driver stops and asks you after five rounds".
proof fn golden_attack_and_kill_go_on_while_rounds_are_left() {
    assert(spec_next_work(at(Stage::Attack, 7, false, 1))
        == Next { work: Work::AttackStatements, approval_open: false, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::Attack, 7, false, 0))
        == Next { work: Work::AskAfterLastRound, approval_open: false, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::Kill, 7, false, 1))
        == Next { work: Work::KillSurvivors, approval_open: false, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::Kill, 7, false, 0))
        == Next { work: Work::AskAfterLastRound, approval_open: false, agent_may: AgentMay::AskOnly });
}

// Only a survivor makes the driver ask after the last round.
proof fn golden_last_round_without_a_survivor_goes_on_to_the_review() {
    assert(spec_next_work(at(Stage::StatementReview, 7, false, 0))
        == Next { work: Work::ReviewStatements, approval_open: false, agent_may: AgentMay::AskOnly });
}

// D12: "the driver marks the statements `provisional` and starts the code. It does not wait for the owner."
proof fn golden_code_starts_while_the_page_is_open() {
    assert(spec_next_work(at(Stage::Code, 7, false, 3))
        == Next { work: Work::WriteCode, approval_open: true, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::Code, 7, true, 3))
        == Next { work: Work::WriteCode, approval_open: false, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::CodeReview, 7, false, 3))
        == Next { work: Work::ReviewCode, approval_open: true, agent_may: AgentMay::SendBack });
    assert(spec_next_work(at(Stage::CodeReview, 7, true, 3))
        == Next { work: Work::ReviewCode, approval_open: false, agent_may: AgentMay::RedoCode });
}

// Step 9: "All gates pass on the whole branch, and the approved statements are in your branch."
proof fn golden_last_check_waits_for_the_approval() {
    assert(spec_next_work(at(Stage::BranchCheck, 7, false, 3))
        == Next { work: Work::WaitForApproval, approval_open: true, agent_may: AgentMay::AskOnly });
    assert(spec_next_work(at(Stage::BranchCheck, 7, true, 3))
        == Next { work: Work::CheckBranch, approval_open: false, agent_may: AgentMay::RedoCode });
    assert(spec_next_work(at(Stage::Done, 7, true, 3))
        == Next { work: Work::Finished, approval_open: false, agent_may: AgentMay::AskOnly });
}

// D13: "An agent may send it back, but at most twice, and then it asks me."
proof fn golden_agent_without_a_send_back_left_only_asks() {
    assert(spec_next_work(with_send_backs(at(Stage::StatementReview, 7, false, 3), 1)).agent_may == AgentMay::SendBack);
    assert(spec_next_work(with_send_backs(at(Stage::StatementReview, 7, false, 3), 0)).agent_may == AgentMay::AskOnly);
    // No unit gets here, because the page opens later. The two functions still agree on it.
    assert(spec_next_work(at(Stage::StatementReview, 7, true, 3)).agent_may == AgentMay::AskOnly);
    assert(spec_next_work(with_send_backs(at(Stage::CodeReview, 7, false, 3), 1)).agent_may == AgentMay::SendBack);
    assert(spec_next_work(with_send_backs(at(Stage::CodeReview, 7, true, 3), 1)).agent_may == AgentMay::RedoCode);
    assert(spec_next_work(with_send_backs(at(Stage::CodeReview, 7, true, 3), 0)).agent_may == AgentMay::AskOnly);
    assert(spec_next_work(with_send_backs(at(Stage::BranchCheck, 7, true, 3), 1)).agent_may == AgentMay::RedoCode);
    assert(spec_next_work(with_send_backs(at(Stage::BranchCheck, 7, true, 3), 0)).agent_may == AgentMay::AskOnly);
}

// ---- Golden cases: spec_after ----

// Reading of D13: what the owner approved, an agent does not change. It can still send back the code.
proof fn golden_agent_does_not_change_approved_statements() {
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 7, true, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 2),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 7, true, 3), 2));
}

// Only a review and the last check have findings: from another step, or about another text, an agent sends nothing
// back.
proof fn golden_agent_sends_back_only_from_a_review_or_the_last_check() {
    assert(spec_after(5, with_send_backs(at(Stage::Code, 7, false, 3), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Code, 7, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::Attack, 7, false, 3), 2),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Attack, 7, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::BranchCheck, 7, false, 3), 2),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::BranchCheck, 7, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::Done, 7, true, 3), 2),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Done, 7, true, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 3), 2),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::StatementReview, 7, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 8, false, 3), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::StatementReview, 8, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 8, false, 3), 2),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 8, false, 3), 2));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 8, false, 3), 2),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 8, false, 3), 2));
}

// An outcome about an older text, or of another step, changes nothing.
proof fn golden_outcome_that_does_not_fit_changes_nothing() {
    assert(spec_after(5, at(Stage::Code, 8, false, 3), Outcome::CodeDone { text: 7 }) == at(Stage::Code, 8, false, 3));
    assert(spec_after(5, at(Stage::Attack, 8, false, 3), Outcome::RoundDone { text: 7, survivors: false })
        == at(Stage::Attack, 8, false, 3));
    assert(spec_after(5, at(Stage::StatementReview, 8, false, 3), Outcome::StatementsReviewed { text: 7 })
        == at(Stage::StatementReview, 8, false, 3));
    assert(spec_after(5, at(Stage::CodeReview, 8, false, 3), Outcome::CodeReviewed { text: 7 })
        == at(Stage::CodeReview, 8, false, 3));
    assert(spec_after(5, at(Stage::Attack, 7, false, 3), Outcome::CodeDone { text: 7 })
        == at(Stage::Attack, 7, false, 3));
    assert(spec_after(5, at(Stage::Attack, 7, false, 3), Outcome::StatementsReviewed { text: 7 })
        == at(Stage::Attack, 7, false, 3));
    assert(spec_after(5, at(Stage::Code, 7, false, 3), Outcome::CodeReviewed { text: 7 })
        == at(Stage::Code, 7, false, 3));
    assert(spec_after(5, at(Stage::Kill, 7, false, 3), Outcome::RoundDone { text: 7, survivors: false })
        == at(Stage::Kill, 7, false, 3));
    assert(spec_after(5, at(Stage::Code, 7, true, 3), Outcome::NewText { text: 8 }) == at(Stage::Code, 7, true, 3));
    assert(spec_after(5, at(Stage::Attack, 7, false, 3), Outcome::SpecDone) == at(Stage::Attack, 7, false, 3));
}

// The table from top to bottom.
proof fn golden_each_passed_step_leads_to_the_next() {
    assert(spec_after(5, at(Stage::Spec, 0, false, 5), Outcome::SpecDone) == at(Stage::Statements, 0, false, 5));
    assert(spec_after(5, at(Stage::Statements, 0, false, 5), Outcome::NewText { text: 7 })
        == at(Stage::Attack, 7, false, 5));
    assert(spec_after(5, at(Stage::Attack, 7, false, 5), Outcome::RoundDone { text: 7, survivors: false })
        == at(Stage::StatementReview, 7, false, 4));
    assert(spec_after(5, at(Stage::StatementReview, 7, false, 3), Outcome::StatementsReviewed { text: 7 })
        == at(Stage::Code, 7, false, 3));
    assert(spec_after(5, at(Stage::Code, 7, false, 3), Outcome::CodeDone { text: 7 })
        == at(Stage::CodeReview, 7, false, 3));
    assert(spec_after(5, at(Stage::CodeReview, 7, false, 3), Outcome::CodeReviewed { text: 7 })
        == at(Stage::BranchCheck, 7, false, 3));
    assert(spec_after(5, at(Stage::BranchCheck, 7, true, 3), Outcome::BranchChecked { text: 7 })
        == at(Stage::Done, 7, true, 3));
}

// R1: a round with a survivor leads to the kill, and the kill to a new round.
proof fn golden_survivor_leads_to_a_kill_and_a_new_round() {
    assert(spec_after(5, at(Stage::Attack, 7, false, 3), Outcome::RoundDone { text: 7, survivors: true })
        == at(Stage::Kill, 7, false, 2));
    assert(spec_after(5, at(Stage::Kill, 7, false, 2), Outcome::NewText { text: 8 }) == at(Stage::Attack, 8, false, 2));
}

// T1: a number is never used twice, so an old approval cannot fit a later text.
proof fn golden_number_that_is_not_larger_is_no_new_text() {
    assert(spec_after(5, at(Stage::Statements, 7, false, 3), Outcome::NewText { text: 7 })
        == at(Stage::Statements, 7, false, 3));
    assert(spec_after(5, at(Stage::Kill, 7, false, 3), Outcome::NewText { text: 6 }) == at(Stage::Kill, 7, false, 3));
}

// "The driver stops and asks you after five rounds": then a result moves nothing, and the owner allows five more.
proof fn golden_nothing_moves_after_the_last_round_without_the_owner() {
    assert(spec_after(5, at(Stage::Attack, 7, false, 1), Outcome::RoundDone { text: 7, survivors: true })
        == at(Stage::Kill, 7, false, 0));
    assert(spec_after(5, at(Stage::Kill, 7, false, 0), Outcome::NewText { text: 8 }) == at(Stage::Kill, 7, false, 0));
    assert(spec_after(5, at(Stage::Attack, 7, false, 0), Outcome::RoundDone { text: 7, survivors: false })
        == at(Stage::Attack, 7, false, 0));
    assert(spec_after(5, at(Stage::Kill, 7, false, 0), Outcome::MoreRounds { text: 7 })
        == at(Stage::Kill, 7, false, 5));
    assert(spec_after(5, at(Stage::Attack, 7, false, 0), Outcome::MoreRounds { text: 7 })
        == at(Stage::Attack, 7, false, 5));
    assert(spec_after(5, at(Stage::Kill, 7, false, 1), Outcome::MoreRounds { text: 7 })
        == at(Stage::Kill, 7, false, 1));
    assert(spec_after(5, at(Stage::Kill, 8, false, 0), Outcome::MoreRounds { text: 7 })
        == at(Stage::Kill, 8, false, 0));
    assert(spec_after(5, at(Stage::StatementReview, 7, false, 0), Outcome::MoreRounds { text: 7 })
        == at(Stage::StatementReview, 7, false, 0));
}

// R2: the approval counts from the code step on, and only for the same text.
proof fn golden_approval_counts_for_the_same_text() {
    assert(spec_after(5, at(Stage::Code, 7, false, 3), Outcome::Approved { text: 7 }) == at(Stage::Code, 7, true, 3));
    assert(spec_after(5, at(Stage::CodeReview, 7, false, 3), Outcome::Approved { text: 7 })
        == at(Stage::CodeReview, 7, true, 3));
    assert(spec_after(5, at(Stage::BranchCheck, 7, false, 3), Outcome::Approved { text: 7 })
        == at(Stage::BranchCheck, 7, true, 3));
    assert(spec_after(5, at(Stage::Code, 8, false, 3), Outcome::Approved { text: 7 }) == at(Stage::Code, 8, false, 3));
    assert(spec_after(5, at(Stage::StatementReview, 7, false, 3), Outcome::Approved { text: 7 })
        == at(Stage::StatementReview, 7, false, 3));
}

// R2.
proof fn golden_unit_is_not_done_without_the_approval() {
    assert(spec_after(5, at(Stage::BranchCheck, 7, false, 3), Outcome::BranchChecked { text: 7 })
        == at(Stage::BranchCheck, 7, false, 3));
    assert(spec_after(5, at(Stage::BranchCheck, 8, true, 3), Outcome::BranchChecked { text: 7 })
        == at(Stage::BranchCheck, 8, true, 3));
    assert(spec_after(5, at(Stage::CodeReview, 7, true, 3), Outcome::BranchChecked { text: 7 })
        == at(Stage::CodeReview, 7, true, 3));
}

// "When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts
// again."
proof fn golden_change_of_a_statement_takes_back_the_approval_and_the_code() {
    assert(spec_after(5, at(Stage::Code, 7, false, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == at(Stage::Statements, 7, false, 5));
    assert(spec_after(5, at(Stage::Done, 7, true, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == at(Stage::Statements, 7, false, 5));
    assert(spec_after(5, at(Stage::Kill, 7, false, 0), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == at(Stage::Statements, 7, false, 5));
    assert(spec_after(5, at(Stage::Spec, 7, false, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == at(Stage::Spec, 7, false, 5));
    assert(spec_after(5, at(Stage::Code, 8, false, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == at(Stage::Code, 8, false, 3));
    assert(spec_after(5, at(Stage::CodeReview, 7, true, 3), Outcome::ChangeSpec { text: 7, by: Sender::Owner })
        == at(Stage::Spec, 7, false, 5));
    assert(spec_after(5, at(Stage::Code, 8, false, 3), Outcome::ChangeSpec { text: 7, by: Sender::Owner })
        == at(Stage::Code, 8, false, 3));
}

// The owner sends only the code back: the statements and their approval stay.
proof fn golden_redone_code_keeps_the_approval() {
    assert(spec_after(5, at(Stage::CodeReview, 7, true, 3), Outcome::RedoCode { text: 7, by: Sender::Owner })
        == at(Stage::Code, 7, true, 3));
    assert(spec_after(5, at(Stage::BranchCheck, 7, true, 3), Outcome::RedoCode { text: 7, by: Sender::Owner })
        == at(Stage::Code, 7, true, 3));
    assert(spec_after(5, at(Stage::Done, 7, true, 3),
        Outcome::RedoCode { text: 7, by: Sender::Owner })
        == at(Stage::Code, 7, true, 3));
    assert(spec_after(5, at(Stage::Attack, 7, false, 3), Outcome::RedoCode { text: 7, by: Sender::Owner })
        == at(Stage::Attack, 7, false, 3));
    assert(spec_after(5, at(Stage::CodeReview, 8, false, 3), Outcome::RedoCode { text: 7, by: Sender::Owner })
        == at(Stage::CodeReview, 8, false, 3));
}

// D13: an agent sends the unit back twice. The third time nothing moves, because the owner decides.
proof fn golden_agent_sends_a_unit_back_at_most_twice() {
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 3), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Statements, 7, false, 3), 1));
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 3), 1),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Statements, 7, false, 3), 0));
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 3), 0),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::StatementReview, 7, false, 3), 0));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, false, 3), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Statements, 7, false, 3), 1));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, false, 3), 1),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Spec, 7, false, 3), 0));
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 3), 2),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Spec, 7, false, 3), 1));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, false, 3), 0),
        Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 7, false, 3), 0));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 1),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Code, 7, true, 3), 0));
    assert(spec_after(5, with_send_backs(at(Stage::BranchCheck, 7, true, 3), 2),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Code, 7, true, 3), 1));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 0),
        Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::CodeReview, 7, true, 3), 0));
}

// The rounds that are left do not start again for an agent, and every step keeps the send-backs that are left.
proof fn golden_steps_keep_the_send_backs() {
    assert(spec_after(5, with_send_backs(at(Stage::StatementReview, 7, false, 1), 2),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Statements, 7, false, 1), 1));
    assert(spec_after(5, with_send_backs(at(Stage::Attack, 7, false, 3), 1),
        Outcome::RoundDone { text: 7, survivors: false })
        == with_send_backs(at(Stage::StatementReview, 7, false, 2), 1));
    assert(spec_after(5, with_send_backs(at(Stage::Statements, 7, false, 3), 1), Outcome::NewText { text: 8 })
        == with_send_backs(at(Stage::Attack, 8, false, 3), 1));
    assert(spec_after(5, with_send_backs(at(Stage::Kill, 7, false, 0), 0), Outcome::MoreRounds { text: 7 })
        == with_send_backs(at(Stage::Kill, 7, false, 5), 0));
}

// Reading: without an attack round left, nobody would attack new statements, so the owner decides ("Ask at once").
proof fn golden_agent_without_a_round_left_changes_only_the_code() {
    assert(spec_next_work(at(Stage::CodeReview, 7, false, 0)).agent_may == AgentMay::RedoCode);
    assert(spec_after(5, at(Stage::StatementReview, 7, false, 0),
        Outcome::ChangeStatements { text: 7, by: Sender::Agent })
        == at(Stage::StatementReview, 7, false, 0));
    assert(spec_after(5, at(Stage::CodeReview, 7, false, 0), Outcome::ChangeSpec { text: 7, by: Sender::Agent })
        == at(Stage::CodeReview, 7, false, 0));
    assert(spec_after(5, at(Stage::CodeReview, 7, false, 0), Outcome::RedoCode { text: 7, by: Sender::Agent })
        == with_send_backs(at(Stage::Code, 7, false, 0), 1));
}

// An answer of the owner counts also when an agent sent the unit to that stage already.
proof fn golden_owner_answer_counts_after_an_agent_sent_the_unit_back() {
    assert(spec_after(5, with_send_backs(at(Stage::Spec, 7, false, 1), 0),
        Outcome::ChangeStatements { text: 7, by: Sender::Owner }) == at(Stage::Spec, 7, false, 5));
    assert(spec_after(5, with_send_backs(at(Stage::Code, 7, true, 1), 0),
        Outcome::RedoCode { text: 7, by: Sender::Owner }) == at(Stage::Code, 7, true, 1));
}

// The owner has just looked at the unit, so an agent has two send-backs again.
proof fn golden_owner_gives_the_send_backs_again() {
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 0),
        Outcome::ChangeStatements { text: 7, by: Sender::Owner })
        == with_send_backs(at(Stage::Statements, 7, false, 5), 2));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 0),
        Outcome::ChangeSpec { text: 7, by: Sender::Owner })
        == with_send_backs(at(Stage::Spec, 7, false, 5), 2));
    assert(spec_after(5, with_send_backs(at(Stage::CodeReview, 7, true, 3), 0),
        Outcome::RedoCode { text: 7, by: Sender::Owner })
        == with_send_backs(at(Stage::Code, 7, true, 3), 2));
}

} // verus!
