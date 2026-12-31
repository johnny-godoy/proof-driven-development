// Show how a stuck task waits for work that is in the plan: run the real driver in a small project, and make a video.
//
//     node evidence/make_wait_video.mjs target/debug/pdd evidence/wait-for-another-task.mp4
//
// The texts come from what the commands print, and the pictures of the plan are the real pages. Only the sessions are a stand-in
// (stand_in_for_waits.py). The script stops when a command or the page does not do what a caption says.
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
const task = (id, text, output) => write(`plan/operations/${id}.toml`, `id = "${id}"\nkind = "code"\nposition = "implementer"\ntask = "${text}"\ninputs = []\noutputs = ["${output}"]\n`);
write('pdd.toml', `[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[worker]\ncommand = ["python3", ${JSON.stringify(fileURLToPath(new URL('stand_in_for_waits.py', import.meta.url)))}]\ntimeout_seconds = 60\n`);
write('.pdd/gates/no-todo.toml', 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n');
write('.pdd/controls/no-todo/has-todo/x.txt', 'todo\n');
write('shop.txt', 'a shop\n');
for (const agent of ['implementer', 'reviewer', 'planner']) write(`.claude/agents/${agent}.md`, `You are the ${agent}.\n`);
write('.gitignore', 'plan/*\n!plan/operations/\n.pdd/work/\n');
task('search-page', 'Show the price of each book on the search page, with tax.', 'search.txt');
task('tax-table', 'Write down the tax of each kind of book.', 'tax.txt');
git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'start');

/** Run pdd, and give what it prints. */
const run = (...args) => {
  const r = spawnSync(pdd, args, { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd ${args[0]} prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};
const ends = () => run('run').operations.map(o => `${o.operation}: ${o.end}${o.waits ? ` for ${o.waits.map(w => w.for).join(', ')}` : ''}`).join('\n');
const record = id => JSON.parse(readFileSync(path.join(repo, `plan/ops/${id}.json`), 'utf8'));
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
const shots = [];
const shot = async () => {
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 86 })).toString('base64'));
  return shots.length - 1;
};
/** A picture of the plan, with the box `id` open. */
const plan = async (name, id) => {
  const said = run('plan', path.join(root, name));
  await page.goto(pathToFileURL(said.page).href);
  const box = page.locator('#box-' + id);
  await box.click();
  await box.evaluate(e => e.scrollIntoView({ block: 'center' }));
  return [await shot(), JSON.stringify(said) + await page.locator('body').textContent()];
};

const [before] = await plan('before', 'search-page');
const first = ends();
must(first.includes('search-page: waiting for tax-table') && first.includes('tax-table: done'), `the task waits, and the other one is done: ${first}`);
const [after] = await plan('after', 'search-page');
const why = record('search-page').repairs[0].why;
git('merge', '-q', '--no-ff', '-m', 'merge', record('tax-table').last_commit);
const second = ends();
must(second.includes('search-page: done') && second.includes('tax-table: merged'), `after the merge the task goes on: ${second}`);
const pull = readFileSync(run('pull-request', 'search-page').text, 'utf8').split('\n').find(l => l.includes('pdd let'));
must(pull?.includes('wait for') && pull.includes(why), 'the pull request says why it waited');
const [done] = await plan('done', 'search-page');
await browser.close();

const plain = s => s.replace(/^- |\*\*|`|\\/g, '');
await pageVideo({
  title: 'A stuck task waits for the work that it needs', stand_in: 'the sessions are a stand-in', pdd, shots, target, cover: 17,
  before: 'The page opens here', after: '',
  beats: [
    [8, 'The plan has two tasks. Nobody wrote down that the search page needs the table with the tax.', before, 'pdd plan', ''],
    [8, 'The search page gets stuck. The planner sees that the other task makes what is missing.', before, 'pdd run', first],
    [9, 'pdd adds the missing arrow. The search page waits, and you get no question.', after, 'pdd plan', ''],
    [8, 'You merge the table. Then the search page starts again by itself, with the table.', done, 'git merge …; pdd run', second],
    [8, 'Its pull request says that it waited, and why.', done, 'pdd pull-request search-page', plain(pull)],
  ],
});
