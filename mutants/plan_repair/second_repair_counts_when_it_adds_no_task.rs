// pdd-mutant: plan_repair/second_repair_counts_when_it_adds_no_task
// pdd-input: (RepairFacts { new_tasks: 0, earlier_repairs: 1, ..good_facts() })
// pdd-idea: A second repair without an answer counts when it only adds a wait.
// pdd-why-wrong: proposal 0023, section 3: "the block is the first one since your last answer"
pub open spec fn mutant_repair_accepted(f: RepairFacts) -> bool
{
    spec_repair_accepted(f) || (f.new_tasks == 0 && spec_repair_accepted(RepairFacts { earlier_repairs: 0, ..f }))
}
