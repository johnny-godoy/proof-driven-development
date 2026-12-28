// Show `pdd questions`: run the real driver in a small project, answer its real page in a browser, and make a video.
//
//     node evidence/make_questions_video.mjs target/debug/pdd evidence/questions-page.mp4
//
// The texts come from what the commands print, and the pictures are screenshots of the page. Only the sessions are a stand-in
// (stand_in_for_questions.py), and the time between two steps is chosen, so that you can read. The script stops when a
// command or the page does not do what a caption says. Beside the video it leaves the page (.html).
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { pageVideo } from './page_video.mjs';
import { must } from '../scripts/page_check/video.mjs';

const { chromium } = createRequire(new URL('../scripts/page_check/', import.meta.url))('playwright-core');
const pdd = path.resolve(process.argv[2]), target = process.argv[3];
const root = mkdtempSync(path.join(tmpdir(), 'pdd-recording-')), repo = path.join(root, 'shop');
process.on('exit', () => rmSync(root, { recursive: true, force: true }));

const write = (name, text) => { const p = path.join(repo, name); mkdirSync(path.dirname(p), { recursive: true }); writeFileSync(p, text); };
const git = (...args) => execFileSync('git', ['-c', 'user.name=recording', '-c', 'user.email=recording@invalid', '-c', 'init.defaultBranch=main', ...args], { cwd: repo });
const TASKS = [
  ['add-a-help-page', 'Write a help page.', []],
  ['free-the-files', 'Free the files of a session that ended.', []],
  ['rename-a-file', 'Let the user rename a file.', []],
  ['show-the-holders', 'Show who holds each file.', ['free-the-files']],
  ['write-the-manual', 'Explain in the manual who holds a file.', ['show-the-holders']],
];
write('pdd.toml', `[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[review]\nmax_deferral_days = 30\n[pool]\nsessions = 3\n[worker]\ncommand = ["python3", ${JSON.stringify(fileURLToPath(new URL('stand_in_for_questions.py', import.meta.url)))}]\ntimeout_seconds = 60\n`);
write('.pdd/gates/no-todo.toml', 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n');
write('.pdd/controls/no-todo/has-todo/x.txt', 'todo\n');
write('shop.txt', 'a shop\n');
for (const agent of ['implementer', 'reviewer']) write(`.claude/agents/${agent}.md`, `You are the ${agent}.\n`);
write('.gitignore', 'plan/*\n!plan/operations/\n.pdd/work/\n');
for (const [id, task, after] of TASKS) write(`plan/operations/${id}.toml`, `id = "${id}"\nkind = "code"\nposition = "implementer"\ntask = "${task}"\ninputs = []\noutputs = ["${id}.txt"]\nafter = ${JSON.stringify(after)}\n`);
git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'start');

/** Run pdd, and give what it prints. */
const run = (...args) => {
  const r = spawnSync(pdd, args, { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd ${args[0]} prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};
const ends = said => Object.fromEntries(said.operations.map(o => [o.operation, o.end]));

const first = ends(run('run'));
must(first['free-the-files'] === 'blocked' && first['rename-a-file'] === 'blocked' && first['add-a-help-page'] === 'done', 'two tasks are blocked and one is done');
const asked = run('questions', path.join(root, 'page'));
must(asked.questions === 2 && asked.merges.length === 1 && asked.merges[0].includes('add-a-help-page'), 'two questions and one merge wait');
const html = target.replace(/\.mp4$/, '.html');
copyFileSync(asked.page, html);

const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
await page.goto(pathToFileURL(html).href);
const shots = [];
const shot = async (selector, block = 'center') => {
  await page.evaluate(([s, block]) => { if (s) document.querySelector(s).scrollIntoView({ block }); else scrollTo(0, 0); }, [selector, block]);
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 82 })).toString('base64'));
  return shots.length - 1;
};
const cards = await page.locator('article').evaluateAll(all => all.map(a => a.id));
must(cards[0].includes('free-the-files') && cards[1].includes('rename-a-file'), 'the question that stops the most work is the first one');
must((await page.locator('.note').first().textContent()).includes('2 other tasks wait for this: show-the-holders, write-the-manual.'), 'the page names the tasks that wait');
const card = i => page.locator(`[id="${cards[i]}"]`), css = i => `[id="${cards[i]}"]`;
const copied = () => page.locator('#out').inputValue();

const p1 = await shot(null);
const p2 = await shot('#known');
const p3 = await shot(css(0));
await card(0).locator('textarea').fill('Free at once. A crashed session cannot use a file.');
const p4 = await shot(css(0));
const p5 = await shot(css(1), 'start');
await card(1).locator('input[type=radio]').nth(1).check();
must((await copied()).includes('STILL WITHOUT AN ANSWER: Finding 1 about rename-a-file'), 'a no without a reason is no answer yet');
const p6 = await shot(css(1));
await card(1).locator('textarea').first().fill('The task says: every name that the system allows.');
must(!(await copied()).includes('STILL WITHOUT'), 'every question has an answer');
const p7 = await shot(css(1));
const text = await copied();
await page.locator('#out').evaluate(e => { e.scrollTop = 0; });
const p8 = await shot('#answer');
await browser.close();

writeFileSync(path.join(root, 'answers.txt'), text);
const took = run('questions', '--take', path.join(root, 'answers.txt'));
must(took.taken.length === 2 && took.taken.every(t => t.answer === 'applied') && !took.not_taken.length, 'pdd takes both answers');
must(took.taken[1].given.findings[0].clause === 'The task says: every name that the system allows.', 'the words arrive as you wrote them');
const second = ends(run('run'));
must(second['free-the-files'] === 'done' && second['rename-a-file'] === 'done', 'both tasks go on and end');
must(run('questions').questions === 0, 'no question is left');

const list = o => Object.entries(o).map(([k, v]) => `${k}: ${v}`).join('\n');
const beats = [
  // [seconds, caption, picture, command, what it prints]
  [5, 'pdd worked while you were away. Now two of five tasks need you.', null, 'pdd run', list(first)],
  [5, 'You ask for everything that waits for you.', null, 'pdd questions', `questions: ${asked.questions}\nmerges: ${asked.merges.length}\npage: questions.html`],
  [4, 'pdd writes one page.', p1],
  [5, 'It also says which finished work waits for your merge.', p2],
  [6, 'First comes the question that stops the most: two other tasks wait for it.', p3],
  [4, 'You answer in your own words.', p4],
  [5, 'Next, the reviewer found something. You decide whether it is right.', p5],
  [5, 'You say no. That needs a reason, so the page asks for one.', p6],
  [5, 'The next reviewer will read your reason.', p7],
  [5, 'The page wrote your answer. You copy it.', p8],
  [6, 'pdd reads your answers by itself. Nobody types them again.', p8, 'pdd questions --take answers.txt', took.taken.map(t => `${t.given.operation}: ${t.answer}`).join('\n')],
  [7, 'Both tasks go on and finish. No question is left.', null, 'pdd run', list(second)],
];
await pageVideo({
  title: 'Everything that waits for you, on one page', stand_in: 'the sessions are a stand-in', pdd, shots, beats,
  before: 'The page opens here', after: 'Nothing waits for an answer', cover: 20, target,
});
