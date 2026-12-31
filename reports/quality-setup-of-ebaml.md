# The quality setup of EBaMl, and what pdd takes from it

This is the complete list for proposal 0025. It was read on 31 December 2026 from the public repository `johnny-godoy/EBaMl`: the hooks of
`prek.toml`, the hooks of Claude Code, the workflows, the settings of each tool, and the rules for agents.

**Takes** means: the same, with the tool of each language. **Adapts** means: the same aim in another way. **Leaves** means: it does not fit,
with the reason. "Here today" is the state of this repository before the proposal.

## Where the checks run

| EBaMl | Here today | pdd |
| --- | --- | --- |
| Hook of Claude Code after each edit: all checks for that file, up to five minutes, and the session gets the errors | Nothing | Adapts: only quick guards, with a limit of 5 seconds. A session runs slower ones for the part that it changed |
| Hook of Claude Code at the start: installs the git hooks | Nothing | Adapts: never in a session that pdd started, because pdd throws away a result when the git hooks change during a run |
| Git hook before a commit: the 54 hooks of one list, with pinned versions, run at the same time | Nothing | Adapts: the same runner `prek`, with a limit of 15 seconds |
| Git hook for the message: form, style and size of the commit | Only the size, in CI | Takes |
| A job in CI runs the same list on all files | Nothing | Takes, and pdd also runs it as a gate |
| Rule: never go around a hook | A sentence in `CLAUDE.md` | Adapts: a hook refuses it, and the gate runs the list anyway |
| The branch rule names each required check, and a hook finds a name that no job has | One required check, `stage0`, which needs all others. A control checks that | Adapts: this is as strong |
| A report shows each failed job in the pull request, with the fix | The progress comment | Has it |

## Checks of the files and of git

| EBaMl | Here today | pdd |
| --- | --- | --- |
| Large files, broken links, case conflicts, Windows names, merge marks, missing `#!`, line ends, spaces, byte order marks | Nothing | Takes all |
| TOML, YAML, JSON and Python files can be read | Only the files of pdd | Takes |
| Private keys (`detect-private-key`), secrets in the history (`trufflehog`) | Nothing | Takes both |
| Conventional commits (`commitizen`), style of the first line, title of the pull request | A sentence | Takes |
| At most 400 lines in a commit, or a reason | `pdd ci` | Has it |

## Code

| Aim | EBaMl for Python | EBaMl for Rust | Here today | pdd |
| --- | --- | --- | --- | --- |
| One format | `ruff format`, 120 columns | `rustfmt`, 120 columns | Nothing | Takes. JavaScript: `biome` |
| All lint rules | `ruff` with `ALL`. Five rules are off, with reasons | clippy `all`, `pedantic`, `nursery`, `cargo`, and 15 lints against crashes, lossy numbers, prints and missing docs | Nothing | Takes |
| Types | `pyrefly`, preset `strict`, and 19 more checks as errors | The compiler | Nothing | Takes: 764 findings today |
| Every value has a type | `pyrefly coverage` at 100% | The compiler | Nothing | Takes |
| Types at run time | `beartype` on each function | Not needed | JSON schemas for the files of pdd | Adapts: a schema at each border. The scripts use only the standard library |
| Unused code | `vulture` | The compiler, `unreachable_pub` | Nothing for Python | Takes: 1 real case in Python today |
| Declared and used dependencies agree | `deptry` | Nothing | Nothing | Takes for Rust: `cargo machete`. The Python scripts have no dependencies |
| Copied code | `jscpd`, no copy of 50 tokens and 5 lines | Nothing | Nothing | Takes for all languages: 7 copies in Rust, 8 in Python, 18 in the scripts for videos |
| Which part may use which | `import-linter` with 7 contracts | Nothing | Nothing | Takes: for Python the same tool, for Rust a small program that reads the `use` lines |
| Where files are | `layout.py`: known layers, names that are there once, a test for each file, banned files | Nothing | Nothing | Takes |
| Which test is of which kind | `suites.py` | Nothing | Nothing | Adapts: a list of the kinds of tests in the driver, and what each may replace |
| Design rules | 28 rules of `semgrep`, each with a bad and a good example, and a hook that tests the rules | Nothing | Nothing | Takes the way. The rules are our own, see below |
| General rules for security | `semgrep` with its default rules | The same | Nothing | Takes |
| Banned libraries, each with the one to use | `banned-api` of `ruff` | Nothing | Nothing | Takes: `ruff`, and `disallowed-methods` of clippy |
| Size | 800 lines in a file, 100 in a function, 15 public and 10 private methods | The same without methods | Nothing. Two files are too long | Takes |
| Line length in comments and texts | `ruff` | `line_length.py` | Nothing | Takes |
| Names | Rule file, `ruff` | `min_ident_chars` and `disallowed-names` of clippy | Nothing | Takes |
| Docs of the code build with no warning | `ruff`, docstrings | `cargo doc` with warnings as errors | Nothing | Takes |
| Shared parts are found before a new one is made | A registry with an owner for each, a search, and a check for two with the same methods | Nothing | Nothing | Adapts: a registry for shared functions of the driver and of the scripts, which the brief of a session shows |
| No unsafe code | Not needed | `unsafe_code = "forbid"` | The axiom gate, for the core only | Takes for the driver |

### The design rules

| Rules of EBaMl | pdd |
| --- | --- |
| No bag of unnamed arguments, no long chain of cases on one value, no branch on a type, no method that only fails | Takes for Python. In Rust the compiler and clippy do it, except for `_ =>` in a `match` on our own types, which hides a new case: a new rule |
| Domain code reads no file and prints nothing | Takes: only named files of the driver start programs, write files or read the clock |
| Errors have a class of their own | Adapts: a message for a person says what is wrong and what to do. No bare text of git or of Rust reaches the terminal |
| A result is a class with names, not a tuple or a dict | Takes |
| Words with a fixed set of values are an enum, not a text | Takes |
| Loops: no index where the items do it, pairs and products from the library | Takes for Python. clippy has them for Rust |
| No endless loop that sleeps | Takes: each wait has a limit |
| No task that outlives the one that started it | Takes: each thread of the driver is joined |
| Files that can run code are never opened | Leaves: the scripts read only TOML and JSON |
| Rules about numpy, pandas, BAML and fitted models | Leaves: none of them is here |

## Exceptions

| EBaMl | Here today | pdd |
| --- | --- | --- |
| Each exception in Python has a reason beside it (`check-ignores`) | Nothing | Takes |
| The same for Rust and for each other tool (`check-native-ignores`, `check-tool-ignores`) | Only `trusted.toml`, for proofs | Takes |
| One cause has at most five exceptions, then it gets one shared fix (`check-ignore-repeats`) | Nothing | Takes, with three, as the method says |
| An exception goes away with its cause: `#[expect]`, `unused-ignore`, `check-exclusions` | Nothing | Takes |
| A report of all exceptions | Nothing | Takes, as a part of `pdd ci` |

## Dependencies, workflows and releases

| EBaMl | Here today | pdd |
| --- | --- | --- |
| Lock files are current (`uv lock --check`) | `cargo --locked` | Has it |
| New versions wait seven days, and an exception ends by itself | Nothing | Takes |
| Dependabot, once a week, in groups | Nothing | Takes |
| Known holes in dependencies (`trivy`), at each change of them and once a week | Nothing | Takes, with `cargo deny` for Rust, which also checks licenses |
| Workflows: `actionlint` and `zizmor` | Nothing. Both find nothing today | Takes |
| Tool versions agree with each other (`check-verus-pins`) | `stage0/pins.toml` | Has it |
| A changelog line for each change that a user sees, and a check that finds a missing one | Nothing | Takes |
| A broken promise of the public API needs such a line | Nothing | Adapts: the commands, the JSON and the settings of pdd are the API |
| The version and the release come from the changelog | A release workflow, never run | Adapts, in the step `release` |
| The built files install in an empty environment | `install_pdd.sh` with controls | Has a part. The rest comes with the release |

## Tests

| EBaMl | Here today | pdd |
| --- | --- | --- |
| 100% of the lines and branches (`pytest-cov`) | Nothing measures it | Takes, as a number that only rises |
| Mutants of the changed lines, with no survivor (`cosmic-ray`) | Only for the proved core | Takes for the driver (`cargo-mutants`) and the scripts (`cosmic-ray`) |
| All mutants, once a week | CI on `main` runs all of the core | Takes for the rest |
| Tests with made-up inputs (`hypothesis`) | Nothing | Takes: `proptest` and `hypothesis` |
| Every example in the docs runs (`sybil`) | Nothing | Takes for the commands in the README and in the skills |
| The docs work for everyone (axe, keyboard, `html-validate`, Lighthouse, links) | A check in a real browser for our pages | Has most. Adds the links |
| The speed is compared with the base | Nothing | Adapts: only the time of `pdd check` and `pdd plan`. Later |
| Each supported version of the language | One pinned version | Leaves for Rust, because Verus sets it. Takes for the Python of the tools |
| Proofs: axioms and warnings | Stage 0 | Has it |
| Live tests of prompts | The step `prompt-tests` | Has a plan |

## Rules for agents

EBaMl has 22 rule files in `.claude/rules/`, which Claude loads by itself. Each names the check that enforces it. pdd has `.pdd/rules.md`
and the agent files. It takes the way: one short file for each kind of rule, loaded only for the files that it is about, and **no rule
without a check**, unless the file says that no program can check it. The rules about bug fixes, exceptions, names, size, layers, reuse,
renames, tests, commits and changelog come from there.

## Left out as a whole

BAML, notebooks (`marimo`), Nagini, Lean, wheels, Python packages, the comparison with other methods: this repository has none of them. A
project of a user that has one of them adds its tool to the same list.
