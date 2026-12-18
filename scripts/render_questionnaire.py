"""Render a questionnaire TOML file as one self-contained interactive HTML page.

    python3 scripts/render_questionnaire.py questionnaires/NNNN-name.toml

Writes questionnaires/NNNN-name.html beside the TOML file. The page shows each
question with its default (preselected), the alternative readings and a box
for the owner's own answer. It builds the full answer text as the owner
clicks, with a Copy button, so the owner pastes one block back into the chat.
The TOML file is the source; never edit the HTML by hand.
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
.tag{font-size:13px;color:var(--muted);display:block}
textarea{width:100%;font:16px/1.4 Inter,system-ui,sans-serif;padding:10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);color:var(--ink)}
textarea.own{margin-top:6px;min-height:72px}
aside{border:1px solid var(--line);border-radius:12px;padding:16px;background:var(--soft)}
aside h2{margin-top:0}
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
<div class="figs"><div class="fig"><b id="nq">0</b>questions</div><div class="fig changed"><b id="nc">0</b>changed from default</div></div>
</div></header>
<nav class="scroll" id="nav"></nav>
<div class="band"><div class="wrap">
<main>
<div><p class="intro" id="intro"></p><div id="qs"></div></div>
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
const choiceOf = q => state[q.id] || { pick: 'default', own: '' };
const answerOf = q => {
  const c = choiceOf(q);
  if (c.pick === 'own' && c.own.trim()) return ['own answer', c.own.trim()];
  if (c.pick && c.pick.startsWith('alt') && q.alternatives[+c.pick.slice(3)] != null) return ['alternative', q.alternatives[+c.pick.slice(3)]];
  return ['default', q.default];
};
const changed = q => answerOf(q)[0] !== 'default';

document.getElementById('title').textContent = D.title;
document.getElementById('subtitle').textContent = D.subtitle;
document.getElementById('meta').textContent = 'Method: docs/method.md at ' + D.method_commit.slice(0, 7) + ' · Source: ' + D.source;
document.getElementById('intro').textContent = D.intro;
document.getElementById('nq').textContent = D.question.length;
document.title = D.title;

const nav = document.getElementById('nav');
{ const a = el('a', null, 'Your answer'); a.href = '#answer'; nav.append(a); }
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
    const opts = [['default', q.title ? 'Recommended' : 'Default', q.default]].concat(q.alternatives.map((t, i) => ['alt' + i, q.title ? 'Other answer' : 'Alternative', t]));
    opts.push(['own', 'Your own answer', '']);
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
  const lines = ['Answers to ' + D.title + ': ' + D.subtitle + ' (docs/method.md at ' + D.method_commit.slice(0, 7) + ')',
    'Changed from the recommended answer: ' + (ch.length ? ch.map(q => q.title || q.id).join('; ') : 'none'), ''];
  for (const q of D.question) {
    const [kind, text] = answerOf(q);
    lines.push((q.title || q.id) + ' (' + (kind === 'default' ? 'recommended' : kind) + '): ' + text);
  }
  out.value = lines.join('\n');
}
document.getElementById('copy').addEventListener('click', async () => {
  const st = document.getElementById('status');
  try { await navigator.clipboard.writeText(out.value); st.textContent = 'Copied. Paste it into the chat.'; }
  catch (e) { out.focus(); out.select(); st.textContent = 'Copy is blocked here: the text is selected, so press Ctrl+C or Cmd+C.'; }
});
document.getElementById('reset').addEventListener('click', () => {
  state = {};
  for (const q of D.question) {
    document.getElementById('r-' + q.id + '-default').checked = true;
    document.getElementById('own-' + q.id).value = '';
  }
  update();
  document.getElementById('status').textContent = 'All answers are back on their defaults.';
});
update();
}
</script>
</body>
</html>
"""


def main():
    src = Path(sys.argv[1])
    data = tomllib.loads(src.read_text())
    ids = [s["id"] for s in data["section"]]
    for q in data["question"]:
        if q["section"] not in ids:
            sys.exit(f"{q['id']}: unknown section {q['section']}")
        q.setdefault("alternatives", [])
        q.setdefault("rows", [])
        if "title" in q:
            # The house style (CLAUDE.md): a plain title, an example, and "Yes" as the recommended answer.
            if not q.get("example"):
                sys.exit(f"{q['id']}: a question with a title also needs an example")
            if not q["default"].startswith("Yes"):
                sys.exit(f"{q['id']}: phrase the question so that the recommended answer starts with \"Yes\"")
            if re.search(r"\b(?:Q\d+|s\d\d|g\d\d|[CR]-?\d{2,})\b", " ".join([q["title"], q["question"], q["example"], q["default"], *q["alternatives"]])):
                sys.exit(f"{q['id']}: name things instead of citing ids such as Q3, s07 or g92")
    payload = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")
    page = TEMPLATE.replace("__TITLE__", html.escape(data["title"])).replace("__DATA__", payload)
    out = src.with_suffix(".html")
    out.write_text(page)
    print(f"wrote {out}: {len(data['question'])} questions")


if __name__ == "__main__":
    main()
