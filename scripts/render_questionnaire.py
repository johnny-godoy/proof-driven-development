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

A question with a title shows its answers as pictures, or says why not. Give one of these:

    path.default = ["The review finds a gap", "You: decide"]   what happens after an answer, as boxes with arrows.
    path.1 = ["The review finds a gap", "The agent repairs it"]   "1" is the first alternative. "You: " marks what
                                   the owner does. Each step has at most 60 characters.
    image = {file = "x.png", alt = "..", caption = ".."}
    video = {file = "x.mp4", poster = "x.jpg", captions = "x.vtt", text = "..", caption = ".."}
                                   `text` tells the whole video in words; the poster shows before it plays
    no_picture = "why"             printed by this script, not on the page

A file name is relative to the TOML file, and the page holds the file itself. The page must work with a keyboard, a screen
reader, a narrow screen and both themes: scripts/page_check/check.mjs tests that in a browser.

`pdd questions` writes such a file with everything that waits for the owner, and renders it with this script. No agent wrote
its questions, so it recommends nothing, and the rules about the words do not count for it:

    written_by = "pdd"        the answer text also gets one line that `pdd questions --take` reads
    waiting = [".."]          what waits for the owner and is no question, such as a merge
    kind = "decision"         only `alternatives`, and none is recommended
    asks.1 = [{name = "why", label = "Which rule allows it?"}]   what the first answer needs in words. With `date = true`
                              it asks for a date, and `min` and `max` are its limits. With `may_be_empty = true` the answer
                              also counts without these words
    said = ".."               the words of a session or a gate, shown as they are
    items = [".."]            a list under the question
    cards = [{level = "..", why = "..", claim = "..", source = "..", wrong = "..", file = "..", text = ".."}]
                              one card for each statement: `wrong` is a wrong version that it rejects, and `text` is the file.
                              A card without `source` or `wrong` says that it is missing
    protected = {note = "..", files = [".."]}   what changed in the protected files since the last approval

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

import base64
import html
import json
import mimetypes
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
<meta name="claude:search" content="An interactive questionnaire for a software project's owner. Each question shows a recommended default, alternative answers and a box for a custom answer. The page builds the full answer text as you choose, with a button to copy it. Small flow pictures show what happens after each answer. It looks like a form of question cards under a sky-blue header band.">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Outfit:wght@600&family=Inter:wght@400;600&display=swap" rel="stylesheet">
<style>
:root{color-scheme:light dark;--bg:light-dark(#ffffff,#0b1726);--ink:light-dark(#10223a,#e8eef6);--sky:light-dark(#4fb3e8,#123a5c);--soft:light-dark(#eef6fb,#11233a);--line:light-dark(#cfe0ea,#24405e);--accent:#ff7a1a;--mark:light-dark(#a84300,#ff9d57);--edge:light-dark(#66798c,#8397ac);--you:light-dark(#fff0e4,#3a2413);--muted:light-dark(#4a5d73,#a9b8c9)}
:root[data-theme=light]{color-scheme:light}:root[data-theme=dark]{color-scheme:dark}
*{box-sizing:border-box;min-width:0}
html,body{margin:0}
html{scroll-padding-top:80px}
.skip{position:absolute;left:-999px;top:8px;z-index:9;background:var(--bg);color:var(--ink);padding:12px 16px;border:2px solid var(--mark);border-radius:8px}
.skip:focus{left:16px}
body{background:var(--bg);color:var(--ink);font:16px/1.55 Inter,system-ui,sans-serif;overflow-x:clip}
h1,h2,h3{font-family:Outfit,Inter,system-ui,sans-serif;font-weight:600;line-height:1.05;margin:0}
h1{font-size:clamp(32px,5vw,48px)}
h2{font-size:clamp(22px,3vw,28px);margin-block:28px 12px}
.band{padding:clamp(24px,4vw,48px) max(5vw,16px)}
header.band{background:var(--sky);color:#0b1726}
:root[data-theme=dark] header.band{color:#e8eef6}
@media(prefers-color-scheme:dark){:root:not([data-theme=light]) header.band{color:#e8eef6}}
.wrap{max-width:1240px;margin:0 auto}
.sub{font-size:18px;margin:8px 0 0}
.meta{font-size:14px;margin:12px 0 0}
.figs{display:flex;flex-wrap:wrap;gap:24px;margin-top:20px}
.fig b{display:block;font:600 36px/1 Outfit,Inter,sans-serif}
nav.scroll{display:flex;gap:8px;padding:12px max(5vw,16px);border-bottom:1px solid var(--line);overflow-x:auto;background:var(--bg)}
@media(min-width:900px){nav.scroll{position:sticky;top:0;z-index:2}}
nav a{flex:none;color:var(--ink);text-decoration:none;padding:8px 12px;border:1px solid var(--line);border-radius:999px;font-size:14px}
main{display:grid;grid-template-columns:minmax(0,1fr);gap:24px}
@media(min-width:1000px){main{grid-template-columns:minmax(0,1fr) 380px;align-items:start}aside{position:sticky;top:72px}}
.intro{max-width:70ch}
.note{color:var(--muted);max-width:70ch;margin:0 0 12px}
article{border:1px solid var(--line);border-radius:12px;padding:16px;margin-bottom:14px;background:var(--bg)}
article.changed{border-color:var(--mark);box-shadow:inset 4px 0 0 var(--mark)}
.state{font-size:14px;font-weight:600;color:var(--mark)}
.state:empty{display:none}
.qhead{display:flex;flex-wrap:wrap;gap:8px;align-items:baseline}
.qid{font-size:18px}
.rows{font-size:13px;color:var(--muted)}
.q{margin:6px 0 10px;font-weight:600}
.ex{margin:0 0 10px;padding:8px 12px;border-left:3px solid var(--line);color:var(--muted);max-width:70ch}
.choice{border:1px solid var(--line);border-radius:10px;margin-top:8px}
.choice:has(input:checked){border:2px solid var(--mark)}
.path{list-style:none;display:flex;flex-wrap:wrap;gap:8px 26px;margin:0;padding:2px 12px 12px 14px;font-size:14px;line-height:1.35}
.path li{position:relative;display:flex;align-items:center;max-width:205px;padding:8px 12px;border:1px solid var(--edge);border-radius:8px;background:var(--soft)}
.path li:not(:last-child)::after{content:"";position:absolute;right:-22px;top:50%;width:18px;height:10px;transform:translateY(-50%);background:var(--edge);clip-path:polygon(0 40%,60% 40%,60% 0,100% 50%,60% 100%,60% 60%,0 60%)}
.path li.you{background:var(--you);border:2px solid var(--mark);border-radius:20px;font-weight:600}
.said{margin:0 0 10px;padding:10px 12px;border:1px solid var(--line);border-radius:8px;background:var(--soft);white-space:pre-wrap;overflow-wrap:anywhere}
.items{margin:0 0 12px;padding-left:28px;max-width:70ch}.items li{margin-bottom:6px;overflow-wrap:anywhere}
.cards{list-style:none;margin:0 0 12px;padding:0}.cards>li{border:1px solid var(--edge);border-radius:12px;padding:14px;margin-bottom:12px;overflow-wrap:anywhere}
.level{display:inline-block;padding:2px 10px;border:1px solid var(--edge);border-radius:999px;background:var(--soft);font-size:14px;font-weight:600}
.cards h4{font-size:17px;line-height:1.4;margin:10px 0}.cards p{margin:0 0 8px;max-width:70ch}.cards .wrong{padding:10px 12px;border:2px dashed var(--mark);border-radius:8px;background:var(--you)}
.cards b{display:block}summary{cursor:pointer;min-height:44px;padding:10px 0}.cards pre{margin:0;padding:10px;border-radius:8px;background:var(--soft);font:13px/1.45 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere}
.ask{display:block;margin:0 12px 12px;font-size:14px;font-weight:600}
.ask input,.ask textarea{display:block;margin-top:4px;min-height:44px}
.ask input{font:16px/1.4 Inter,system-ui,sans-serif;padding:8px 10px;border:1px solid var(--edge);border-radius:8px;background:var(--bg);color:var(--ink)}
figure{margin:0 0 12px}figure img,figure video{display:block;max-width:100%;height:auto;border:1px solid var(--edge);border-radius:8px}figcaption{font-size:14px;color:var(--muted);margin-top:6px;max-width:70ch}
@media(max-width:600px){.path{flex-direction:column;gap:22px;padding-left:12px}.path li{max-width:none}.path li:not(:last-child)::after{right:auto;left:18px;top:auto;bottom:-17px;transform:rotate(90deg)}}
@media(forced-colors:active){.path li:not(:last-child)::after{background:CanvasText;forced-color-adjust:none}}
label.opt{display:flex;gap:10px;align-items:flex-start;padding:10px;border-radius:8px;cursor:pointer;min-height:44px}
label.opt:hover{background:var(--soft)}
label.opt input{margin-top:4px;width:20px;height:20px;flex:none;accent-color:var(--accent)}
label.opt>span{flex:1}
.tag{font-size:13px;color:var(--muted);display:block}
textarea{width:100%;font:16px/1.4 Inter,system-ui,sans-serif;padding:10px;border:1px solid var(--edge);border-radius:8px;background:var(--bg);color:var(--ink)}
textarea.own{display:block;width:calc(100% - 24px);margin:0 12px 12px;min-height:72px}
::placeholder{color:var(--muted);opacity:1}
aside{border:1px solid var(--line);border-radius:12px;padding:16px;background:var(--soft)}
aside h2{margin-top:0}
.box{border:1px solid var(--line);border-radius:12px;padding:16px;margin-bottom:14px}
.box h2{margin-top:0}
.box li{margin-bottom:6px}
.missing{color:var(--ink);font-weight:600}
article.missing-answer{border-style:dashed;border-width:2px}
#out{min-height:280px;font:13px/1.45 ui-monospace,Menlo,Consolas,monospace}
.btns{display:flex;flex-wrap:wrap;gap:8px;margin:10px 0}
button{font:600 16px Inter,system-ui,sans-serif;min-height:44px;padding:0 16px;border-radius:8px;border:1px solid var(--edge);background:var(--bg);color:var(--ink);cursor:pointer}
button.primary{background:var(--accent);border-color:var(--accent);color:#1a0d00}
:focus-visible,.ask input:focus,.ask input:focus-within,video:focus,video:focus-within{outline:3px solid var(--mark);outline-offset:2px}
#status{font-size:14px;color:var(--muted);min-height:1.5em}
</style>
</head>
<body>
<a class="skip" href="#qs">Go to the questions</a>
<noscript><p class="band">This page needs JavaScript to show its questions.</p></noscript>
<header class="band"><div class="wrap">
<h1 id="title"></h1>
<p class="sub" id="subtitle"></p>
<p class="meta" id="meta"></p>
<div class="figs"><div class="fig"><b id="nq">0</b>questions</div><div class="fig changed"><b id="nc">0</b>changed from default</div><div class="fig" id="needed"><b id="nm">0</b>still need your answer</div></div>
</div></header>
<nav class="scroll" id="nav" aria-label="Parts of this page"></nav>
<div class="band"><div class="wrap">
<main>
<div><p class="intro" id="intro"></p><div id="known"></div><div id="qs" tabindex="-1"></div></div>
<aside id="answer" aria-labelledby="answer-title">
<h2 id="answer-title">Your answer</h2>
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
const firstPick = q => q.kind === 'open' ? 'own' : q.must_choose || q.kind === 'decision' ? '' : 'default';
const asksOf = (q, pick) => (q.asks || {})[pick.startsWith('alt') ? +pick.slice(3) + 1 : 'default'] || [];
const wordOf = (q, pick, name) => (choiceOf(q).words || {})[pick + '.' + name] || '';
const put = (q, change) => { state[q.id] = { ...choiceOf(q), ...change }; update(); };
const mustAnswer = q => firstPick(q) !== 'default';
const choiceOf = q => state[q.id] || { pick: firstPick(q), own: '' };
const answerOf = q => {
  const c = choiceOf(q);
  if (c.pick === 'own' && c.own.trim()) return ['own answer', c.own.trim()];
  if (c.pick === 'unknown') return ['unknown', 'I do not know.'];
  const asks = asksOf(q, c.pick || '');
  if (asks.length && asks.every(a => a.may_be_empty || wordOf(q, c.pick, a.name).trim())) {
    return ['alternative', [q.alternatives[+c.pick.slice(3)], ...asks.filter(a => wordOf(q, c.pick, a.name).trim()).map(a => a.label + ' ' + wordOf(q, c.pick, a.name).trim())].join(' ')];
  }
  if (asks.length) return ['none', 'NOT ANSWERED YET: this answer needs your words'];
  if (c.pick && c.pick.startsWith('alt') && q.alternatives[+c.pick.slice(3)] != null) return ['alternative', q.alternatives[+c.pick.slice(3)]];
  if (mustAnswer(q) && c.pick !== 'default') return ['none', 'NOT ANSWERED YET'];
  return ['default', q.default];
};
const missing = q => answerOf(q)[0] === 'none';
const changed = q => !['open', 'decision'].includes(q.kind) && !['default', 'none'].includes(answerOf(q)[0]);

document.getElementById('title').textContent = D.title;
document.getElementById('subtitle').textContent = D.subtitle;
const from = D.method_commit ? 'docs/method.md at ' + D.method_commit.slice(0, 7) : '';
document.getElementById('meta').textContent = [D.round && 'Round ' + D.round, from && 'Method: ' + from, 'Source: ' + D.source].filter(Boolean).join(' · ');
document.getElementById('intro').textContent = D.intro;
document.getElementById('nq').textContent = D.question.length;
document.title = D.title;
if (D.written_by) { document.querySelector('.fig.changed').hidden = true; document.getElementById('reset').textContent = 'Remove all answers'; }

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
if (D.waiting.length) box('This waits for you too', listOf(D.waiting));
if (D.out_of_scope.length) box('Not part of this work', listOf(D.out_of_scope));
const qs = document.getElementById('qs');
for (const s of D.section) {
  const a = el('a', null, s.title); a.href = '#' + s.id; nav.append(a);
  const h = el('h2', null, s.title); h.id = s.id; qs.append(h);
  if (s.note) qs.append(el('p', 'note', s.note));
  for (const q of D.question.filter(x => x.section === s.id)) {
    const art = el('article'); art.id = 'card-' + q.id;
    const head = el('div', 'qhead');
    const name = el('h3', 'qid', q.title || q.id); name.id = 'name-' + q.id;
    const st = el('span', 'state'); st.id = 'state-' + q.id;
    head.append(name, st);
    if (q.rows.length) head.append(el('span', 'rows', 'Rows ' + q.rows.join(', ')));
    const ask = el('p', 'q', q.question); ask.id = 'ask-' + q.id;
    art.append(head, ask);
    if (q.said) art.append(el('p', 'said', q.said));
    if (q.items) { const u = el('ol', 'items'); for (const t of q.items) u.append(el('li', null, t)); art.append(u); }
    if (q.cards) {
      const all = el('ol', 'cards'); all.setAttribute('role', 'list');
      q.cards.forEach((c, i) => {
        const one = el('li'), part = (cls, name, text) => { const p = el('p', cls); p.append(el('b', null, name), text); one.append(p); };
        one.append(el('span', 'level', c.level), el('p', 'note', c.why), el('h4', null, (i + 1) + '. ' + c.claim));
        part(null, 'Where it comes from', c.source || 'The statement does not say.');
        if (c.wrong) part('wrong', 'A wrong version, which this statement rejects', c.wrong);
        else part(null, 'A wrong version', 'The record names none that this statement rejects.');
        const d = el('details'); d.append(el('summary', null, 'Show the statement as the verifier reads it'), el('p', 'note', c.file), el('pre', null, c.text));
        one.append(d); all.append(one);
      });
      art.append(all);
    }
    if (q.protected) {
      art.append(el('h4', null, 'What changed in the files that decide what counts as checked'), el('p', 'note', q.protected.note));
      if (q.protected.files.length) { const u = el('ul', 'items'); for (const t of q.protected.files) u.append(el('li', null, t)); art.append(u); }
    }
    if (q.example) { const e = el('p', 'ex', 'Example: ' + q.example); e.id = 'ex-' + q.id; art.append(e); }
    if (q.image) {
      const f = el('figure'), im = el('img'); im.src = q.image.src; im.alt = q.image.alt;
      f.append(im, el('figcaption', null, q.image.caption)); art.append(f);
    }
    if (q.video) {
      const f = el('figure'), v = el('video'), t = el('track'), d = el('details');
      v.controls = true; v.preload = 'metadata'; v.src = q.video.src; v.poster = q.video.first; v.setAttribute('aria-label', q.video.caption);
      t.kind = 'captions'; t.srclang = 'en'; t.label = 'English'; t.default = true; t.src = q.video.track; v.append(t);
      d.append(el('summary', null, 'Read the video as text'), el('p', null, q.video.text));
      f.append(v, el('figcaption', null, q.video.caption), d); art.append(f);
    }
    const group = el('div'); group.setAttribute('role', 'radiogroup');
    group.setAttribute('aria-labelledby', name.id + ' ' + ask.id);
    if (q.example) group.setAttribute('aria-describedby', 'ex-' + q.id);
    const others = q.alternatives.map((t, i) => ['alt' + i, q.kind === 'decision' ? '' : q.title ? 'Other answer' : 'Alternative', t]);
    const opts = q.kind === 'open' ? [] : q.kind === 'decision' ? others : [['default', q.title ? 'Recommended' : 'Default', q.default]].concat(others);
    if (q.kind !== 'decision') opts.push(['own', q.kind === 'open' ? 'Your answer' : 'Your own answer', '']);
    if (D.round) opts.push(['unknown', 'I do not know', 'Look it up, or show me something to try.']);
    for (const [val, tag, text] of opts) {
      const choice = el('div', 'choice');
      const lab = el('label', 'opt');
      const inp = el('input'); inp.type = 'radio'; inp.name = 'r-' + q.id; inp.value = val; inp.id = 'r-' + q.id + '-' + val;
      inp.checked = choiceOf(q).pick === val;
      const body = el('span'); if (tag) body.append(el('span', 'tag', tag));
      if (text) body.append(el('span', null, text));
      inp.addEventListener('change', () => put(q, { pick: val }));
      lab.append(inp, body); choice.append(lab);
      const steps = q.path && q.path[val === 'default' ? val : val.startsWith('alt') ? String(+val.slice(3) + 1) : ''];
      if (steps) {
        const ol = el('ol', 'path'); ol.id = 'path-' + q.id + '-' + val; ol.setAttribute('role', 'list');
        ol.setAttribute('aria-label', 'What happens then');
        for (const step of steps) ol.append(el('li', step.startsWith('You: ') ? 'you' : null, step));
        inp.setAttribute('aria-describedby', ol.id); choice.append(ol);
      }
      for (const a of asksOf(q, val)) {
        const need = el('label', 'ask', a.label), box = el(a.date ? 'input' : 'textarea');
        box.id = 'ask-' + q.id + '-' + val + '-' + a.name; box.className = 'words-' + q.id;
        if (a.date) { box.type = 'date'; box.min = a.min; box.max = a.max; }
        box.value = wordOf(q, val, a.name);
        box.addEventListener('input', () => { inp.checked = true; put(q, { pick: val, words: { ...choiceOf(q).words, [val + '.' + a.name]: box.value } }); });
        need.append(box); choice.append(need);
      }
      if (val === 'own') {
        const ta = el('textarea', 'own'); ta.id = 'own-' + q.id; ta.placeholder = 'Write your answer'; ta.value = choiceOf(q).own || '';
        ta.setAttribute('aria-label', 'Your own answer: ' + (q.title || q.id));
        ta.addEventListener('input', () => { inp.checked = true; put(q, { pick: 'own', own: ta.value }); });
        choice.append(ta);
      }
      group.append(choice);
    }
    art.append(group);
    qs.append(art);
  }
}

const out = document.getElementById('out');
function update() {
  save();
  const ch = D.question.filter(changed);
  document.getElementById('nc').textContent = ch.length;
  for (const q of D.question) {
    document.getElementById('card-' + q.id).classList.toggle('changed', changed(q));
    document.getElementById('state-' + q.id).textContent = missing(q) ? 'Needs your answer' : changed(q) ? 'Changed by you' : '';
  }
  const none = D.question.filter(missing);
  document.getElementById('nm').textContent = none.length;
  document.getElementById('needed').hidden = !D.question.some(mustAnswer);
  for (const q of D.question) document.getElementById('card-' + q.id).classList.toggle('missing-answer', missing(q));
  const lines = ['Answers to ' + D.title + ': ' + D.subtitle + (from ? ' (' + from + ')' : ''),
    ...(D.written_by ? [] : ['Changed from the recommended answer: ' + (ch.length ? ch.map(q => q.title || q.id).join('; ') : 'none')])];
  if (none.length) lines.push('STILL WITHOUT AN ANSWER: ' + none.map(q => q.title || q.id).join('; '));
  lines.push('');
  if (D.understood) {
    const c = (state['#correction'] || '').trim();
    lines.push('What I understood: ' + (c ? 'correct it like this: ' + c : 'no correction'));
  }
  for (const q of D.question) {
    const [kind, text] = answerOf(q);
    lines.push((q.title || q.id) + ' (' + ({ default: 'recommended', none: 'no answer', unknown: 'does not know' }[kind] || (q.kind === 'open' ? 'open question' : q.kind === 'decision' ? 'your decision' : kind)) + '): ' + text);
  }
  if (D.written_by) {
    // The words can hold anything, so this is JSON on one line.
    const given = D.question.filter(q => !missing(q)).map(q => {
      const c = choiceOf(q);
      if (c.pick === 'own') return { question: q.id, pick: 0, words: { text: c.own.trim() } };
      return { question: q.id, pick: +c.pick.slice(3) + 1, words: Object.fromEntries(asksOf(q, c.pick).map(a => [a.name, wordOf(q, c.pick, a.name).trim()])) };
    });
    lines.push('', 'The next line is for pdd. Leave it as it is.', JSON.stringify({ pdd_answers: given }));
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
    const own = document.getElementById('own-' + q.id);
    if (own) own.value = '';
    for (const w of document.getElementsByClassName('words-' + q.id)) w.value = '';
  }
  if (D.understood) document.getElementById('correction').value = '';
  update();
  document.getElementById('status').textContent = D.written_by ? 'All answers are removed.' : 'All answers are back on their defaults.';
});
update();
}
</script>
</body>
</html>
"""


MOST_QUESTIONS = 7
LONGEST_STEP = 60
# The records up to this number are older than the rule that a question shows its answers. Nobody edits a record.
LAST_WITHOUT_PICTURES = 13
ID = re.compile(r"\b(?:Q\d+|s\d\d|g\d\d|[CR]-?\d{2,})\b")


def picture_problems(q):
    """What is wrong with the pictures of one question, or None when it has none."""
    found, name = [], q["id"]
    path = q.get("path", {})
    if path:
        first = {} if q.get("kind") == "decision" else {"default": q.get("default")}
        answers = first | {str(i + 1): a for i, a in enumerate(q["alternatives"])}
        for key in path.keys() - answers.keys():
            found.append(f"{name}: path.{key} is no answer of this question")
        for key in answers.keys() - path.keys():
            found.append(f"{name}: path.{key} is missing: show every answer, so the owner can compare them")
        for step in (s for steps in path.values() for s in steps):
            if len(step) > LONGEST_STEP:
                found.append(f"{name}: a step has more than {LONGEST_STEP} characters: {step}")
        if len({tuple(steps) for steps in path.values()}) < len(path):
            found.append(f"{name}: two answers have the same path, so the picture shows no difference")
    for kind, fields in (("image", ("file", "alt", "caption")), ("video", ("file", "poster", "captions", "text", "caption"))):
        if kind in q:
            found += [f"{name}: the {kind} needs `{f}`, for people who cannot see or hear it" for f in fields if not q[kind].get(f)]
    if not any(k in q for k in ("path", "image", "video", "no_picture")):
        found.append(f"{name}: show the answers with a path, an image or a video, or say why not in no_picture")
    if "no_picture" in q and not q["no_picture"]:
        found.append(f"{name}: no_picture needs the reason")
    return found


def needs_pictures(data):
    return not (data["id"].isdigit() and int(data["id"]) <= LAST_WITHOUT_PICTURES)


def data_uri(path):
    kind = "text/vtt" if path.suffix == ".vtt" else mimetypes.guess_type(path)[0]
    return f"data:{kind};base64,{base64.b64encode(path.read_bytes()).decode()}"


def embed(data, folder):
    """Put the pictures and videos into the page, so that it stays one file."""
    for q in data["question"]:
        if "image" in q:
            q["image"]["src"] = data_uri(folder / q["image"]["file"])
        if "video" in q:
            q["video"] |= {
                "src": data_uri(folder / q["video"]["file"]),
                "first": data_uri(folder / q["video"]["poster"]),
                "track": data_uri(folder / q["video"]["captions"]),
            }


def problems(data):
    """Fill in the optional fields of a questionnaire, and return what is wrong with it."""
    found = []
    for key in ("waiting", "settled", "still_open", "out_of_scope", "requirement", "term"):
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
        if q.get("kind", "choice") not in ("choice", "open", "decision"):
            found.append(f"{name}: the kind is \"choice\", \"open\" or \"decision\"")
        for key in q.get("asks", {}):
            if not key.isdigit() or not 1 <= int(key) <= len(q["alternatives"]):
                found.append(f"{name}: asks.{key} is no other answer of this question")
        if q.get("kind") == "decision":
            if len(q["alternatives"]) < 2 or q.get("default"):
                found.append(f"{name}: a decision has two or more alternatives and no recommended answer")
            if "written_by" not in data:
                found.append(f"{name}: only pdd asks without a recommended answer: say what you recommend")
        is_open = q.get("kind") == "open"
        if is_open and (q.get("default") or q["alternatives"] or q.get("must_choose")):
            found.append(f"{name}: an open question has no recommended answer, no alternatives and no must_choose")
        if not is_open and q.get("kind") != "decision" and not q.get("default"):
            found.append(f"{name}: a question that is not open needs a recommended answer")
            continue
        if "title" in q or "round" in data:
            if needs_pictures(data):
                found += picture_problems(q)
            if "written_by" in data:
                continue
            # The house style (CLAUDE.md): a plain title, an example, a picture, and "Yes" as the recommended answer.
            if not q.get("title"):
                found.append(f"{name}: a question of an interview needs a title")
            if not q.get("example"):
                found.append(f"{name}: a question with a title also needs an example")
            if q.get("default") and not q["default"].startswith("Yes"):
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
    embed(data, src.parent)
    for q in data["question"]:
        if "no_picture" in q:
            print(f"no picture for {q['id']}: {q['no_picture']}")
    payload = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")
    page = TEMPLATE.replace("__TITLE__", html.escape(data["title"])).replace("__DATA__", payload)
    out = src.with_suffix(".html")
    out.write_text(page)
    print(f"wrote {out}: {len(data['question'])} questions")


if __name__ == "__main__":
    main()
