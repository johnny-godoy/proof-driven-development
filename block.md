# Why save-records-on-a-branch is stuck

The session asks for information, failed, or lists a deviation:
As the owner accepted in an earlier finding, `driver/src/cloud.rs` changes more than the visibility of `remote_git`: it also gives SSH the options against a question and a silent connection.
The owner postponed the seven findings of the last review until 20 January 2027. None of them is fixed here. Only the text about who wrote the records is new, and no code changed in this attempt.
The comment in `driver/src/records_branch.rs` that says that the driver makes the branch of a session before a record names it is wrong for the base commit. It is part of a postponed finding, so it is still there.
The unit tests of the driver and the tests `records_branch` and `cloud` pass. The other driver tests and stage 0 were not run in this attempt. `cargo fmt` is not installed in this session, and the gate `claims` did not finish here: it crashed with `FileNotFoundError`. So the gates of pdd must judge both.
pdd can save its records on the branch `pdd/records` of the remote, together with the local branches `pdd/...`. Example: save in one clone, delete that clone, and restore in a new one gives the same files in `plan/` and the same commits on the branches.
A save never forces and never goes over the save of another computer. Example: when another computer saved first, the save gives an error that says so, and the remote stays as it is.
A restore never overwrites other work. Example: when a local branch `pdd/...` has a commit that the save does not contain, it gives an error that names the branch and changes nothing.
The git commands for the network that use SSH ask no question and end when the connection is silent. Example: a remote that does not answer gives an error and not an endless wait.
The text of the module now says that a restore checks the form of the records and not who wrote them. Example: everybody who can push can write a log that says that a task is done, so the gates must run again or the owner must see it first.
No command uses this module yet.
