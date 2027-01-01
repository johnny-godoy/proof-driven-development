// Turn the record of evidence/record_ask_early.py into a video with a caption for each step.
//
//     node evidence/make_ask_early_video.mjs /tmp/early.json evidence/ask-early.mp4
//
// Every bar is from the record. The script stops when the record does not show what a caption says.
import { readFile } from 'node:fs/promises';
import { must, video } from '../scripts/page_check/video.mjs';

const [source, target] = process.argv.slice(2);
const D = JSON.parse(await readFile(source, 'utf8'));
const at = (name, state) => {
  const s = D.states.find(s => s.name === name && s.state === state);
  must(s, `${name} is ${state}`);
  return s.at;
};
const review = 'holders.4-statement-review', first = 'holders.1-spec', T = D.task;
must(first < T, 'the unit comes first in the order of the names');
must(at(T, 'Running') < at(first, 'Running'), 'the short task starts first');
// Two changes can come in the same look at the files, so they can have the same time.
must(at(T, 'Done') <= at('holders.2-statements', 'Running'), 'the task waits for you while the unit is at its start');
must(at(review, 'Done') <= at('holders.5-code', 'Running') && at('holders.6-code-review', 'Done') <= D.end, 'the statements are ready before the code');
must(D.output.units[0].end === 'waits for your approval' && D.output.operations[0].end === 'done', 'both wait for you at the end');
// Slower than the run, so that you can read.
const SLOW = 2.5, START = 6;
// A review of a unit has no session of a writer, so it goes to the state Gating at once.
const begins = name => D.states.find(s => s.name === name && ['Running', 'Gating'].includes(s.state));
const bars = [...new Set(D.states.map(s => s.name))].filter(begins)
  .map(name => ({ name, from: START + SLOW * begins(name).at, to: START + SLOW * at(name, 'Done') })).sort((a, b) => a.from - b.from);
const when = (name, state) => START + SLOW * at(name, state), end = START + SLOW * D.end;
D.bars = bars;
D.asks = [[when(T, 'Done'), 'Your first turn: merge the help'], [when(review, 'Done'), 'Your next turn: approve the statements']];
const captions = [
  [0, 'A unit and a short task can both start, and there is one place for a session.'],
  [START, 'The short task goes first: it needs two sessions until you can read it. The unit needs four.'],
  [when(T, 'Done'), `After ${at(T, 'Done').toFixed(0)} seconds you have something to read, and the unit goes on without you.`],
  [when(review, 'Done'), 'Now the statements of the unit wait for you, while the next session writes the code.'],
  [end, 'In the order of the names, the unit would have gone first.'],
];
const page = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:18px/1.35 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:60px 1fr 88px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:17px}header b{font-size:24px}
main{position:relative;margin:24px 32px}.row{position:absolute;left:0;right:0;height:46px}.row b{position:absolute;left:0;top:10px;width:300px}
.bar{position:absolute;top:4px;height:38px;border-radius:8px;border:2px solid #1c6f9e;background:#e3f3fc}.bar.task{border-color:#2c6b2f;background:#eaf6ea}
.ask{position:absolute;top:0;bottom:0;border-left:3px solid #a84300}.ask span{position:absolute;bottom:0;left:0;background:#fff0e4;border:2px solid #a84300;border-radius:0 8px 8px 0;padding:6px 10px;width:215px;font-weight:600}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:24px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>pdd takes first what needs you soonest</b><span id="clock"></span></header><main id="main"></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([D, captions, t, end]) {
  const $ = i => document.getElementById(i), first = D.bars[0].from, x = s => 320 + (s - first) / (end - first) * 880;
  const NAMES = { spec: 'the spec', statements: 'the statements', attack: 'the attack', 'statement-review': 'their review', code: 'the code', 'code-review': 'its review' };
  const label = name => name === D.task ? 'Task: the help' : 'Unit: ' + NAMES[name.replace(/^holders\.\d+-/, '')];
  $('clock').textContent = `${D.version} · a real run · the sessions are a stand-in`;
  $('main').innerHTML = D.bars.map((b, i) => `<div class="row" style="top:${i * 56}px"><b>${label(b.name)}</b>` + (b.from <= t
    ? `<div class="bar ${b.name === D.task ? 'task' : ''}" style="left:${x(b.from)}px;width:${Math.max(4, x(Math.min(t, b.to)) - x(b.from))}px"></div>` : '') + '</div>').join('')
    + D.asks.filter(a => a[0] <= t).map(a => `<div class="ask" style="left:${x(a[0])}px"><span>${a[1]}</span></div>`).join('');
  $('cap').textContent = captions.filter(c => c[0] <= t).at(-1)[1];
}

await video({ page, draw, record: D, captions, end, length: end + 6, cover: end + 1, target });
