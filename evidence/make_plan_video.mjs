// Show the plan of this repository: run `pdd plan` here, use its page, and make a video.
//
//     node evidence/make_plan_video.mjs target/debug/pdd evidence/picture-of-the-plan.mp4
//
// The plan changes, so nothing here names a step. The script stops when the page does not do what a caption says.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { pageVideo } from './page_video.mjs';
import { must } from '../scripts/page_check/video.mjs';

const { chromium } = createRequire(new URL('../scripts/page_check/', import.meta.url))('playwright-core');
const pdd = path.resolve(process.argv[2]), target = process.argv[3];
const root = mkdtempSync(path.join(tmpdir(), 'pdd-recording-'));
process.on('exit', () => rmSync(root, { recursive: true, force: true }));
const run = (...args) => execFileSync(pdd, args, { encoding: 'utf8' });

const said = JSON.parse(run('plan', path.join(root, 'page')));
copyFileSync(said.page, target.replace(/mp4$/, 'html'));
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 1240, height: 881 }, deviceScaleFactor: 1 });
await page.goto(pathToFileURL(said.page).href);
const shots = [];
const shot = async () => {
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 86 })).toString('base64'));
  return shots.length - 1;
};
const boxes = () => page.locator('.box').count();
const plan = await page.evaluate(() => D.nodes);
must(await boxes() === plan.length, 'each part of the plan has a box');
// The whole plan in one picture: a window that is high enough for it. The video makes the picture smaller.
const height = await page.evaluate(() => document.documentElement.scrollHeight);
await page.setViewportSize({ width: Math.round(height * 760 / 540), height });
const whole = await shot();
await page.setViewportSize({ width: 1240, height: 881 });
await page.locator('#hide').check();
must(await boxes() === plan.length - said.done, 'the finished parts are gone');
const open = await shot();
// The open part with the most neighbours that is not the last one shows the most.
const last = Math.max(...plan.map(n => n.row));
const ways = n => n.after.filter(a => plan.find(o => o.id === a).state !== 'done').length + plan.filter(o => o.after.includes(n.id)).length;
const chosen = plan.filter(n => n.state !== 'done' && n.row < last).sort((a, b) => ways(b) - ways(a))[0];
await page.locator('#box-' + chosen.id).click();
await page.locator('#box-' + chosen.id).evaluate(e => e.scrollIntoView({ block: 'center' }));
must((await page.locator('#more').textContent()).includes(chosen.title), 'the page tells more about the box');
const one = await shot();
await browser.close();
const near = run('plan', '--near', chosen.id);
must(near.startsWith('```mermaid\nflowchart LR\n') && near.includes('**This pull request:**'), 'pdd prints the part around it');

await pageVideo({
  title: 'A picture of the plan', stand_in: 'the plan of this repository', pdd, shots, target, cover: 2,
  before: 'The page opens here', after: '',
  beats: [
    [8, 'One command draws the whole plan. Each box says whether it is done, in work, or waits for you.', whole, 'pdd plan',
      `done: ${said.done}\nin work: ${said.in_work}\nwaits for you: ${said.waits_for_you}\ncan start: ${said.can_start}\nwaits: ${said.waits}`],
    [7, 'Hide what is done, and only the way to go is left.', open],
    [8, 'Choose a box. The page shows what comes right before it and right after it.', one],
    [8, 'A pull request gets only this part. GitHub and GitLab draw it from a text, and the same is there in words.', one,
      `pdd plan --near ${chosen.id}`, near.split('\n').at(-2).replace(/\*\*|\\/g, '')],
  ],
});
