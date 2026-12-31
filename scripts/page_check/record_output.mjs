// Turn what a script printed into a video of a terminal:
//
//     node record_output.mjs "Title" printed.txt target.mp4
//
// A line that starts with "# " becomes the caption, one that starts with "$ " is typed, and each other line appears as it is. The
// rows of a table become a table, with a color for pass and fail. The words and their order are those of the script. Only the
// speed is made up: slow enough to read, without the waits. Needs what video.mjs needs.
import { readFile } from 'node:fs/promises';
import { must, video } from './video.mjs';

const [title, source, target] = process.argv.slice(2);
const LONGEST = 75;
const lines = (await readFile(source, 'utf8')).replace(/\x1b\[[0-9;]*m/g, '').replace(/\s+$/, '').split('\n').map(l => l.replace(/\r/g, ''));
must(lines.some(l => l.trim()), 'something was printed');

// Each beat shows one more line, or one more part of a command.
const beats = [], captions = [];
let time = 0, unread = 0;
/** Wait until a person has read the lines that came since the last wait. */
const read = () => { time += Math.min(7, Math.max(1.5, unread * 0.4)); unread = 0; };
const add = (seconds, beat) => { beats.push({ at: time, part: captions.length, ...beat }); time += seconds; };
if (!lines[0].startsWith('# ')) captions.push([0, title]);
lines.forEach((line, n) => {
  if (line.startsWith('# ')) {
    if (beats.length) read();
    captions.push([time, line.slice(2).replace(/:$/, '')]);
    time += 1.2;
  } else if (line.startsWith('$ ')) {
    if (unread) read();
    for (let end = 2; end < line.length; end += 3) add(0.1, { line: n, text: line.slice(0, end) });
    add(0.7, { line: n, text: line });
  } else {
    add(line.trim() ? 0.1 : 0.02, { line: n, text: line });
    unread += line.trim() ? 1 : 0;
  }
});
read();
time += 1.5;
const fit = Math.min(1, LONGEST / time);
beats.forEach(b => { b.at *= fit; });
captions.forEach(c => { c[0] *= fit; });

const page = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:17px/1.35 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:56px 1fr 96px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between}header b{font-size:24px}
main{padding:14px 28px;min-height:0}#term{background:#10223a;color:#e8eef6;border-radius:10px;padding:16px 20px;height:100%;overflow:hidden;font:19px/1.45 "DejaVu Sans Mono",monospace}
#term div{white-space:pre-wrap;overflow-wrap:anywhere;min-height:1.45em}#term .typed{color:#ffc79b;font-weight:600;margin-top:4px}
table{border-collapse:collapse;margin:4px 0;font:17px/1.35 Inter,"DejaVu Sans",sans-serif}td,th{border:1px solid #58708c;padding:5px 12px;text-align:left}th{background:#22384f}
.ok,.no,.out,.head{font-weight:700}td.ok,td.no,td.out{white-space:nowrap}.ok{color:#8fe39a}.no{color:#ffb0a6}.out{color:#c6d2de}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:25px;line-height:1.25;font-weight:600;text-align:center;padding:0 40px}
</style><header><b id="title"></b><span>The real output, without the waits</span></header><main><div id="term"></div></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([D, captions, t]) {
  const $ = i => document.getElementById(i), esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
  // Each caption starts with an empty screen, as soon as there is something to show.
  const seen = D.beats.filter(b => b.at <= t), shown = new Map(seen.filter(b => b.part === seen.at(-1).part).map(b => [b.line, b.text]));
  const mark = { pass: ['ok', '✓ pass'], fail: ['no', '✗ fail'], broken: ['no', '✗ broken'], 'left out': ['out', '– left out'] };
  const cell = s => mark[s] ? `<td class="${mark[s][0]}">${mark[s][1]}</td>` : `<td>${esc(s).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`(.+?)`/g, '<code>$1</code>')}</td>`;
  const color = s => /^ *(FAIL|fail)\b|\bdoes not pass\b|\bMISSING\b/.test(s) ? 'no' : /^ *pass\b|\bpasses\.$|\bPROVEN\b/.test(s) ? 'ok' : /^ *#{2,} /.test(s) ? 'head' : '';
  let html = '', rows = null;
  const close = () => { if (rows) html += `<table>${rows.join('')}</table>`; rows = null; };
  for (const text of shown.values()) {
    const row = text.match(/^ *\|(.*)\| *$/);
    if (!row) {
      close();
      const kind = text.startsWith('$ ') ? 'typed' : '';
      html += kind ? `<div class="typed">${esc(text)}</div>` : `<div><span class="${color(text)}">${esc(text)}</span></div>`;
    } else if (!/^[\s|:-]+$/.test(row[1]) || !rows) {
      const cells = row[1].split(/(?<!\\)\|/).map(c => c.trim());
      const line = cells.map(cell).join('');
      if (cells.some(Boolean)) (rows ??= []).push(`<tr>${rows?.length ? line : line.replace(/<(\/?)td/g, '<$1th')}</tr>`);
      else rows ??= [];
    }
  }
  close();
  $('title').textContent = D.title;
  $('term').innerHTML = html;
  $('term').scrollTop = 1e6;
  $('cap').textContent = captions.filter(c => c[0] <= t + 1e-9).at(-1)?.[1] ?? '';
}

const same = t => `${beats.filter(b => b.at <= t).length} ${captions.filter(c => c[0] <= t + 1e-9).length}`;
const length = time * fit;
await video({ page, draw, record: { title, beats }, captions, end: length, length, cover: length, target, same });
