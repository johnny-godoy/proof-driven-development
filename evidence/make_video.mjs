// Turn the record of a real run into a video with a caption for each step.
//
//     node evidence/make_video.mjs /tmp/answer.json evidence/answer-during-a-run.mp4
//
// Beside it, it writes the picture to show first (.jpg), the captions (.vtt), and the same story as text (.txt) for
// people who cannot see the video. Nothing is drawn that is not in the record: a caption belongs to an event, and the
// script stops when that event is missing or when the record does not show what the caption says. Needs ffmpeg, a
// browser (CHROME), and the packages of scripts/page_check.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire(new URL('../scripts/page_check/', import.meta.url))('playwright-core');
const [source, target] = process.argv.slice(2);
const D = JSON.parse(await readFile(source, 'utf8'));
const must = (ok, what) => { if (!ok) { console.error('The record does not show this: ' + what); process.exit(1); } };

const A = 'price-text', B = 'search-page';
const state = (op, at) => D.states.filter(s => s.operation === op && s.at <= at).at(-1)?.state;
const when = (op, name, after = 0) => { const s = D.states.find(s => s.operation === op && s.state === name && s.at >= after); must(s, `${op} is ${name}`); return s.at; };
const [run, , answer] = D.typed;
const blocked = when(A, 'Blocked'), again = when(A, 'Running', blocked), gate = when(A, 'Gating'), done = when(A, 'Done'), end = run.ended;
must(state(B, blocked) === 'Running' && state(B, answer.at) === 'Running' && state(B, done) === 'Running', `${B} works all the time`);
must(again > answer.at && again < end, 'the same run takes the answer');
must(run.exit === 0 && state(B, end + 1) === 'Done' && JSON.parse(run.output).answers_taken.length === 1, 'both are done, with one answer');
const captions = [
  [0, 'You type "pdd run". Two sessions work at the same time.'],
  [blocked, 'The price text needs an answer from you. Only this operation stops.'],
  [blocked + 2.2, 'The search page goes on while you think.'],
  [D.typed[1].at, 'You write the answer and hand it in. The run is still going on.'],
  [again + 1.4, `The run took your answer after ${(again - answer.at).toFixed(1)} seconds. A new session writes the price text with it.`],
  [gate, 'The gate checks the price text, and a reviewer reads it.'],
  [done, 'The price text is done. The search page was never stopped.'],
  [end, 'Both are done in one run. You were needed once.'],
];
const length = end + 5;

const page_ = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:20px/1.4 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:64px 1fr 96px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:18px}header b{font-size:24px}
main{display:grid;grid-template-columns:560px 1fr;gap:28px;padding:24px 32px}h2{font-size:18px;margin:0 0 10px}
pre{margin:0;background:#10223a;color:#e8eef6;border-radius:10px;padding:16px;height:450px;font:15px/1.5 "DejaVu Sans Mono",monospace;white-space:pre-wrap;overflow-wrap:anywhere;overflow:hidden}pre i{color:#ffb27a;font-style:normal}
.op{border:2px solid #66798c;border-radius:12px;padding:14px 18px;margin-bottom:18px;height:132px}.op b{font-size:22px}.op span{float:right;font-weight:600}.op p{margin:6px 0 0;font-size:18px}
.op.Blocked{background:#fff0e4;border:4px solid #a84300;padding:12px 16px}.op.Done{background:#eaf6ea;border-color:#2c6b2f}
svg{width:100%;height:130px}svg text{font:14px "DejaVu Sans",sans-serif;fill:#10223a}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:25px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>Answer a question while pdd runs</b><span id="clock"></span></header>
<main><div><h2>What you type</h2><pre id="term"></pre></div><div><h2>What the driver does</h2><div id="ops"></div><h2>Time</h2><svg id="time"></svg></div></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([D, captions, t, end]) {
  const $ = i => document.getElementById(i), esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
  const SAYS = { Running: 'A session works', Ready: 'Is about to start', Blocked: 'Waits for you', Gating: 'Gates and review', Done: 'Done' };
  const now = Math.min(t, end), ops = [...new Set(D.states.map(s => s.operation))];
  $('clock').textContent = `${D.version} · a real run · ${now.toFixed(1)} s · the agent is a stand-in`;
  let term = `<i>$ pdd run</i>\n`;
  for (const c of D.typed.slice(1)) if (c.at <= t) {
    const out = c.output.startsWith('{') ? Object.entries(JSON.parse(c.output)).map(([k, v]) => `${k}: ${v}`).join('\n') : c.output.trim();
    term += `\n<i>$ ${esc(c.command)}</i>\n${esc(out)}\n`;
  }
  if (t >= end) {
    const r = JSON.parse(D.typed[0].output);
    term += '\n' + esc(`pdd run ends:\nanswers_taken: ${r.answers_taken.map(a => a.text)}\n` + r.operations.map(o => `${o.operation}: ${o.end}, commit ${o.commit}`).join('\n'));
  }
  $('term').innerHTML = term;
  const COLOR = { Running: '#4fb3e8', Ready: '#cfe0ea', Blocked: '#ff9d57', Gating: '#8397ac', Done: '#7fc683' };
  let bars = '';
  $('ops').innerHTML = ops.map((op, i) => {
    const mine = D.states.filter(s => s.operation === op), at = mine.filter(s => s.at <= t).at(-1)?.state || 'Ready';
    mine.forEach((s, k) => {
      const to = Math.min(mine[k + 1]?.at ?? end, now), x = 120 + 480 * s.at / end, w = 480 * (to - s.at) / end;
      if (w > 0) bars += `<rect x="${x}" y="${12 + 46 * i}" width="${w}" height="30" fill="${COLOR[s.state]}"/>` + (s.state === 'Blocked' && w > 90 ? `<text x="${x + 6}" y="${32 + 46 * i}">waits for you</text>` : '');
    });
    bars += `<text x="0" y="${32 + 46 * i}">${op}</text>`;
    const ask = at === 'Blocked' ? 'It asks: ' + D.questions.find(q => q.operation === op).why.split('\n').at(-1) : '';
    return `<div class="op ${at}"><span>${SAYS[at]}</span><b>${op}</b><p>${esc(ask)}</p></div>`;
  }).join('');
  const x = 120 + 480 * now / end;
  $('time').innerHTML = bars + `<path d="M${x} 4V100" stroke="#10223a" stroke-width="2"/><text x="${Math.min(x, 560)}" y="118">${now.toFixed(1)} s</text>`;
  $('cap').textContent = captions.filter(c => c[0] <= t).at(-1)[1];
}

const FPS = 10, LANES = 4, count = Math.ceil(length * FPS), frames = new Array(count);
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
await Promise.all(Array.from({ length: LANES }, async (_, lane) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 });
  await page.setContent(page_);
  for (let i = lane; i < count; i += LANES) {
    await page.evaluate(draw, [D, captions, i / FPS, end]);
    frames[i] = await page.screenshot({ type: 'png' });
  }
}));
const cover = await browser.newPage({ viewport: { width: 1280, height: 720 } });
await cover.setContent(page_);
await cover.evaluate(draw, [D, captions, captions[1][0] + 1, end]);
await cover.screenshot({ path: target.replace(/\.mp4$/, '.jpg'), type: 'jpeg', quality: 80 });
await browser.close();
const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'png', '-i', '-',
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-movflags', '+faststart', target], { stdio: ['pipe', 'inherit', 'inherit'] });
for (const f of frames) if (!ff.stdin.write(f)) await once(ff.stdin, 'drain');
ff.stdin.end();
const [code] = await once(ff, 'close');
must(code === 0, 'ffmpeg made the video');

const stamp = s => `00:00:${s.toFixed(3).padStart(6, '0')}`;
const base = target.replace(/\.mp4$/, '');
await writeFile(base + '.vtt', 'WEBVTT\n\n' + captions.map(([at, text], i) => `${stamp(at)} --> ${stamp(captions[i + 1]?.[0] ?? length)}\n${text}\n`).join('\n'));
await writeFile(base + '.txt', captions.map(([at, text]) => `${at.toFixed(0)} s: ${text}`).join('\n') + '\n');
console.log(`wrote ${target}: ${length.toFixed(0)} seconds, ${captions.length} captions`);
