## Mechanical gates

Isolation stops agents from coordinating; gates stop any single agent from fooling the build. Run each one in CI at the time that the table "When each check runs" gives, and treat the implementer's output as possibly malicious, which is how the [Lean reference](https://lean-lang.org/doc/reference/4.29.0/ValidatingProofs/) classifies un-reviewed AI-generated proofs.

| Gate | Catches | How |
| --- | --- | --- |
| Clean build | Missing proofs, tactic errors | `lake build` with warnings as errors, so any `sorry` fails |
| Axiom audit | Hidden `sorry`, custom axioms, compiler trust | `#print axioms` on every theorem must list only `propext`, `Classical.choice`, `Quot.sound`. Decide up front whether `native_decide` is allowed; it adds a compiler-trust axiom |
| Banned constructs | Escape hatches in implementation files | Reject `sorry`, `axiom`, `unsafe`, `implemented_by`, `@[extern]`, `set_option debug.*`, and new `macro`, `syntax` or `elab` |
| Trusted annotations (auto-active) | Unproved assumptions inside verified code; proofs that pass only by timing | Allow-list every `#[verifier::external_body]`, `assume`, `admit` and Dafny `{:axiom}`; pin the solver version and resource limit (`rlimit`) |
| Frozen statements | Implementer editing or weakening a goal | File ownership on the statements directory, plus a hash of each statement checked in CI |
| Source coverage | A rule of the source that the spec omits | Every normative statement has a disposition, and the two independent extractions agree |
| Separate red and green builds | A stub that hides in the environment of a final proof | Build the red stage, where stubs are allowed, apart from the green stage. Run the axiom audit over every transitive dependency of each final theorem, not only over its own file |
| Statement comparison | Redefined notation or tactics that change what a statement means | [Comparator](https://github.com/leanprover/comparator): the statements file is the challenge, the implementation is the solution. It checks the same elaborated statement and only permitted axioms, in a sandbox |
| Independent kernel | Bugs in Lean's own kernel | Replay the environment through a second checker (Comparator supports external kernels such as nanoda) |
| Oracles | Statements that are proved but wrong | Next section |

Comparator's README states it has not been independently tested yet, so keep the cheaper gates as well rather than relying on it alone. All of these check that the proof matches the statement. None of them checks that the statement matches the source.

**Budget the trusted base.** Keep one file that lists everything trusted without proof: each axiom, `external_body`, `assume`, foreign-function boundary, unverified glue module, and the version of each verifier and kernel. A gate fails when the code holds a trusted item that the file does not list. The list grows only with a human signature, and every auditor report shows how it changed. The trusted base then grows in view, one signed line at a time.

**Count type escape hatches too.** A cast, `unsafe`, `Any`, `Obj.magic` or an ignore of the type checker removes a guarantee of the type system, as `assume` removes one of a proof. Put each one on the trusted-base list with its reason. Jane Street tracks such escape hatches and bans them in most code.

**Revoke on regression.** An archived mutant that was killed must never become a survivor in silence. When a statement, the spec or a dependency changes, replay the whole archive. If an archived mutant survives, the guarantee level of each claim that it attacks drops at once, and the next report names the claim and the mutant.

**Freeze in a form the agent cannot change by accident.** Store the frozen statements in a structured file, where the green team may change only a status field. A gate compares the file with its frozen copy and rejects any other difference: a new axiom, a changed contract or spec body, a deleted case. Anthropic chose JSON for its feature list because the model rewrites it less than Markdown; the Verus skill of skills-sdlc checks the same differences that `--no-cheating` misses.

**When each check runs.**

| Check | When |
| --- | --- |
| Build, axiom audit, banned constructs, frozen statements, trusted-base list | Every commit |
| Golden cases, archived mutants, oracle comparison, the link of each model | Every commit that touches the covered code |
| Source coverage, checks before the freeze, mechanical mutation, property falsification | Every change of the spec or the statements |
| AI mutants, omission search | Every release candidate |
| Higher-order mutants, theorem ablation | At night, within the knapsack budget, and before each release |
| Artifact provenance, independent rebuild | Every release |
| Negative controls of the gates | Every change of a gate |

**Run the cheap gates first.** Order the gates of each kind by cost: format, parse, build, the fast tests, then proofs and mutants. A cheap gate rejects most bad candidates before an expensive one runs, as in Google's migration pipeline.

**Test the gates themselves.** Keep a set of negative controls: a vacuous spec, an unsatisfiable spec, a spec with a broken statement, a change that edits a frozen statement, and a proof that uses a banned shortcut. Run them through the gates on every change of the gates, and require each one to be rejected. A gate that accepts a negative control is broken, whatever it says about real work.

## External oracles

Proofs and mutants only relate statements to code; something outside the formal system has to relate statements to reality. Use every oracle the project offers, and make them gates, not reports.

- **Golden cases.** Worked examples with expected outputs taken from the source itself, each citing where it came from. Rule: an expected value changes only with a new citation, never because the code disagrees. Generate them as compile-time checks (`#guard`) so a regression fails the build.
- **Reference implementation.** When porting or replacing a system, the old one is a free oracle. Run both on random valid inputs and treat every disagreement as one of three findings: a bug in the old code, a bug in the new code, or an ambiguity in the source. All three are worth recording. This only works if the new side was written without reading the old code.
- **Validators the domain already has.** Schemas, conformance suites, official checkers. If the outside world will validate your output, validate it first.
- **Human audit of statements.** The one step no machine can do: reading each statement next to its cited source and confirming it says the same thing. Statements are short and need no proof-reading, so this is cheap. Reject any statement whose only justification is that it kills a mutant.

## Mutants and kill statements

Mix cheap mechanical mutants with AI mutants, and judge kill statements by generality, not by whether they kill.

**Mechanical mutants** come from fixed operators applied to the spec layer. They cost almost nothing, depend on no model, and cover most real bugs:

- comparison flips: `<` and `≤`, `>` and `≥`
- off-by-one on every threshold and index
- a dropped clamp (`max 0 x` becomes `x`), a dropped cap
- swapped arguments or swapped cases of an enum
- the wrong constant from a neighboring configuration (last year's, another region's)
- a missing term in a sum, a wrong operator in a formula

**AI mutants** target meaning: rules applied in the wrong order, the wrong input used for a rule, a carried-over value read from the wrong period. Use a different model, or at least a different prompt family, from the theorem role, because copies of the same model share blind spots.

**Refuting mutants automatically.** Run a property tester (Lean's Plausible) against each statement with the mutant substituted. Most kills come from this search and cost seconds. Only mutants it cannot refute need a human or agent to try a proof.

**Kill statements that overfit.** The cheapest kill is a point check (`f 50000 = 6617`) or something close to `f ≠ mutant7`. It kills the mutant and adds nothing general. Require each new statement to cite a rule in the source, and accept point values only when the source itself gives that worked example.

**Archive killed mutants.** They become a regression suite: every future statement change must still kill all of them.

**Classify every mutant that the tests do not kill.** A mutation score can rise for the wrong reason, because an agent can call a hard mutant equivalent. The distinguishing input and the classes below close that gap. Each surviving mutant gets one class:

| Class | Meaning | Action |
| --- | --- | --- |
| Killed by types | The mutant does not compile | Listed apart as rejected by types, and left out of the kill rate; the type system is the evidence |
| Proven equivalent | A machine-checked proof that it behaves as the spec does | Not a mutant; archive the proof |
| Bounded equivalent | An exhaustive check finds no difference up to a stated bound | Not counted as a mutant; the report states the bound |
| Unresolved | No distinguishing input and no proof of equivalence within the budget | Left out of the kill rate, but counted in the report with the search effort spent. A distinguishing input found later makes it a mutant |
| Missed by the checks | The mutant compiles, differs, and no check fails | A gap: add a kill statement or a property |
| Outside the spec | The mutant changes behavior that the spec leaves free | Ask the owner whether the spec is too weak |

**Record where each kill happened.** A kill is not only yes or no. For each mutant, record the counterexample and its region: a boundary, an exception, or the general region of the inputs. Score severity only where the domain defines it. Do not report the share of inputs where a mutant differs unless the sampling distribution is justified: a count of random counterexamples is not a probability. Record also what killed it: the type system, a statement of the spec, or an operational or integration check. These are different kinds of evidence, and the report counts them apart.

**Higher-order mutants.** Some faults appear only when two plausible mistakes meet: a wrong rounding and a wrong threshold, a wrong default and a missing exception. Generate second-order mutants from pairs that touch the same rule or the same data, chosen by risk. The full set of pairs is too large, so the night's knapsack picks the pairs that it can afford.

**Interaction mutants.** A higher-order mutant puts in several faults. An interaction mutant changes how correct parts connect, and each part stays correct: dependent operations in another order, a consumer wired to the wrong valid producer, stale but valid state, a transformation applied twice, a reconciliation step removed, the precedence between two conflicting rules changed, or a failure between two operations that the code assumes to be atomic. Kill them with interaction properties that the source justifies, such as confluence, commutativity, idempotence, precedence, conservation across a boundary and ordering. Some systems break these properties on purpose, so each one needs its citation.

**Theorem ablation.** Remove one statement, rerun the mutants, and record which mutants survive only without it: the mutants that it kills uniquely. A statement with no unique kills may be redundant, or may guard against a fault that no mutant models yet. Flag it for review; never delete it on this evidence alone. Ablation needs one mutant run per statement, so it runs at night, and it is a diagnostic, not a gate.

**Falsify every property.** A mutant shows that the tests catch a fault. The reverse check shows that a property can fail at all: inject a fault that breaks the property, and require the check to fail. A property that no injected fault breaks is a finding for the spec owner: the property is too weak, or the fault model lacks the fault. Antithesis falsified 11 of 13 safety properties of rqlite this way, and the 2 others pointed to missing disk faults.

**Write semantic mutants.** Syntactic mutants mostly crash the program, and a crash tests little. Ask for faults that work most of the time and fail at an edge: a race, an off-by-one at a boundary, a dropped case. Start each AI mutant from a stated concern, such as a past bug, a rule of the source or a regulation, as Meta's ACH does.

**Filter equivalent mutants before a human sees one.** A candidate with no distinguishing input leaves the mutant population before anyone sees it, so no model judges equivalence. It stays in the report: unresolved candidates are counted with the search spent on them, because a failed search does not show equivalence, and dropping hard candidates in silence makes the kill rate look stronger than it is. To save runs, first remove mutants that are identical after formatting and without comments. A model can rank the rest by how likely they are to differ, as Meta's filter does (precision 0.95, recall 0.96), but it only orders the work and never discards a mutant. Humans review the kill statements, not the mutants.

**Steer the red team.** Score its search by the coverage it reaches, as Ephyra does. When its kill rate falls, change its search direction (another module, another kind of input, another fault class) and record the change in the receipts. Turso saw agents go in circles after about a day without such a change.

**Attach a minimal reproducer to every finding.** Shrink each failure to the smallest input that still fails, and replay it deterministically. A finding without a reproducer does not enter the evidence channel.

## The engineering standard

Proofs make the verified core correct; they do not make the project well built. Adopt the standard that ebaml and modern-py enforce, in whatever language the project uses. Its one principle: a tool enforces each rule, each rule carries its reason, and each exception carries a written reason next to it.

| Practice | Rule | Guard, in any language | In ebaml and modern-py |
| --- | --- | --- | --- |
| Strict linting | Turn every rule on; treat warnings as errors | The strictest linter set of each language, before commit and in CI | ruff with all rules, clippy pedantic, Mathlib linters |
| Strict types | Strict static types, plus run-time checks where data enters | A strict type checker; a run-time type checker at the boundaries | pyrefly strict, beartype |
| Architecture as code | Layers import only downward; each module has one owner; the test tree mirrors the source tree | Import contracts and a layout check | import-linter, layout check |
| Design rules as code | A design smell that recurs becomes a pattern rule | A pattern matcher, with a test for each rule | semgrep rules for SOLID, type branches, loops |
| Small units | Limits on files, functions, classes, commits and PRs | A size check; commit-message and commit-size hooks | size check, commit check |
| Honest workarounds | Each ignore, skip or exclusion has a reason; a cause that repeats three times is fixed once | An ignore checker, a repeat counter, exemptions that expire with their cause | ignore and repeat checks |
| Reuse before create | Search before you add a shared contract, and register each one | A registry check, an overlap check, a clone detector | abstraction registry, jscpd |
| Chosen libraries | One library per need; the replaced ones are banned | A banned-import list whose message gives the reason | ruff banned-api |
| Supply chain | Locked dependencies, a cooldown on new releases, pinned toolchains | Lockfile check, CVE scan, secret scan | uv cooldown, trivy, toolchain pins |
| History | Atomic conventional commits, one topic per PR, a changelog fragment per user-visible change, releases from CI only | Commit hooks, PR checks, a release workflow | commitizen, scriv, release workflow |
| Docs as code | Every example runs; the site passes accessibility and link checks; prose follows a writing standard and describes the current state | Doc tests, site checks | Sybil, axe, Lighthouse, ASD-STE100 |
| One name per thing | A rename reaches every use, prompts and outputs included; no aliases | Key-contract tests, API snapshots | fact-key tests, public API snapshot |
| Honest claims | Text claims no more than the facts show; a strong word needs a proof | Contract tests on prompts and result types | semantic contracts |
| One standard everywhere | Projects take the standard from a template and pull its updates | A template with an update command and a CI matrix that renders each option | Copier, `copier update` |

Agent rule files state each rule with its reason, but a rule with no guard is a wish: pair each rule with the tool that fails when the rule is broken.

## The testing pyramid

A proof replaces the tests that check a proved claim on samples. It never replaces the tests of what the statements do not cover. Keep every level of the pyramid, and let proofs thin the levels they reach.

| Level | Question | Faked | Guards | A proof replaces | Stays a test |
| --- | --- | --- | --- | --- | --- |
| Static | Is the code well formed, typed and layered? | Nothing | Linters, types, import contracts, pattern rules | Some type checks, through refinement types and verified contracts | Everything else; it runs in seconds |
| Unit | Does one module do its job? | Its neighbours | 100% branch coverage, mutation testing | Example tests of a proved postcondition | Golden cases from the source, one sample test per proved contract, all code outside the verified core |
| Property | Does a law hold over many inputs? | Nothing | A shrinking property tester | A proved property | Unproved properties; the fast refuter of mutants |
| Integration | Do the parts work together, end to end? | Only the outside world, as a local server | No fakes of internal parts; a test per failure mode of a dependency | Composition of verified parts, where contracts compose | Glue, configuration, serialization, the real runtime |
| Contract | Does the code agree with what it does not own: generated code, a protocol, the packaging? | Nothing, or a local server | Each test reads the other side from its source of truth | Nothing: the other side is outside the formal system | All of it |
| API | Do public names, signatures and errors keep their promises? | Nothing | A snapshot of the public surface; a breaking-change check | Nothing | All of it |
| System | Does the built artifact install and run? Can every reader use the docs? | Nothing | A clean-install smoke test; site checks for accessibility and links | Nothing | All of it |
| Docs | Does each example in the docs run? | Outside services | Doc tests | Nothing | All of it |
| Live and benchmark | Does it work, and how well, with real providers and real data? | Nothing | Scheduled runs with accuracy and performance budgets | Nothing | All of it |

- Run mutation testing over the pyramid, and use the verifier as a test command for verified modules: a mutant that breaks a proof is killed. A proof then counts toward the mutation score in place of a pile of examples.
- Keep one sample test per proved contract anyway. It costs little, documents the contract, and catches a change in the trusted base or the build that the proof cannot see.
- Gate the unit suite at 100% coverage, and run the other suites without coverage, so a slow end-to-end test cannot stand in for a missing unit test.
- Pick the level by the question the test answers, and give each test one reason to fail.

