// Turn the texts of record_ci_progress.py into a video of the one comment that changes while CI runs.
//
//     node evidence/make_ci_progress_video.mjs texts.json evidence/progress-of-ci.mp4
//
// The texts are the real ones. This draws only the parts of Markdown that they use. It stops when they do not show what a caption says.
import { readFile } from 'node:fs/promises';
import { must, video } from '../scripts/page_check/video.mjs';

const [source, target] = process.argv.slice(2);
const texts = JSON.parse(await readFile(source, 'utf8'));
const failed = texts.findIndex(t => t.text.includes('an input is missing')), last = texts.length - 1;
must(failed > 0 && failed < last, 'the error is there before the end');
must(texts[last].text.includes('## ❌ CI failed'), 'the last text gives the result');
const early = texts[last].minute - texts[failed].minute;
must(early > 20, 'the error comes long before the end');

/** A text as HTML: headings, tables, code, links and lines. The texts have no other Markdown. */
const html = text => text.replace(/<!--.*?-->/s, '').trim().split(/\n\n(?=(?:[^`]|`(?!``))*$|(?:[^`]|`(?!``))*```text)/).map(part => {
  const line = s => s.replace(/\\(.)/g, '$1').replace(/\[([^\]]*)\]\([^)]*\)/g, '<a>$1</a>');
  if (part.startsWith('### ')) return `<h3>${line(part.slice(4))}</h3>`;
  if (part.startsWith('## ')) return `<h2>${line(part.slice(3))}</h2>`;
  if (part.startsWith('```')) return `<pre>${part.split('\n').slice(1, -1).join('\n').replace(/[&<]/g, c => ({ '&': '&amp;', '<': '&lt;' }[c]))}</pre>`;
  if (part.startsWith('|')) {
    return `<table>${part.split('\n').filter((_, i) => i !== 1).map(row => `<tr>${row.slice(2, -2).split(' | ').map(cell => `<td>${line(cell)}</td>`).join('')}</tr>`).join('')}</table>`;
  }
  return `<p>${line(part)}</p>`;
}).join('');

const FAST = 1.5;
let time = 0;
const captions = [], beats = [];
texts.forEach((t, i) => {
  if (i === 0) captions.push([time, 'One comment on the pull request says how far CI is. It changes by itself, about every five minutes.']);
  if (i === failed) captions.push([time, `Minute ${t.minute}: a job failed. The comment shows its error at once, ${early} minutes before the end of CI.`]);
  if (i === failed + 1) captions.push([time, 'The other jobs go on, and the error stays in view.']);
  if (i === last) captions.push([time, `Minute ${t.minute}: the result. It is still the same comment.`]);
  beats.push({ at: time, minute: t.minute, html: html(t.text) });
  time += i === 0 ? 5 : i === failed ? 8 : i === last ? 7 : FAST;
});

const page = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:16px/1.4 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:60px 1fr 88px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:17px}header b{font-size:24px}
main{margin:16px 60px;border:2px solid #66798c;border-radius:10px;padding:0 24px;overflow:hidden;height:540px}h2{font-size:25px;margin:14px 0 8px}h3{font-size:19px;margin:14px 0 6px}
table{border-collapse:collapse}td{border:1px solid #a9b7c6;padding:4px 10px;vertical-align:top}tr:first-child{font-weight:700}td:first-child{white-space:nowrap}p{margin:8px 0}a{color:#0b5cad;text-decoration:underline}
pre{margin:0;background:#f2f5f8;border-radius:8px;padding:10px;font:13px/1.4 "DejaVu Sans Mono",monospace;max-height:236px;overflow:hidden;display:flex;flex-direction:column-reverse}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:23px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>The progress of CI</b><span id="clock"></span></header><main id="comment"></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([beats, captions, t]) {
  const now = beats.filter(b => b.at <= t).at(-1);
  document.getElementById('clock').textContent = `a real run of our CI, played again · minute ${now.minute}`;
  document.getElementById('comment').innerHTML = now.html;
  document.getElementById('cap').textContent = captions.filter(c => c[0] <= t).at(-1)[1];
}

await video({ page, draw, record: beats, captions, end: time, length: time, cover: captions[1][0] + 1, target, same: t => String(beats.filter(b => b.at <= t).length) + captions.filter(c => c[0] <= t).length });
