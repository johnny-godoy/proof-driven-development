// A video of pdd in a terminal beside the pages that it makes. The videos of the interview and of the questions use it.
import { execFileSync } from 'node:child_process';
import { video } from '../scripts/page_check/video.mjs';

/** Draw the moment t. It runs in the page. */
async function draw([D, captions, t]) {
  const $ = i => document.getElementById(i), esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
  const seen = D.beats.filter(b => b.at <= t), now = seen.at(-1);
  $('clock').textContent = `${D.version} · real commands, real page · ${D.stand_in}`;
  $('term').innerHTML = seen.filter(b => b.command).map(b => `<i>$ ${esc(b.command)}</i>\n${esc(b.output)}\n`).join('\n');
  $('term').scrollTop = 1e6;
  const images = [...document.images];
  images.forEach((img, i) => { img.hidden = i !== now.picture; });
  $('none').hidden = now.picture !== null;
  $('none').textContent = D.beats.some(b => b.at <= t && b.picture !== null) ? D.after : D.before;
  $('cap').textContent = captions.filter(c => c[0] <= t).at(-1)[1];
  await Promise.all(images.filter(i => !i.hidden).map(i => i.decode()));
}

/** Each beat is [seconds, caption, picture or null, command, what it prints]. `before` and `after` are what the place of the
 *  page says when there is no picture, before the first one and after it. */
export async function pageVideo({ title, stand_in, pdd, shots, beats, before, after, cover, target }) {
  let time = 0;
  const captions = [], record = { stand_in, before, after, version: execFileSync(pdd, ['--version'], { encoding: 'utf8' }).trim(), beats: [] };
  for (const [seconds, caption, picture, command, output] of beats) {
    captions.push([time, caption]);
    record.beats.push({ at: time, picture, command, output });
    time += seconds;
  }
  const frame = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:1280px;height:720px;background:#fff;color:#10223a;font:17px/1.35 Inter,"DejaVu Sans",sans-serif;display:grid;grid-template-rows:60px 1fr 88px}
header{background:#4fb3e8;color:#0b1726;padding:0 32px;display:flex;align-items:center;justify-content:space-between;font-size:17px}header b{font-size:24px}
main{display:grid;grid-template-columns:400px 1fr;gap:24px;padding:14px 28px}
pre{margin:0;background:#10223a;color:#e8eef6;border-radius:10px;padding:14px;height:544px;font:15px/1.5 "DejaVu Sans Mono",monospace;white-space:pre-wrap;overflow-wrap:anywhere;overflow:hidden}pre i{color:#ffb27a;font-style:normal}
#page{width:764px;height:544px;border:2px solid #66798c;border-radius:10px;overflow:hidden;display:grid;place-items:center;color:#4a5d73;font-size:20px}#page img{width:760px;height:540px;display:block}#page img[hidden]{display:none}
footer{background:#10223a;color:#fff;display:grid;place-items:center;font-size:24px;font-weight:600;text-align:center;padding:0 32px}
</style><header><b>${title}</b><span id="clock"></span></header>
<main><pre id="term"></pre><div id="page"><span id="none">${before}</span>${shots.map(s => `<img hidden src="${s}">`).join('')}</div></main><footer id="cap"></footer>`;

  await video({ page: frame, draw, record, captions, end: time, length: time, cover, target });
}
