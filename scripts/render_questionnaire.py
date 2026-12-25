"""Render a questionnaire TOML file as one self-contained interactive HTML page.

    python3 scripts/render_questionnaire.py questionnaires/NNNN-name.toml

Writes questionnaires/NNNN-name.html beside the TOML file. The page shows each
question with its default (preselected), the alternative readings and a box
for the owner's own answer. It builds the full answer text as the owner
clicks, with a Copy button, so the owner pastes one block back into the chat.
The TOML file is the source; never edit the HTML by hand.

A question can also hold these fields:

    kind = "open"        asked in the owner's words: no recommended answer
    must_choose = true   the recommended answer is shown, but not preselected
    after = ["id"]       the questions that must be settled before this one

One round of an interview (proposal 0013, "The interview") sets these fields too:

    round = 2                          makes the file a round of an interview
    understood = "..."                 what the agent understood; the owner corrects it
    settled = [{id = "..", text = ".."}]  the answers so far, by question id
    still_open = [".."]                what later rounds will ask
    out_of_scope = [".."]              what the work leaves out
    requirement = [{id = "..", text = ".."}]             on the last page
    term = [{word = "..", meaning = "..", avoid = ".."}]  on the last page

In a round, each question also has the answer "I do not know". A round has at
most seven questions, and none that depends on a question that is not settled.
The script refuses a file that breaks one of these rules.
"""

import html
import json
import re
import sys
import tomllib
from pathlib import Path

TEMPLATE = r"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<meta name="claude:search" content="An interactive questionnaire for a software project's owner. Each question shows a recommended default, alternative answers and a box for a custom answer. The page builds the full answer text as you choose, with a button to copy it. It looks like a form of question cards under a sky-blue header band.">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Outfit:wght@600&family=Inter:wght@400;600&display=swap" rel="stylesheet">
<style>
:root{color-scheme:light dark;--bg:light-dark(#ffffff,#0b1726);--ink:light-dark(#10223a,#e8eef6);--sky:light-dark(#4fb3e8,#123a5c);--soft:light-dark(#eef6fb,#11233a);--line:light-dark(#cfe0ea,#24405e);--accent:#ff7a1a;--muted:light-dark(#4a5d73,#a9b8c9)}
:root[data-theme=light]{color-scheme:light}:root[data-theme=dark]{color-scheme:dark}
*{box-sizing:border-box;min-width:0}
html,body{margin:0}
body{background:var(--bg);color:var(--ink);font:16px/1.55 Inter,system-ui,sans-serif;overflow-x:clip}
h1,h2{font-family:Outfit,Inter,system-ui,sans-serif;font-weight:600;line-height:1.05;margin:0}
h1{font-size:clamp(32px,5vw,48px)}
h2{font-size:clamp(22px,3vw,28px);margin-block:28px 12px}
.band{padding:clamp(24px,4vw,48px) max(5vw,16px)}
header.band{background:var(--sky);color:#0b1726}
:root[data-theme=dark] header.band{color:#e8eef6}
@media(prefers-color-scheme:dark){:root:not([data-theme=light]) header.band{color:#e8eef6}}
.wrap{max-width:1240px;margin:0 auto}
.sub{font-size:18px;margin:8px 0 0}
.meta{font-size:14px;margin:12px 0 0;opacity:.85}
.figs{display:flex;flex-wrap:wrap;gap:24px;margin-top:20px}
.fig b{display:block;font:600 36px/1 Outfit,Inter,sans-serif}
.fig.changed b{color:var(--accent)}
nav.scroll{display:flex;gap:8px;padding:12px max(5vw,16px);border-bottom:1px solid var(--line);overflow-x:auto;background:var(--bg)}
@media(min-width:900px){nav.scroll{position:sticky;top:0;z-index:2}}
nav a{flex:none;color:var(--ink);text-decoration:none;padding:8px 12px;border:1px solid var(--line);border-radius:999px;font-size:14px}
main{display:grid;grid-template-columns:minmax(0,1fr);gap:24px}
@media(min-width:1000px){main{grid-template-columns:minmax(0,1fr) 380px;align-items:start}aside{position:sticky;top:72px}}
.intro{max-width:70ch}
.note{color:var(--muted);max-width:70ch;margin:0 0 12px}
article{border:1px solid var(--line);border-radius:12px;padding:16px;margin-bottom:14px;background:var(--bg)}
article.changed{border-color:var(--accent);box-shadow:inset 4px 0 0 var(--accent)}
.qhead{display:flex;flex-wrap:wrap;gap:8px;align-items:baseline}
.qid{font:600 18px Outfit,Inter,sans-serif}
.rows{font-size:13px;color:var(--muted)}
.q{margin:6px 0 10px;font-weight:600}
.ex{margin:0 0 10px;padding:8px 12px;border-left:3px solid var(--line);color:var(--muted);max-width:70ch}
label.opt{display:flex;gap:10px;align-items:flex-start;padding:10px;border-radius:8px;cursor:pointer;min-height:44px}
label.opt:hover{background:var(--soft)}
label.opt input{margin-top:4px;width:20px;height:20px;flex:none;accent-color:var(--accent)}
label.opt>span{flex:1}
.tag{font-size:13px;color:var(--muted);display:block}
textarea{width:100%;font:16px/1.4 Inter,system-ui,sans-serif;padding:10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);color:var(--ink)}
textarea.own{margin-top:6px;min-height:72px}
aside{border:1px solid var(--line);border-radius:12px;padding:16px;background:var(--soft)}
aside h2{margin-top:0}
.box{border:1px solid var(--line);border-radius:12px;padding:16px;margin-bottom:14px}
.box h2{margin-top:0}
.box li{margin-bottom:6px}
.missing{color:var(--ink);font-weight:600}
article.missing-answer{border-style:dashed;border-width:2px}
#out{min-height:280px;font:13px/1.45 ui-monospace,Menlo,Consolas,monospace}
.btns{display:flex;flex-wrap:wrap;gap:8px;margin:10px 0}
button{font:600 16px Inter,system-ui,sans-serif;min-height:44px;padding:0 16px;border-radius:8px;border:1px solid var(--line);background:var(--bg);color:var(--ink);cursor:pointer}
button.primary{background:var(--accent);border-color:var(--accent);color:#1a0d00}
:focus-visible{outline:3px solid var(--accent);outline-offset:2px}
#status{font-size:14px;color:var(--muted);min-height:1.5em}
</style>
</head>
<body>
<header class="band"><div class="wrap">
<h1 id="title"></h1>
<p class="sub" id="subtitle"></p>
<p class="meta" id="meta"></p>
<div class="figs"><div class="fig"><b id="nq">0</b>questions</div><div class="fig changed"><b id="nc">0</b>changed from default</div><div class="fig" id="needed"><b id="nm">0</b>still need your answer</div></div>
</div></header>
<nav class="scroll" id="nav"></nav>
<div class="band"><div class="wrap">
<main>
<div><p class="intro" id="intro"></p><div id="known"></div><div id="qs"></div></div>
<aside id="answer">
<h2>Your answer</h2>
<p class="note">Copy this block and paste it into the chat. It lists every question with the answer that applies.</p>
<div class="btns"><button class="primary" id="copy" type="button">Copy answer</button><button id="reset" type="button">Reset all to defaults</button></div>
<p id="status" role="status"></p>
<textarea id="out" readonly aria-label="Answer text to paste"></textarea>
</aside>
</main>
</div></div>
<script id="data" type="application/json">__DATA__</script>
<script>
{
const D = JSON.parse(document.getElementById('data').textContent);
const KEY = 'pdd-questionnaire-' + D.id;
let state = {};
try { state = JSON.parse(localStorage.getItem(KEY) || '{}') || {}; } catch (e) { state = {}; }
const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text != null) n.textContent = text; return n; };
const save = () => { try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (e) {} };
const firstPick = q => q.kind === 'open' ? 'own' : q.must_choose ? '' : 'default';
const mustAnswer = q => firstPick(q) !== 'default';
const choiceOf = q => state[q.id] || { pick: firstPick(q), own: '' };
const answerOf = q => {
  const c = choiceOf(q);
  if (c.pick === 'own' && c.own.trim()) return ['own answer', c.own.trim()];
  if (c.pick === 'unknown') return ['unknown', 'I do not know.'];
  if (c.pick && c.pick.startsWith('alt') && q.alternatives[+c.pick.slice(3)] != null) return ['alternative', q.alternatives[+c.pick.slice(3)]];
  if (mustAnswer(q) && c.pick !== 'default') return ['none', 'NOT ANSWERED YET'];
  return ['default', q.default];
};
const missing = q => answerOf(q)[0] === 'none';
const changed = q => q.kind !== 'open' && !['default', 'none'].includes(answerOf(q)[0]);

document.getElementById('title').textContent = D.title;
document.getElementById('subtitle').textContent = D.subtitle;
const from = D.method_commit ? 'docs/method.md at ' + D.method_commit.slice(0, 7) : '';
document.getElementById('meta').textContent = [D.round && 'Round ' + D.round, from && 'Method: ' + from, 'Source: ' + D.source].filter(Boolean).join(' · ');
document.getElementById('intro').textContent = D.intro;
document.getElementById('nq').textContent = D.question.length;
document.title = D.title;

const nav = document.getElementById('nav');
{ const a = el('a', null, 'Your answer'); a.href = '#answer'; nav.append(a); }
const known = document.getElementById('known');
const box = (title, ...parts) => { const b = el('section', 'box'); b.append(el('h2', null, title), ...parts); known.append(b); };
const listOf = texts => { const u = el('ul'); for (const t of texts) u.append(el('li', null, t)); return u; };
if (D.understood) {
  const ta = el('textarea'); ta.id = 'correction'; ta.placeholder = 'Write what is wrong or missing. Leave it empty if this is right.';
  ta.setAttribute('aria-label', 'Your correction'); ta.value = state['#correction'] || '';
  ta.addEventListener('input', () => { state['#correction'] = ta.value; update(); });
  box('What I understood', el('p', null, D.understood), ta);
}
if (D.requirement.length) box('What will be built', listOf(D.requirement.map(x => x.text)));
if (D.term.length) box('The words we use', listOf(D.term.map(t => t.word + ': ' + t.meaning + (t.avoid ? ' (We do not say: ' + t.avoid + '.)' : ''))));
if (D.settled.length) box('Settled', listOf(D.settled.map(x => x.text)));
if (D.still_open.length) box('Asked later', listOf(D.still_open));
if (D.out_of_scope.length) box('Not part of this work', listOf(D.out_of_scope));
const qs = document.getElementById('qs');
for (const s of D.section) {
  const a = el('a', null, s.title); a.href = '#' + s.id; nav.append(a);
  const h = el('h2', null, s.title); h.id = s.id; qs.append(h);
  if (s.note) qs.append(el('p', 'note', s.note));
  for (const q of D.question.filter(x => x.section === s.id)) {
    const art = el('article'); art.id = 'card-' + q.id;
    const head = el('div', 'qhead');
    head.append(el('span', 'qid', q.title || q.id));
    if (q.rows.length) head.append(el('span', 'rows', 'Rows ' + q.rows.join(', ')));
    art.append(head, el('p', 'q', q.question));
    if (q.example) art.append(el('p', 'ex', 'Example: ' + q.example));
    const opts = q.kind === 'open' ? [] : [['default', q.title ? 'Recommended' : 'Default', q.default]].concat(q.alternatives.map((t, i) => ['alt' + i, q.title ? 'Other answer' : 'Alternative', t]));
    opts.push(['own', q.kind === 'open' ? 'Your answer' : 'Your own answer', '']);
    if (D.round) opts.push(['unknown', 'I do not know', 'Look it up, or show me something to try.']);
    for (const [val, tag, text] of opts) {
      const lab = el('label', 'opt');
      const inp = el('input'); inp.type = 'radio'; inp.name = 'r-' + q.id; inp.value = val; inp.id = 'r-' + q.id + '-' + val;
      inp.checked = choiceOf(q).pick === val;
      const body = el('span'); body.append(el('span', 'tag', tag));
      if (text) body.append(el('span', null, text));
      if (val === 'own') {
        const ta = el('textarea', 'own'); ta.id = 'own-' + q.id; ta.placeholder = 'Write your answer'; ta.value = choiceOf(q).own || '';
        ta.addEventListener('input', () => { state[q.id] = { pick: 'own', own: ta.value }; inp.checked = true; update(); });
        body.append(ta);
      }
      inp.addEventListener('change', () => { state[q.id] = { pick: val, own: (choiceOf(q).own || '') }; update(); });
      lab.append(inp, body); art.append(lab);
    }
    qs.append(art);
  }
}

const out = document.getElementById('out');
function update() {
  save();
  const ch = D.question.filter(changed);
  document.getElementById('nc').textContent = ch.length;
  for (const q of D.question) document.getElementById('card-' + q.id).classList.toggle('changed', changed(q));
  const none = D.question.filter(missing);
  document.getElementById('nm').textContent = none.length;
  document.getElementById('needed').hidden = !D.question.some(mustAnswer);
  for (const q of D.question) document.getElementById('card-' + q.id).classList.toggle('missing-answer', missing(q));
  const lines = ['Answers to ' + D.title + ': ' + D.subtitle + (from ? ' (' + from + ')' : ''),
    'Changed from the recommended answer: ' + (ch.length ? ch.map(q => q.title || q.id).join('; ') : 'none')];
  if (none.length) lines.push('STILL WITHOUT AN ANSWER: ' + none.map(q => q.title || q.id).join('; '));
  lines.push('');
  if (D.understood) {
    const c = (state['#correction'] || '').trim();
    lines.push('What I understood: ' + (c ? 'correct it like this: ' + c : 'no correction'));
  }
  for (const q of D.question) {
    const [kind, text] = answerOf(q);
    lines.push((q.title || q.id) + ' (' + ({ default: 'recommended', none: 'no answer', unknown: 'does not know' }[kind] || (q.kind === 'open' ? 'open question' : kind)) + '): ' + text);
  }
  out.value = lines.join('\n');
}
document.getElementById('copy').addEventListener('click', async () => {
  const st = document.getElementById('status');
  try { await navigator.clipboard.writeText(out.value); st.textContent = D.question.some(missing) ? 'Copied, but some questions still need your answer.' : 'Copied. Paste it into the chat.'; }
  catch (e) { out.focus(); out.select(); st.textContent = 'Copy is blocked here: the text is selected, so press Ctrl+C or Cmd+C.'; }
});
document.getElementById('reset').addEventListener('click', () => {
  state = {};
  for (const q of D.question) {
    for (const i of document.getElementsByName('r-' + q.id)) i.checked = i.value === firstPick(q);
    document.getElementById('own-' + q.id).value = '';
  }
  if (D.understood) document.getElementById('correction').value = '';
  update();
  document.getElementById('status').textContent = 'All answers are back on their defaults.';
});
update();
}
</script>
</body>
</html>
"""


MOST_QUESTIONS = 7
ID = re.compile(r"\b(?:Q\d+|s\d\d|g\d\d|[CR]-?\d{2,})\b")


def problems(data):
    """Fill in the optional fields of a questionnaire, and return what is wrong with it."""
    found = []
    for key in ("settled", "still_open", "out_of_scope", "requirement", "term"):
        data.setdefault(key, [])
    sections = [s["id"] for s in data["section"]]
    ids = [q["id"] for q in data["question"]]
    settled = [s["id"] for s in data["settled"]]
    for i in sorted({i for i in ids if ids.count(i) > 1 or i in settled}):
        found.append(f"{i}: two questions have this id, or it is already settled")
    if "round" in data and len(ids) > MOST_QUESTIONS:
        found.append(f"{len(ids)} questions: a round has at most {MOST_QUESTIONS}; keep the rest for the next one")
    for q in data["question"]:
        q.setdefault("alternatives", [])
        q.setdefault("rows", [])
        name = q["id"]
        if q["section"] not in sections:
            found.append(f"{name}: unknown section {q['section']}")
        for other in q.get("after", []):
            if other in ids:
                found.append(f"{name}: it depends on '{other}', which this page asks: keep it for the next round")
            elif other not in settled:
                found.append(f"{name}: it depends on '{other}', which is not settled")
        if q.get("kind", "choice") not in ("choice", "open"):
            found.append(f"{name}: the kind is \"choice\" or \"open\"")
        is_open = q.get("kind") == "open"
        if is_open and (q.get("default") or q["alternatives"] or q.get("must_choose")):
            found.append(f"{name}: an open question has no recommended answer, no alternatives and no must_choose")
        if not is_open and not q.get("default"):
            found.append(f"{name}: a question that is not open needs a recommended answer")
            continue
        if "title" in q or "round" in data:
            # The house style (CLAUDE.md): a plain title, an example, and "Yes" as the recommended answer.
            if not q.get("title"):
                found.append(f"{name}: a question of an interview needs a title")
            if not q.get("example"):
                found.append(f"{name}: a question with a title also needs an example")
            if not is_open and not q["default"].startswith("Yes"):
                found.append(f"{name}: phrase the question so that the recommended answer starts with \"Yes\"")
            texts = [q.get("title", ""), q["question"], q.get("example", ""), q.get("default", ""), *q["alternatives"]]
            if ID.search(" ".join(texts)):
                found.append(f"{name}: name things instead of citing ids such as Q3, s07 or g92")
    return found


def main():
    src = Path(sys.argv[1])
    data = tomllib.loads(src.read_text())
    if found := problems(data):
        sys.exit("\n".join(found))
    payload = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")
    page = TEMPLATE.replace("__TITLE__", html.escape(data["title"])).replace("__DATA__", payload)
    out = src.with_suffix(".html")
    out.write_text(page)
    print(f"wrote {out}: {len(data['question'])} questions")


if __name__ == "__main__":
    main()
