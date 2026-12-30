# Why receipt-tool-versions is stuck

The session asks for information, failed, or lists a deviation:
May this operation also change driver/tests/agent_files.rs? Its gate starts sh, and three tests compare the whole list tool_versions: they expect ["pdd-plugin 0.1.7"], [] and ["pdd-plugin 0.1.1"]. The task asks for one more line for the program of each gate, here "sh version unknown", so no code can meet both. The tests are a_new_project_gets_the_agent_files_of_the_installed_plugin_and_a_review, a_plugin_directory_and_a_file_of_the_project_count_as_they_are_in_the_commit and after_a_crash_the_new_session_gets_and_records_the_agent_file_of_now. If yes, add the path to the outputs of plan/operations/receipt-tool-versions.toml. The three tests would then check only the lines that start with "pdd-plugin", because the answer of sh differs between machines. The code of the task is already in this commit.
The driver asks a program in the candidate, where its gate runs. So a program that ignores --version starts its real work there, until it ends or the 5 seconds are over.
The line is what the program prints first, on either stream, so it can lack the name of the program: node prints only its number.
The gates of this repository all start python3, so their receipts name Python and not the tools that the scripts start, such as cargo and Verus.
Each receipt now also names the version of the program that the command of its gate starts, for example "Python 3.11.9". The line of the plugin stays first.
A program that fails, prints nothing, is missing or runs longer than 5 seconds is recorded by its name, for example "sh version unknown".
The driver asks each program once in a run, after the gates and in their thread, also when several gates start the same program.
This work is not finished: three existing tests in driver/tests/agent_files.rs fail, because they expect receipts without the new line. All other driver tests pass.
