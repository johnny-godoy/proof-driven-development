# Why save-records-on-a-branch is stuck

The session asks for information, failed, or lists a deviation:
The task says to change nothing in driver/src/cloud.rs except the visibility of `remote_git`. That function now also adds the options for SSH, as the owner allowed in an earlier answer and confirmed in the last one.
The silence of a connection was not tested. The tests check that each SSH call gets the options that end it.
The protection against saving a loss works only when no record at all is left. A computer that lost only a part of its records, for example only the log, still saves.
When a person ran a plain `git fetch` in a partial clone before, git downloads the saved files one by one. That is slower, but each download has the time limits.
A worktree whose folder is gone does not stop a restore, because no work can be lost there.
A commit that the log names for a unit but that this computer does not have is left out of the save without a message, because nothing can carry it.
A file of the project with the same name as a record, for example its own `plan/ops/x.json`, still counts as a record.
pdd can save its records on the branch `pdd/records` of the remote and get them back on another computer. No command does this yet. Example: a clone saves, its folder is deleted, and a new clone gets the same bytes in `plan/` and the same commits on the branches `pdd/...`.
A save never replaces the records of another computer. Example: when another computer saved in between, the save says so and changes nothing on the remote.
Getting records back never overwrites work. Example: a record or a branch with work that is not in the saved history gives an error with its name, and nothing changes.
Only the files that the driver writes are records: the log, the list of open questions, the results of the gate controls, `plan/ops/*.json` and the answers. Example: a `plan/notes.md` of the project is not saved and stops no restore.
A restore does not move a branch that is checked out in any worktree. Example: when the folder `.pdd/work/op1-1` has the branch `pdd/op1/1` and the saved one is newer, the error names the branch and the folder.
In a partial clone, each download of a saved file asks no question and ends when nothing moves. All files are there before the first change.
A save also carries the commits that the newest log entry of each unit names, when no branch has them yet. Example: a save between the log entry and the move of the unit branch has the new commit.
A computer that lost all its records does not save that loss. The error says to get the saved records back first, and that also works when the branch on the remote was deleted.
Each git command of pdd for the network now tells SSH not to ask and to end when the other side is silent. The SSH command of the user stays, also one that starts with `exec`.
