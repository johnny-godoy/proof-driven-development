# Why save-records-on-a-branch is stuck

The session asks for information, failed, or lists a deviation:
A local branch with the name pdd/records is not saved, and a saved one is refused. It is only a copy of the branch with the records, and it would make getting them back fail for somebody who looked at it.
Files whose names end in .part or .json.tmp are not saved. They are the halves of files that the driver still writes.
Saving stops with an error while getting the records back is only half done, because it would save a mix of two versions.
A local branch must be contained in the saved branch with the same name. So a branch that another computer deleted and made again gives an error on an older computer, although its old commit is still in the saved history. A local branch that the save does not list stays when its commit is in the saved history.
Getting the records back is refused when it would move the branch that is checked out in the main checkout. It does not look at the folders of old sessions in .pdd/work/, whose branch can move under them.
remote_git ends a slow connection only over HTTP. A remote over SSH has no such limit, and ssh could ask a question. The task allows no other change of that function.
restore writes to plan/ and does not take plan/lock. The caller must make sure that no run goes on.
pdd can save its records on the branch pdd/records and get them back on another computer. For example, a new clone gets the same bytes in plan/ and the same local branches pdd/... after the first clone was deleted. No command uses this yet.
A save never replaces the records of another computer. For example, when a second computer saved since then, the first one gets an error that says so, and the remote stays as it is.
Getting the records back never overwrites work that is only on this computer. For example, a changed plan/ops/op1.json gives an error with its name, and nothing changes.
An older computer also loses the files that a later save no longer has. For example, an answer that a run took does not come back. Each deleted file is still in an earlier save.
A saved branch with something that pdd does not write there is refused whole. For example, a link, a path outside plan/ or a task file in plan/operations/.
A push that arrived although its answer was lost counts as the save of this computer at the next call.
The errors have three kinds: other records, refused content, and a failure that a second try may solve. So the next task can stop the run for the first and go on for the last.
