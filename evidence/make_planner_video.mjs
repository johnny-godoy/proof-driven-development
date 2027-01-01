// Show what pdd does with a stuck task: run the real driver in a small project, and make a video of its plan and its question.
//
//     node evidence/make_planner_video.mjs target/debug/pdd evidence/planner.mp4
//
// The texts come from what the commands print, and the pictures are screenshots of the pages. Only the sessions are a stand-in
// (stand_in_for_planner.py). The script stops when a command or a page does not do what a caption says.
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
const task = (id, text, output, after = []) => write(`plan/operations/${id}.toml`, `id = "${id}"\nkind = "code"\nposition = "implementer"\ntask = "${text}"\ninputs = []\noutputs = ["${output}"]\nafter = ${JSON.stringify(after)}\n`);
write('pdd.toml', `[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[worker]\ncommand = ["python3", ${JSON.stringify(fileURLToPath(new URL('stand_in_for_planner.py', import.meta.url)))}]\ntimeout_seconds = 60\n`);
write('.pdd/gates/no-todo.toml', 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n');
write('.pdd/controls/no-todo/has-todo/x.txt', 'todo\n');
write('dates.txt', 'the first day of a month\n');
for (const agent of ['implementer', 'reviewer', 'planner']) write(`.claude/agents/${agent}.md`, `You are the ${agent}.\n`);
write('.gitignore', 'plan/*\n!plan/operations/\n.pdd/work/\n');
task('month-report', 'Show what the shop sold in a month.', 'report.txt');
task('send-the-report', 'Send the report by mail on the first day of the next month.', 'mail.txt', ['month-report']);
git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'start');

/** Run pdd, and give what it prints. */
const run = (...args) => {
  const r = spawnSync(pdd, args, { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd ${args[0]} prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};
const ends = () => run('run').operations.map(o => `${o.operation}: ${o.end}${o.of ? ` of ${o.of}` : ''}`).join('\n');
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
const shots = [];
const shot = async () => {
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 84 })).toString('base64'));
  return shots.length - 1;
};
/** A picture of the plan, with the box `id` open. */
const plan = async (name, id) => {
  const said = run('plan', path.join(root, name));
  await page.goto(pathToFileURL(said.page).href);
  const box = page.locator('#box-' + id);
  await box.click();
  await box.evaluate(e => e.scrollIntoView({ block: 'center' }));
  return [await shot(), await page.locator('body').textContent()];
};

const [before] = await plan('before', 'month-report');
const first = ends();
must(first.includes('month-report: done') && first.includes('last-day-of-a-month: part of month-report'), `the planner helps: ${first}`);
const log = readFileSync(path.join(repo, 'plan/events.jsonl'), 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l)).map(e => e.content ?? e);
must(log.some(e => (typeof e === 'string' ? e : JSON.stringify(e)).includes('"repair"')), 'the log has the repair');
const [after, said] = await plan('after', 'last-day-of-a-month');
must(said.includes('task that pdd added'), 'the plan marks the new task');
const pull = readFileSync(run('pull-request', 'month-report').text, 'utf8').split('\n').filter(l => /pdd let a new|pdd added a task/.test(l));
must(pull.length === 2 && pull[0].includes('dates.txt'), 'the pull request says what pdd added, and first the file that nobody named');
const commit = JSON.parse(readFileSync(path.join(repo, 'plan/ops/month-report.json'), 'utf8')).last_commit;
const commits = git('log', '--reverse', '--format=%s', `HEAD..${commit}`).trim();
must(commits.split('\n').length === 3, 'one commit for each task, and one for the plan');

git('merge', '-q', '--no-ff', '-m', 'merge', commit);
task('faster-checks', 'Make the checks faster.', 'speed.txt');
git('add', '-A'); git('commit', '-qm', 'one more task');
const second = ends();
must(second.includes('faster-checks: blocked') && second.includes('last-day-of-a-month: merged'), `the second one waits for the owner: ${second}`);
const asked = run('questions', path.join(root, 'page'));
await page.goto(pathToFileURL(asked.page).href);
const card = page.locator('article').first();
must((await card.textContent()).includes('.pdd/ is protected: only you can decide that'), 'the question says why pdd refused the repair');
await card.evaluate(e => e.scrollIntoView({ block: 'start' }));
const question = await shot();
await browser.close();

const plain = s => s.replace(/^- |\*\*|`|\\/g, '');
await pageVideo({
  title: 'pdd helps a stuck task by itself', stand_in: 'the sessions are a stand-in', pdd, shots, target, cover: 16,
  before: 'The page opens here', after: '',
  beats: [
    [7, 'The plan has two tasks. The first one needs a file that it may not change, so it gets stuck.', before, 'pdd plan', ''],
    [9, 'Until now, that waited for you. Now a planner adds the missing task, and pdd goes on.', before, 'pdd run', first],
    [8, 'The plan shows the new task before the stuck one.', after, 'pdd plan', ''],
    [9, 'You read one change. It says what pdd added and why, and first which file you did not name.', after, 'pdd pull-request month-report', pull.map(plain).join('\n\n')],
    [7, 'Each task has its own commit there, so you can read them one by one.', after, 'git log main..', commits],
    [10, 'A repair can never touch a protected file, such as a check. Then pdd asks you, and says what it tried.', question, 'pdd run', second],
  ],
});
