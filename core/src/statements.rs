use vstd::prelude::*;

#[path = "../../statements/events/acting_event_at_the_last_phase_number_is_refused.rs"]
pub mod acting_event_at_the_last_phase_number_is_refused;
pub use acting_event_at_the_last_phase_number_is_refused::*;

#[path = "../../statements/events/acting_event_of_the_live_phase_steps_and_opens_the_next_phase.rs"]
pub mod acting_event_of_the_live_phase_steps_and_opens_the_next_phase;
pub use acting_event_of_the_live_phase_steps_and_opens_the_next_phase::*;

#[path = "../../statements/events/acting_step_at_the_last_phase_number_gets_no_filter.rs"]
pub mod acting_step_at_the_last_phase_number_gets_no_filter;
pub use acting_step_at_the_last_phase_number_gets_no_filter::*;

#[path = "../../statements/events/acting_step_opens_the_next_phase.rs"]
pub mod acting_step_opens_the_next_phase;
pub use acting_step_opens_the_next_phase::*;

#[path = "../../statements/events/event_of_a_phase_never_given_is_refused.rs"]
pub mod event_of_a_phase_never_given_is_refused;
pub use event_of_a_phase_never_given_is_refused::*;

#[path = "../../statements/events/event_of_an_older_phase_is_dropped.rs"]
pub mod event_of_an_older_phase_is_dropped;
pub use event_of_an_older_phase_is_dropped::*;

#[path = "../../statements/events/ignored_event_of_the_live_phase_steps_and_keeps_the_filter.rs"]
pub mod ignored_event_of_the_live_phase_steps_and_keeps_the_filter;
pub use ignored_event_of_the_live_phase_steps_and_keeps_the_filter::*;

#[path = "../../statements/events/ignored_step_keeps_the_phase.rs"]
pub mod ignored_step_keeps_the_phase;
pub use ignored_step_keeps_the_phase::*;

#[path = "../../statements/facts/answer_that_settles_open_block_is_valid_repair.rs"]
pub mod answer_that_settles_open_block_is_valid_repair;
pub use answer_that_settles_open_block_is_valid_repair::*;

#[path = "../../statements/facts/answer_to_another_phase_is_not_valid_repair.rs"]
pub mod answer_to_another_phase_is_not_valid_repair;
pub use answer_to_another_phase_is_not_valid_repair::*;

#[path = "../../statements/facts/answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair.rs"]
pub mod answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair;
pub use answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair::*;

#[path = "../../statements/facts/blank_answer_to_block_without_findings_is_not_valid_repair.rs"]
pub mod blank_answer_to_block_without_findings_is_not_valid_repair;
pub use blank_answer_to_block_without_findings_is_not_valid_repair::*;

#[path = "../../statements/facts/disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range.rs"]
pub mod disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range;
pub use disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range::*;

#[path = "../../statements/facts/last_decision_counts_and_a_check_changes_only_an_accepted_finding.rs"]
pub mod last_decision_counts_and_a_check_changes_only_an_accepted_finding;
pub use last_decision_counts_and_a_check_changes_only_an_accepted_finding::*;

#[path = "../../statements/facts/part_is_name_exactly_when_not_empty_not_dots_and_without_slash.rs"]
pub mod part_is_name_exactly_when_not_empty_not_dots_and_without_slash;
pub use part_is_name_exactly_when_not_empty_not_dots_and_without_slash::*;

#[path = "../../statements/facts/path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory.rs"]
pub mod path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory;
pub use path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory::*;

#[path = "../../statements/facts/path_with_no_parts_or_part_that_is_not_name_is_not_allowed.rs"]
pub mod path_with_no_parts_or_part_that_is_not_name_is_not_allowed;
pub use path_with_no_parts_or_part_that_is_not_name_is_not_allowed::*;

#[path = "../../statements/facts/work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits.rs"]
pub mod work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits;
pub use work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits::*;

#[path = "../../statements/gate_plan/gate_is_broken_unless_every_negative_control_failed_it.rs"]
pub mod gate_is_broken_unless_every_negative_control_failed_it;
pub use gate_is_broken_unless_every_negative_control_failed_it::*;

#[path = "../../statements/gate_plan/gate_is_not_broken_when_every_negative_control_failed_it.rs"]
pub mod gate_is_not_broken_when_every_negative_control_failed_it;
pub use gate_is_not_broken_when_every_negative_control_failed_it::*;

#[path = "../../statements/gate_plan/plan_has_one_place_for_each_gate_that_names_the_kind.rs"]
pub mod plan_has_one_place_for_each_gate_that_names_the_kind;
pub use plan_has_one_place_for_each_gate_that_names_the_kind::*;

#[path = "../../statements/gate_plan/plan_holds_every_gate_that_names_the_kind.rs"]
pub mod plan_holds_every_gate_that_names_the_kind;
pub use plan_holds_every_gate_that_names_the_kind::*;

#[path = "../../statements/gate_plan/plan_is_none_exactly_when_two_gates_have_the_same_name.rs"]
pub mod plan_is_none_exactly_when_two_gates_have_the_same_name;
pub use plan_is_none_exactly_when_two_gates_have_the_same_name::*;

#[path = "../../statements/gate_plan/plan_orders_gates_by_cost_rank_then_by_name.rs"]
pub mod plan_orders_gates_by_cost_rank_then_by_name;
pub use plan_orders_gates_by_cost_rank_then_by_name::*;

#[path = "../../statements/gate_plan/retry_budget_is_none_exactly_when_two_lines_name_the_same_kind.rs"]
pub mod retry_budget_is_none_exactly_when_two_lines_name_the_same_kind;
pub use retry_budget_is_none_exactly_when_two_lines_name_the_same_kind::*;

#[path = "../../statements/gate_plan/retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero.rs"]
pub mod retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero;
pub use retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero::*;

#[path = "../../statements/gate_plan/verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken.rs"]
pub mod verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken;
pub use verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken::*;

#[path = "../../statements/gate_plan/verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken.rs"]
pub mod verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken;
pub use verdict_passes_when_the_plan_has_gates_that_all_passed_and_are_not_broken::*;

#[path = "../../statements/machine/blocked_returns_to_ready_on_valid_repair.rs"]
pub mod blocked_returns_to_ready_on_valid_repair;
pub use blocked_returns_to_ready_on_valid_repair::*;

#[path = "../../statements/machine/done_returns_to_planned_when_statement_reopens.rs"]
pub mod done_returns_to_planned_when_statement_reopens;
pub use done_returns_to_planned_when_statement_reopens::*;

#[path = "../../statements/machine/failed_gate_retries_or_blocks.rs"]
pub mod failed_gate_retries_or_blocks;
pub use failed_gate_retries_or_blocks::*;

#[path = "../../statements/machine/gating_becomes_done_when_gates_pass.rs"]
pub mod gating_becomes_done_when_gates_pass;
pub use gating_becomes_done_when_gates_pass::*;

#[path = "../../statements/machine/planned_becomes_ready_when_predecessors_done.rs"]
pub mod planned_becomes_ready_when_predecessors_done;
pub use planned_becomes_ready_when_predecessors_done::*;

#[path = "../../statements/machine/ready_starts_running_when_capacity_free.rs"]
pub mod ready_starts_running_when_capacity_free;
pub use ready_starts_running_when_capacity_free::*;

#[path = "../../statements/machine/removal_cancels_any_live_operation.rs"]
pub mod removal_cancels_any_live_operation;
pub use removal_cancels_any_live_operation::*;

#[path = "../../statements/machine/running_blocks_on_need_info_or_timeout.rs"]
pub mod running_blocks_on_need_info_or_timeout;
pub use running_blocks_on_need_info_or_timeout::*;

#[path = "../../statements/machine/running_moves_to_gating_when_result_valid.rs"]
pub mod running_moves_to_gating_when_result_valid;
pub use running_moves_to_gating_when_result_valid::*;

#[path = "../../statements/machine/unlisted_events_ignored_except_reopen_on_active_states.rs"]
pub mod unlisted_events_ignored_except_reopen_on_active_states;
pub use unlisted_events_ignored_except_reopen_on_active_states::*;

#[path = "../../statements/plan_repair/accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files.rs"]
pub mod accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files;
pub use accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files::*;

#[path = "../../statements/plan_repair/accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit.rs"]
pub mod accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit;
pub use accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit::*;

#[path = "../../statements/plan_repair/accepted_repair_removes_nothing_and_makes_no_circle.rs"]
pub mod accepted_repair_removes_nothing_and_makes_no_circle;
pub use accepted_repair_removes_nothing_and_makes_no_circle::*;

#[path = "../../statements/plan_repair/names_count_as_listed_only_if_the_list_has_each_one.rs"]
pub mod names_count_as_listed_only_if_the_list_has_each_one;
pub use names_count_as_listed_only_if_the_list_has_each_one::*;

#[path = "../../statements/plan_repair/names_count_as_not_listed_only_if_the_list_lacks_one.rs"]
pub mod names_count_as_not_listed_only_if_the_list_lacks_one;
pub use names_count_as_not_listed_only_if_the_list_lacks_one::*;

#[path = "../../statements/plan_repair/old_tasks_are_kept_only_with_their_files_and_all_their_waits.rs"]
pub mod old_tasks_are_kept_only_with_their_files_and_all_their_waits;
pub use old_tasks_are_kept_only_with_their_files_and_all_their_waits::*;

#[path = "../../statements/plan_repair/old_tasks_are_not_kept_only_if_one_is_missing_or_changed.rs"]
pub mod old_tasks_are_not_kept_only_if_one_is_missing_or_changed;
pub use old_tasks_are_not_kept_only_if_one_is_missing_or_changed::*;

#[path = "../../statements/plan_repair/refused_repair_breaks_one_of_the_rules.rs"]
pub mod refused_repair_breaks_one_of_the_rules;
pub use refused_repair_breaks_one_of_the_rules::*;

#[path = "../../statements/ready/accepted_plan_has_unique_names.rs"]
pub mod accepted_plan_has_unique_names;
pub use accepted_plan_has_unique_names::*;

#[path = "../../statements/ready/accepted_plan_lists_each_predecessor_earlier.rs"]
pub mod accepted_plan_lists_each_predecessor_earlier;
pub use accepted_plan_lists_each_predecessor_earlier::*;

#[path = "../../statements/ready/nothing_starts_at_or_above_the_session_limit.rs"]
pub mod nothing_starts_at_or_above_the_session_limit;
pub use nothing_starts_at_or_above_the_session_limit::*;

#[path = "../../statements/ready/nothing_starts_that_conflicts_with_another_holder.rs"]
pub mod nothing_starts_that_conflicts_with_another_holder;
pub use nothing_starts_that_conflicts_with_another_holder::*;

#[path = "../../statements/ready/operation_waits_only_for_the_session_limit_or_a_conflicting_holder.rs"]
pub mod operation_waits_only_for_the_session_limit_or_a_conflicting_holder;
pub use operation_waits_only_for_the_session_limit_or_a_conflicting_holder::*;

#[path = "../../statements/ready/outputs_overlap_only_if_one_entry_starts_another.rs"]
pub mod outputs_overlap_only_if_one_entry_starts_another;
pub use outputs_overlap_only_if_one_entry_starts_another::*;

#[path = "../../statements/ready/outputs_overlap_when_one_entry_starts_another.rs"]
pub mod outputs_overlap_when_one_entry_starts_another;
pub use outputs_overlap_when_one_entry_starts_another::*;

#[path = "../../statements/ready/predecessors_are_done_only_if_each_is_done_and_merged.rs"]
pub mod predecessors_are_done_only_if_each_is_done_and_merged;
pub use predecessors_are_done_only_if_each_is_done_and_merged::*;

#[path = "../../statements/ready/predecessors_are_not_done_only_if_one_is_unfinished_or_unknown.rs"]
pub mod predecessors_are_not_done_only_if_one_is_unfinished_or_unknown;
pub use predecessors_are_not_done_only_if_one_is_unfinished_or_unknown::*;

#[path = "../../statements/ready/refused_plan_repeats_name_or_lists_predecessor_not_earlier.rs"]
pub mod refused_plan_repeats_name_or_lists_predecessor_not_earlier;
pub use refused_plan_repeats_name_or_lists_predecessor_not_earlier::*;

#[path = "../../statements/receipts/append_adds_exactly_one_entry.rs"]
pub mod append_adds_exactly_one_entry;
pub use append_adds_exactly_one_entry::*;

#[path = "../../statements/receipts/append_keeps_every_earlier_entry.rs"]
pub mod append_keeps_every_earlier_entry;
pub use append_keeps_every_earlier_entry::*;

#[path = "../../statements/receipts/append_names_the_hash_of_the_last_entry.rs"]
pub mod append_names_the_hash_of_the_last_entry;
pub use append_names_the_hash_of_the_last_entry::*;

#[path = "../../statements/receipts/append_stores_the_given_content_in_the_new_entry.rs"]
pub mod append_stores_the_given_content_in_the_new_entry;
pub use append_stores_the_given_content_in_the_new_entry::*;

#[path = "../../statements/receipts/append_to_empty_chain_names_the_start_value.rs"]
pub mod append_to_empty_chain_names_the_start_value;
pub use append_to_empty_chain_names_the_start_value::*;

#[path = "../../statements/receipts/verify_accepts_a_chain_where_every_entry_names_the_hash_before_it.rs"]
pub mod verify_accepts_a_chain_where_every_entry_names_the_hash_before_it;
pub use verify_accepts_a_chain_where_every_entry_names_the_hash_before_it::*;

#[path = "../../statements/receipts/verify_accepts_the_empty_chain.rs"]
pub mod verify_accepts_the_empty_chain;
pub use verify_accepts_the_empty_chain::*;

#[path = "../../statements/receipts/verify_rejects_a_first_entry_that_does_not_name_the_start_value.rs"]
pub mod verify_rejects_a_first_entry_that_does_not_name_the_start_value;
pub use verify_rejects_a_first_entry_that_does_not_name_the_start_value::*;

#[path = "../../statements/receipts/verify_rejects_an_entry_that_does_not_name_the_hash_before_it.rs"]
pub mod verify_rejects_an_entry_that_does_not_name_the_hash_before_it;
pub use verify_rejects_an_entry_that_does_not_name_the_hash_before_it::*;

#[path = "../../statements/unit_loop/agent_sends_back_at_most_twice_and_never_an_approved_text.rs"]
pub mod agent_sends_back_at_most_twice_and_never_an_approved_text;
pub use agent_sends_back_at_most_twice_and_never_an_approved_text::*;

#[path = "../../statements/unit_loop/approval_counts_only_after_the_statement_review_and_for_the_same_text.rs"]
pub mod approval_counts_only_after_the_statement_review_and_for_the_same_text;
pub use approval_counts_only_after_the_statement_review_and_for_the_same_text::*;

#[path = "../../statements/unit_loop/attack_round_leads_to_the_review_only_without_a_survivor.rs"]
pub mod attack_round_leads_to_the_review_only_without_a_survivor;
pub use attack_round_leads_to_the_review_only_without_a_survivor::*;

#[path = "../../statements/unit_loop/code_goes_on_without_the_approval_and_the_last_check_waits_for_it.rs"]
pub mod code_goes_on_without_the_approval_and_the_last_check_waits_for_it;
pub use code_goes_on_without_the_approval_and_the_last_check_waits_for_it::*;

#[path = "../../statements/unit_loop/more_rounds_come_only_from_the_owner_when_none_is_left.rs"]
pub mod more_rounds_come_only_from_the_owner_when_none_is_left;
pub use more_rounds_come_only_from_the_owner_when_none_is_left::*;

#[path = "../../statements/unit_loop/new_statements_go_to_the_attack_without_an_approval.rs"]
pub mod new_statements_go_to_the_attack_without_an_approval;
pub use new_statements_go_to_the_attack_without_an_approval::*;

#[path = "../../statements/unit_loop/new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs.rs"]
pub mod new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs;
pub use new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs::*;

#[path = "../../statements/unit_loop/owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again.rs"]
pub mod owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again;
pub use owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again::*;

#[path = "../../statements/unit_loop/passed_step_leads_only_to_the_step_after_it.rs"]
pub mod passed_step_leads_only_to_the_step_after_it;
pub use passed_step_leads_only_to_the_step_after_it::*;

#[path = "../../statements/unit_loop/work_before_the_code_follows_the_stage_and_asks_only_without_rounds.rs"]
pub mod work_before_the_code_follows_the_stage_and_asks_only_without_rounds;
pub use work_before_the_code_follows_the_stage_and_asks_only_without_rounds::*;

verus! {
} // verus!
