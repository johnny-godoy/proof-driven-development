// Turn the answers of driver/examples/repair_of_a_plan.rs into a video: the plan before, each plan after it, and the answer.
//
//     node evidence/make_repair_video.mjs /tmp/repairs.json evidence/repair-of-a-plan.mp4
import { readFile } from 'node:fs/promises';
import { video } from '../scripts/page_check/video.mjs';

const [source, target] = process.argv.slice(2);
const cases = JSON.parse(await readFile(source, 'utf8'));
const EACH = 5, START = 5, end = START + EACH * cases.length;
const captions = [[0, 'The task "search" is stuck. An agent may repair the plan, and a proved function checks the new plan.']];
cases.forEach((c, i) => captions.push([START + EACH * i, `${c.says} → ${c.counts ? 'yes, the work goes on' : 'no, you are asked'}`]));
const page = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:20px/1.35 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:60px 1fr 88px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:17px}header b{font-size:24px}
main{display:grid;grid-template-columns:400px 480px 1fr;gap:40px;padding:22px 40px}h2{font-size:21px;margin:0 0 12px}
.task{border:2px solid #1c6f9e;background:#e3f3fc;border-radius:10px;padding:10px 14px;margin-bottom:12px}.task b{display:block;font-size:22px}
.stuck{border-color:#a84300;background:#fff0e4}.new{border-color:#2c6b2f;background:#eaf6ea}
#answer{align-self:center;text-align:center;font-size:64px;font-weight:700}#answer small{display:block;font-size:20px}.yes{color:#2c6b2f}.no{color:#a3172a}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:23px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>Which repairs of the plan count</b><span>the answers are from the compiled function · the driver does not use it yet</span></header>
<main><div id="before"></div><div id="after"></div><div id="answer"></div></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([cases, captions, t]) {
  const $ = i => document.getElementById(i), old = ['database', 'search'];
  const box = p => `<div class="task ${p.name === 'search' ? 'stuck' : old.includes(p.name) ? '' : 'new'}"><b>${p.name}${old.includes(p.name) ? '' : ' (new)'}</b>changes ${p.file}<br>waits for ${p.waits.join(', ') || 'nothing'}</div>`;
  const now = captions.filter(c => c[0] <= t).length - 2, c = cases[now];
  $('before').innerHTML = '<h2>Before: "search" is stuck</h2>' + [{ name: 'database', file: 'database.py', waits: [] }, { name: 'search', file: 'search.py', waits: ['database'] }].map(box).join('');
  $('after').innerHTML = c ? '<h2>After the repair</h2>' + c.after.map(box).join('') : '';
  $('answer').innerHTML = c ? `<span class="${c.counts ? 'yes' : 'no'}">${c.counts ? '✓ yes' : '✗ no'}</span><small>says the proved check</small>` : '';
  $('cap').textContent = captions[now + 1][1];
}

await video({ page, draw, record: cases, captions, end, length: end, cover: START + 1, target });
