# Brief: extract the normative statements of the method

This brief is given to two agents in separate contexts. Only the role sentence and the extraction letter differ.
`{ROLE}`, `{LETTER}` and `{DIR}` are filled in by the orchestrator.

---

{ROLE}

<context>
pdd is a tool (a Claude Code plugin plus a driver program) that runs the method described in `{DIR}/method.md`. The
method is the source of truth for the spec of pdd. Before anyone formalizes the method, its normative statements must be
listed, so that a source-coverage matrix can give each one a disposition. A second agent extracts the same list in a
separate context, and the two lists are compared. A rule that you miss and the other agent also misses is never checked
by anything, so completeness matters more than speed.
</context>

<task>
Read `{DIR}/method.md` one section at a time, from the first heading to the last. For each section, list every
normative statement in it: every sentence, list item or table row that requires, forbids, permits or defines something
about the method, the tool, an agent position, a human role or a project that uses the method. Write the list to
`{DIR}/extraction.toml` in the format below. Then write `{DIR}/manifest.txt`: every file you read and every shell
command you ran, one per line.
</task>

<rules>
- Read only `{DIR}/method.md`. Do not read any other file, directory, repository or git history, and do not search the
  web. The comparison is only worth something if the two extractions are independent.
- Write only `{DIR}/extraction.toml` and `{DIR}/manifest.txt`.
- One rule per entry: one actor and one requirement. Split a sentence that states two requirements into two entries,
  because each entry later gets its own disposition.
- `quote` is copied exactly from the file: a contiguous piece of one line, with its Markdown characters (`**`, backticks,
  `|`) left as they are. A program checks each quote against the file and rejects the extraction if one does not match.
  Quote the shortest piece that carries the rule.
- `rule` restates the requirement as one sentence: actor, then must / must not / should / may, then the requirement. Do
  not add anything that the quote does not say. If the quote leaves something open, say so in `note`.
- Include definitions of terms that other rules depend on (for example a guarantee level), with strength `defines`.
- Include the rules in tables, in the "Rejected ideas" sections (as must-not rules) and in checklists.
- Skip motivation, history, comparisons with other methods and the list of sources, unless a sentence there states a
  rule.
- When you are not sure whether a sentence is normative, include it and say why in `note`. A false entry costs one
  line of review; a missed rule costs a gap that nothing checks.
- Number entries `{LETTER}-001`, `{LETTER}-002` and so on, in the order of the file.
</rules>

<format>
The file starts with these four lines, then one `[[rule]]` table per entry.

```toml
# pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
# pdd-stale: false
# pdd-extraction: {LETTER}
# pdd-position: <your position>
```

Fields of each entry:

| Field | Value |
| --- | --- |
| `id` | `{LETTER}-NNN` |
| `section` | The heading path, for example `"The loop > One statement at a time"` |
| `quote` | Exact text from one line of the file |
| `rule` | The rule as one sentence |
| `actor` | One of `driver`, `plugin`, `gate`, `ci`, `orchestrator`, `agent:<position>`, `human:owner`, `human:auditor`, `project`, `report` |
| `strength` | One of `must`, `must-not`, `should`, `should-not`, `may`, `defines` |
| `note` | Optional: an open point, an ambiguity, or why the entry may not be normative |
</format>

<example>
```toml
[[rule]]
id = "{LETTER}-042"
section = "The loop"
quote = "Each mutant carries an input where it differs from the spec, checked by #eval or decide"
rule = "A mutant must carry a distinguishing input where its output differs from the spec, checked mechanically."
actor = "agent:red-team"
strength = "must"
note = "The quote names the checking tools; the rule keeps only the requirement that the check is mechanical."
```
</example>

<finish>
When the file is complete, reply with: the number of entries, the sections where you were least sure, and any rule you
found that contradicts another rule (with both ids). Do not summarize the rules themselves.
</finish>
