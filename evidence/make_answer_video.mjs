// Show how pdd answers a question from an earlier decision: run the real driver in a small project, and make a video.
//
//     node evidence/make_answer_video.mjs target/debug/pdd evidence/answer-from-a-decision.mp4
//
// The texts come from what the commands print, and the page of the question is the real one. Only the sessions are a stand-in
// (stand_in_for_answers.py). The script stops when a command or the page does not do what a caption says.
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
const git = (...args) => execFileSync('git', ['-c', 'user.name=recording', '-c', 'user.email=recording@invalid', '-c', 'init.defaultBranch=main', ...args], { cwd: repo, encoding: 'utf8' });
const task = (id, text) => write(`plan/operations/${id}.toml`, `id = "${id}"\nkind = "code"\nposition = "implementer"\ntask = "${text}"\ninputs = []\noutputs = ["${id}.txt"]\n`);
write('pdd.toml', `[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[worker]\ncommand = ["python3", ${JSON.stringify(fileURLToPath(new URL('stand_in_for_answers.py', import.meta.url)))}]\ntimeout_seconds = 60\n`);
write('.pdd/gates/no-todo.toml', 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n');
write('.pdd/controls/no-todo/has-todo/x.txt', 'todo\n');
write('shop.txt', 'a shop\n');
const decision = '# Decision 0001: Prices\n\n| Status | Accepted |\n\nEvery page shows prices with tax.\n';
write('decisions/0001-prices.md', decision);
for (const agent of ['implementer', 'reviewer', 'planner']) write(`.claude/agents/${agent}.md`, `You are the ${agent}.\n`);
write('.gitignore', 'plan/*\n!plan/operations/\n.pdd/work/\n');
task('search-page', 'Show the price of each book on the search page.');
git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'start');

/** Run pdd, and give what it prints. */
const run = (...args) => {
  const r = spawnSync(pdd, args, { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd ${args[0]} prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};
const ends = () => run('run').operations.map(o => `${o.operation}: ${o.end}`).join('\n');
const record = id => JSON.parse(readFileSync(path.join(repo, `plan/ops/${id}.json`), 'utf8'));
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
const shots = [];
const shot = async () => {
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 86 })).toString('base64'));
  return shots.length - 1;
};
const esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
/** Who says what, up to the row `now`. */
const talk = async (rows, now) => {
  await page.setContent(`<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:760px;height:540px;padding:26px 34px;color:#10223a;font:20px/1.4 Inter,"DejaVu Sans",sans-serif;display:grid;align-content:start;gap:16px}
section{border:3px solid #66798c;border-radius:12px;padding:12px 20px}section.now{border-color:#1c6f9e;background:#eaf4fb}section.later{visibility:hidden}
b{display:block;font-size:16px;color:#4a5d73}</style>${rows.map(([who, text], i) => `<section class="${i === now ? 'now' : i > now ? 'later' : ''}"><b>${esc(who)}</b>${esc(text)}</section>`).join('')}`);
  return shot();
};

const first = ends();
must(first === 'search-page: done', `the task goes on by itself: ${first}`);
const [answered] = record('search-page').answered;
must(decision.includes(answered.quote) && answered.question.includes('prices with tax?'), 'the record has the question and the words');
const text = readFileSync(run('pull-request', 'search-page').text, 'utf8').split('\n');
const pull = text.find(l => l.includes('pdd answered a question')), decide = text.find(l => l.includes('**You decide**'));
must(pull?.includes('decisions/0001-prices.md') && decide.includes('Whether your earlier words fit'), 'the pull request shows both and asks you to check');
const rows = [
  ['The session asks', answered.question],
  [`You wrote before, in ${answered.file}`, answered.quote],
  ['pdd checks', 'Are these exact words in your file? Does the decision still count? Is it the first help for this task?'],
  ['The session goes on. In the pull request, you check', 'Do my words fit this question?'],
];
const talks = [];
for (const i of rows.keys()) talks.push(await talk(rows, i));

git('merge', '-q', '--no-ff', '-m', 'merge', record('search-page').last_commit);
task('gift-cards', 'Sell gift cards.');
git('add', '-A'); git('commit', '-qm', 'one more task');
const second = ends();
must(second.includes('gift-cards: blocked'), `made-up words do not count: ${second}`);
const asked = run('questions', path.join(root, 'page'));
await page.goto(pathToFileURL(asked.page).href);
const card = page.locator('article').first();
must((await card.textContent()).includes('the quote is not in decisions/0001-prices.md'), 'the question says what pdd refused');
await card.evaluate(e => e.scrollIntoView({ block: 'start' }));
const question = await shot();
await browser.close();

const plain = s => s.replace(/^- |\*\*|`|\\/g, '').replace(/^\| (.*) \|$/, '$1').replace(' | ', ': ');
await pageVideo({
  title: 'pdd does not ask you twice', stand_in: 'the sessions are a stand-in', pdd, shots, target, cover: 20,
  before: 'The page opens here', after: '',
  beats: [
    [6, 'A session needs to know something, and it asks.', talks[0]],
    [7, 'You decided that before. The planner finds your words.', talks[1], 'cat decisions/0001-prices.md', decision.trim()],
    [8, 'pdd checks that the words are really in your file. A decision that you replaced does not count.', talks[2]],
    [9, 'The work goes on without you. The pull request shows the question and your words, and asks you whether they fit.', talks[3], 'pdd run', first + '\n\n$ pdd pull-request search-page\n' + plain(pull)],
    [10, 'Words that you never wrote are refused. Then the question comes to you, as before.', question, 'pdd run', second],
  ],
});
