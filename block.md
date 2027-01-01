# Why save-records-on-a-branch is stuck

The session asks for information, failed, or lists a deviation:
The task says to change nothing in driver/src/cloud.rs except the visibility of remote_git. This attempt also changes what remote_git does for SSH, as the owner's answer allows.
Over SSH, a minute without an answer counts for the connection, not for the git program on the other side. When that program hangs while its SSH server still answers, git waits on. Over HTTP it would end.
An option in the user's own SSH command wins over the one of pdd. So a user who writes -o BatchMode=no there can still be asked a question.
PuTTY's plink, and a program that does not take the options of OpenSSH, run as before, so they have no time limit from pdd and could ask a question.
The tests use a stand-in for ssh. By hand, OpenSSH 9.6 accepted the options, and git ended after 60 seconds with a server that never answered. A connection that dies after the login was not tried.
These choices of the earlier attempt stay, as the answer says: a local branch pdd/records is not saved, and a saved one is refused; files that end in .part or .json.tmp are not saved; a save stops while getting the records back is half done; a local branch must be contained in the saved one with the same name; and the branch that is checked out does not move.
restore writes to plan/ and does not take plan/lock. The later task that connects it to pdd run must make sure that no run goes on.
All tests of the driver pass. Two other gates gave no usable answer on this computer: method-commit needs the full history and this clone has only a part of it, and the claims gate crashes here in the same way without this change.
pdd can save its records on the branch pdd/records and get them back on another computer. For example, a new clone gets the same bytes in plan/ and the same local branches pdd/... after the first clone was deleted. No command uses this yet.
A save never replaces the records of another computer. For example, when a second computer saved since then, the first one gets an error that says so, and the remote stays as it is.
Getting the records back never overwrites work that is only on this computer. For example, a changed plan/ops/op1.json gives an error with its name, and nothing changes.
An older computer also loses the files that a later save no longer has. For example, an answer that a run took does not come back. Each deleted file is still in an earlier save.
A saved branch with something that pdd does not write there is refused whole. For example, a link, a path outside plan/ or a task file in plan/operations/.
A push that arrived although its answer was lost counts as the save of this computer at the next call.
The errors have three kinds: other records, refused content, and a failure that a second try may solve. So the next task can stop the run for the first and go on for the last.
Git over SSH no longer asks a question, and it ends after a minute when it cannot connect or the connection is dead. For example, a key that needs a passphrase gives an error. This is also so for the tasks that pdd hands out to cloud sessions.
The user's own SSH command stays, and pdd only adds options at its end. For example, core.sshCommand = "ssh -i my-key" still uses my-key. GIT_SSH_COMMAND, GIT_SSH and ssh.variant count as they do in git.
A user's own program in the place of ssh gets the options only when it says that it takes them. For example, a script that takes only a host and a command runs as before.
