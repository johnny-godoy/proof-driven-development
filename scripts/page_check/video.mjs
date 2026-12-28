// The part that every video shares: draw each moment in a browser, and write four files.
//
// `draw` runs in the page with [record, captions, time, end]. A caption is [the second when it starts, its text]. Beside
// the video this writes the picture to show first (.jpg), the captions (.vtt), and the same story as text (.txt) for people
// who cannot see the video. With `same(time)`, moments that give the same text share one
// picture, which saves the time to draw it. Needs ffmpeg, a browser (CHROME), and the packages of this directory.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright-core');

/** Stop when the record does not show what a caption says. */
export const must = (ok, what) => { if (!ok) { console.error('The record does not show this: ' + what); process.exit(1); } };

export async function video({ page: page_, draw, record: D, captions, end, length, cover: coverAt, target, same = null }) {
  const FPS = 10, LANES = 4, count = Math.ceil(length * FPS), frames = new Array(count);
  const firstLike = new Map(), source = Array.from(frames, (_, i) => {
    const key = same ? same(i / FPS) : String(i);
    if (!firstLike.has(key)) firstLike.set(key, i);
    return firstLike.get(key);
  });
  const drawn = [...firstLike.values()];
  const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
  await Promise.all(Array.from({ length: LANES }, async (_, lane) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 });
    await page.setContent(page_);
    for (let n = lane; n < drawn.length; n += LANES) {
      const i = drawn[n];
      await page.evaluate(draw, [D, captions, i / FPS, end]);
      frames[i] = await page.screenshot({ type: 'png' });
    }
  }));
  const first = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await first.setContent(page_);
  await first.evaluate(draw, [D, captions, coverAt, end]);
  await first.screenshot({ path: target.replace(/\.mp4$/, '.jpg'), type: 'jpeg', quality: 80 });
  await browser.close();
  const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'png', '-i', '-',
    '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-movflags', '+faststart', target], { stdio: ['pipe', 'inherit', 'inherit'] });
  for (const i of source) if (!ff.stdin.write(frames[i])) await once(ff.stdin, 'drain');
  ff.stdin.end();
  const [code] = await once(ff, 'close');
  must(code === 0, 'ffmpeg made the video');

  const stamp = s => `00:${String(Math.floor(s / 60)).padStart(2, '0')}:${(s % 60).toFixed(3).padStart(6, '0')}`;
  const base = target.replace(/\.mp4$/, '');
  await writeFile(base + '.vtt', 'WEBVTT\n\n' + captions.map(([at, text], i) => `${stamp(at)} --> ${stamp(captions[i + 1]?.[0] ?? length)}\n${text}\n`).join('\n'));
  await writeFile(base + '.txt', captions.map(([at, text]) => `${at.toFixed(0)} s: ${text}`).join('\n') + '\n');
  console.log(`wrote ${target}: ${length.toFixed(0)} seconds, ${captions.length} captions`);
}
