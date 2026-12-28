// Turn the record of a unit's run into a video with a caption for each step.
//
//     node evidence/make_unit_loop_video.mjs /tmp/unit.json evidence/unit-loop-run.mp4
//
// Nothing is drawn that is not in the record: a caption belongs to an event, and the script stops when that event is
// missing or when the record does not show what the caption says.
import { readFile } from 'node:fs/promises';
import { must, video } from '../scripts/page_check/video.mjs';

const [source, target] = process.argv.slice(2);
const D = JSON.parse(await readFile(source, 'utf8'));

/** The moment when a step gets a state. */
const at = (step, state, after = 0) => find(step, state, after).at;
const find = (step, state, after = 0) => {
  const s = D.states.find(s => s.step === step && s.state === state && s.at >= after);
  must(s, `${step} is ${state}`);
  return s;
};
const [first, answer, second, merge, yes, third] = D.typed;
const end = third.ended;
const steps = [...new Set(D.states.map(s => s.step))];
must(steps.join() === '1-spec,2-statements,3-attack,4-kill,5-attack,6-statement-review,7-statements,8-attack,9-statement-review,10-code,11-code-review,12-check', 'these twelve steps, in this order');
const gap = find('3-attack', 'Done'), back = find('6-statement-review', 'Cancelled'), asks = find('10-code', 'Blocked');
must(gap.survivors && !find('5-attack', 'Done').survivors && !find('8-attack', 'Done').survivors, 'only the first round finds a gap');
must(back.findings.length === 1 && at('7-statements', 'Running') > back.at, 'the finding sends the unit back');
must(JSON.parse(first.output).units[0].end === 'blocked' && answer.at > first.ended, 'the first run ends with the question');
must(at('10-code', 'Running', second.at) > second.at && !D.states.some(s => s.at > second.at + 0.1 && !/^1[012]-/.test(s.step)), 'the second run goes on at the code');
const waits = JSON.parse(second.output).units[0], done = JSON.parse(third.output).units[0];
must(waits.end === 'waits for your approval' && !waits.warning, 'the unit waits for the approval');
must(merge.command.includes(waits.approval.branch) && yes.command.includes(`--text ${waits.approval.text} approve`), 'you merge and approve this text');
must(!D.merged.some(f => f.endsWith('decide.rs')) && D.merged.some(f => f.startsWith('statements/')), 'the first merge has the statements and no code');
must(at('12-check', 'Done') > third.at && done.end === 'done' && !done.warning, 'the last check comes after the approval');
const left = D.branch.filter(f => !D.base.includes(f));
must(left.length === 1 && left[0].endsWith('decide.rs'), 'only the code is left to merge');

const captions = [
  [0, 'You type "pdd run". The driver starts one session for each step.'],
  [at('2-statements', 'Running'), 'Each step runs in a new session, and a check judges its work.'],
  [at('3-attack', 'Running'), 'Another session now attacks the statements with wrong code.'],
  [gap.at, 'The statements accept one wrong version. A session must close this gap.'],
  [at('5-attack', 'Running'), 'The new statements are attacked again. This time nothing gets through.'],
  [at('6-statement-review', 'Gating'), 'A fresh session reviews the statements.'],
  [back.at, 'It finds something missing, so the unit goes back. An agent may do this twice.'],
  [at('8-attack', 'Running'), 'The changed statements go through the attack and the review once more.'],
  [at('10-code', 'Running'), 'Only now the code is written.'],
  [asks.at, 'The session has a question for you. The run ends and keeps all work.'],
  [answer.at, 'You answer.'],
  [second.at, 'You run it again. It goes on at the code, not at the start.'],
  [at('11-code-review', 'Gating'), 'The code passed its check. A reviewer reads it.'],
  [second.ended, 'The code waits for you now. You read the statements, and nothing else.'],
  [merge.at, 'They are right. You merge them, without the code.'],
  [yes.at, 'You say yes to exactly the text that you read.'],
  [end, 'The driver checked everything once more, on top of your branch. Only the code is left to merge.'],
];

const page = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:17px/1.35 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:60px 1fr 88px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:17px}header b{font-size:24px}
main{display:grid;grid-template-columns:730px 1fr;gap:24px;padding:16px 28px}h2{font-size:18px;margin:0 0 8px}
.s{display:grid;grid-template-columns:34px 210px 150px 1fr;align-items:center;height:38px;border:2px solid #c4d0da;border-radius:8px;margin-bottom:4px;padding:0 10px}
.s i{font-style:normal;color:#44566a}.s small{font-size:13px;line-height:1.1}.s span{font-weight:600}
.s.next{color:#5a6b7c;border-style:dashed}.s.Running,.s.Gating{background:#e3f3fc;border-color:#1c6f9e}.s.Done{background:#eaf6ea;border-color:#2c6b2f}
.s.Blocked{background:#fff0e4;border:3px solid #a84300}.s.Cancelled{background:#f3ecfa;border-color:#6a3d9a}
pre{margin:0;background:#10223a;color:#e8eef6;border-radius:10px;padding:14px;height:500px;font:14px/1.5 "DejaVu Sans Mono",monospace;white-space:pre-wrap;overflow-wrap:anywhere;overflow:hidden}pre i{color:#ffb27a;font-style:normal}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:24px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>pdd builds one unit</b><span id="clock"></span></header>
<main><div><h2>The steps of the unit "holders"</h2><div id="steps"></div></div><div><h2>What you type</h2><pre id="term"></pre></div></main><footer id="cap"></footer>`;

/** Draw the moment t. It runs in the page. */
function draw([D, captions, t, end]) {
  const $ = i => document.getElementById(i), esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
  const NAMES = { spec: 'Write the spec', statements: 'Write statements', attack: 'Attack them', kill: 'Close the gap', 'statement-review': 'Review statements', code: 'Write the code', 'code-review': 'Review the code', check: 'Check everything' };
  const SAYS = { Running: 'A session works', Ready: 'Starts', Gating: 'Is checked', Done: 'Passed', Blocked: 'Waits for you', Cancelled: 'Sent back' };
  const now = Math.min(t, end), steps = [...new Set(D.states.filter(s => s.at <= t).map(s => s.step))];
  $('clock').textContent = `${D.version} · a real run · ${now.toFixed(1)} s · the agent and the checks are stand-ins`;
  $('steps').innerHTML = steps.map(step => {
    const s = D.states.filter(s => s.step === step && s.at <= t).at(-1), [, number, name] = step.match(/^(\d+)-(.*)$/);
    const review = name.endsWith('review');
    let note = '';
    if (s.state === 'Done' && name === 'attack') note = s.survivors ? '1 wrong version gets through' : 'Nothing gets through';
    if (s.state === 'Cancelled') note = s.findings[0].replace(/^\w+: /, '');
    if (s.state === 'Blocked') note = D.questions[0].why.split('\n').at(-1);
    return `<div class="s ${s.state}"><i>${number}</i><b>${NAMES[name]}</b><span>${review && s.state === 'Gating' ? 'A session reads' : SAYS[s.state]}</span><small>${esc(note)}</small></div>`;
  }).join('');
  const show = c => {
    if (!c.output.startsWith('{')) return c.output.trim();
    const said = JSON.parse(c.output);
    return Object.entries(said.units ? said.units[0] : said).filter(([k, v]) => !Array.isArray(v) && !['pending', 'phase', 'unit'].includes(k)).map(([k, v]) => k === 'approval' ? `approval: text ${v.text}` : `${k}: ${v}`).join('\n');
  };
  let term = '';
  for (const c of D.typed) if (c.at <= t) {
    if (c.answer) term += `<i>$ cat answer.toml</i>\n${esc(c.answer.trim())}\n\n`;
    term += `<i>$ ${esc(c.command)}</i>\n` + ((c.ended ?? c.at) <= t ? esc(show(c)) + '\n' : '') + '\n';
  }
  if (t >= end) term += `Left to merge: ${D.branch.filter(f => !D.base.includes(f))}`;
  $('term').innerHTML = term;
  $('term').scrollTop = 1e6;
  $('cap').textContent = captions.filter(c => c[0] <= t).at(-1)[1];
}

await video({ page, draw, record: D, captions, end, length: end + 6, cover: end + 1, target });
