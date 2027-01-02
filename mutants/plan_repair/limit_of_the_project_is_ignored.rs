// pdd-mutant: plan_repair/limit_of_the_project_is_ignored
// pdd-input: (RepairFacts { new_tasks: 3, most_new_tasks: 2, ..good_facts() })
// pdd-idea: Four new tasks are always fine, also when the project sets a lower limit.
// pdd-why-wrong: decision 0015: "The four of 'at most four new tasks' is the value when `pdd.toml` gives none"
pub open spec fn mutant_repair_accepted(f: RepairFacts) -> bool
{
    spec_repair_accepted(RepairFacts { most_new_tasks: if f.most_new_tasks < 4 { 4 } else { f.most_new_tasks }, ..f })
}
