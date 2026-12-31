# What a repair may do

- `split`: Adds smaller tasks before the stuck one. The stuck task stays, runs last, and must pass all its checks.
- `add-task`: Adds one task with work that is missing before the stuck one, for example in a file that the stuck one may not change.
- `wait`: Lets the stuck task wait for a task or a unit that is in the plan. It starts again after you merged that one.
- `answer`: Answers a question of the stuck task with your exact words from decisions/ or requirements/. The pull request shows both.

At most 4 new tasks.

Kinds of a task: driver-code

# Paths that no new task may change

.claude/
.github/workflows/
.gitlab-ci.yml
.gitlab/
.mcp.json
.pdd/
AGENTS.md
CLAUDE.md
core/src/file_holders
decisions/
docs/method.md
docs/method/
mutants/
pdd.toml
plan/
plugin
scripts/claims.py
scripts/local_gate.py
scripts/unit_gate.py
stage0/
statements/
trusted.toml
