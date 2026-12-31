// Show what becomes of a problem that you postpone: run the real driver in a small project, answer its real page, and make a video.
//
//     node evidence/make_postponed_video.mjs target/debug/pdd evidence/postponed-problem.mp4
//
// The texts come from what the commands print, and the pictures are screenshots of the page. Only the sessions are a stand-in
// (stand_in_for_questions.py). Nobody can wait for the date in a recording, so the script writes yesterday into the task file,
// and a caption says so. The script stops when a command or the page does not do what a caption says.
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
const read = name => readFileSync(path.join(repo, name), 'utf8');
const git = (...args) => execFileSync('git', ['-c', 'user.name=recording', '-c', 'user.email=recording@invalid', '-c', 'init.defaultBranch=main', ...args], { cwd: repo, encoding: 'utf8' });
const day = n => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
const TASK = 'rename-a-file', LATER = `plan/operations/${TASK}-later-1.toml`;
write('pdd.toml', `[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[review]\nmax_deferral_days = 30\n[worker]\ncommand = ["python3", ${JSON.stringify(fileURLToPath(new URL('stand_in_for_questions.py', import.meta.url)))}]\ntimeout_seconds = 60\n`);
write('.pdd/gates/no-todo.toml', 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n');
write('.pdd/controls/no-todo/has-todo/x.txt', 'todo\n');
write('shop.txt', 'a shop\n');
for (const agent of ['implementer', 'reviewer']) write(`.claude/agents/${agent}.md`, `You are the ${agent}.\n`);
write('.gitignore', 'plan/*\n!plan/operations/\n.pdd/work/\n');
write(`plan/operations/${TASK}.toml`, `id = "${TASK}"\nkind = "code"\nposition = "implementer"\ntask = "Let the user rename a file."\ninputs = []\noutputs = ["${TASK}.txt"]\n`);
git('init', '-q'); git('add', '-A'); git('commit', '-qm', 'start');

/** Run pdd, and give what it prints. */
const run = (...args) => {
  const r = spawnSync(pdd, args, { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd ${args[0]} prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};
const ends = () => run('run').operations.map(o => `${o.operation}: ${o.end}`).join('\n');
/** The line of `pdd ci` about late problems, and what it says below the table. */
const ci = base => {
  const r = spawnSync(pdd, ['ci', '--base', base], { cwd: repo, encoding: 'utf8' });
  const row = r.stdout.split('\n').find(l => l.includes('| nothing is late |')), late = r.stdout.split('\n').find(l => l.includes(' is late since '));
  const note = r.stdout.split('\n').find(l => l.includes('This change says')), last = r.stdout.trim().split('\n').at(-1);
  must(row, `pdd ci has a line about late problems: ${r.stdout}`);
  const [, result] = row.split('|').map(s => s.trim());
  return { passes: r.status === 0, text: [`nothing is late: ${result}`, late, note?.replace(/\*\*|\\/g, ''), last].filter(Boolean).join('\n') };
};

must(ends() === `${TASK}: blocked`, 'the reviewer finds a problem');
const asked = run('questions', path.join(root, 'page'));
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
await page.goto(pathToFileURL(asked.page).href);
const shots = [];
const shot = async (place, block) => {
  await place.evaluate((e, block) => e.scrollIntoView({ block }), block);
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 82 })).toString('base64'));
  return shots.length - 1;
};
const card = page.locator('article').first(), later = card.locator('.choice').nth(2);
must((await later.textContent()).includes('The task starts by itself, at the latest a week before'), 'the page says what happens with a postponed problem');
const p1 = await shot(card, 'start');
await later.locator('input[type=radio]').check();
await later.locator('textarea').first().fill('The file list changes next week anyway.');
await later.locator('input[type=date]').fill(day(5));
const text = () => page.locator('#out').inputValue();
must(!(await text()).includes('STILL WITHOUT'), 'the third field may stay empty');
const p2 = await shot(later, 'center');
const answer = path.join(root, 'answer.txt');
writeFileSync(answer, await text());
must(run('questions', '--take', answer).taken[0].answer === 'applied', 'pdd takes the answer');

const second = ends();
must(second === `${TASK}: done`, 'the work goes on without that problem');
const pull = readFileSync(run('pull-request', TASK).text, 'utf8').split('\n').find(l => l.includes('pdd adds the task'));
must(pull, 'the pull request says that it adds the task');
const last = () => JSON.parse(read(`plan/ops/${TASK}-later-1.json`)).last_commit;
git('merge', '-q', '--no-ff', '-m', 'merge', JSON.parse(read(`plan/ops/${TASK}.json`)).last_commit);
const file = read(LATER);
must(file.includes(`due = "${day(5)}"`) && file.includes('start with a dot'), 'the task has the date and the problem');

write(LATER, file.replace(day(5), day(-1)));
git('commit', '-qam', 'time goes by');
const base = git('rev-parse', 'HEAD').trim(), branch = git('rev-parse', '--abbrev-ref', 'HEAD').trim();
git('checkout', '-qb', 'other-change');
write(`${TASK}.txt`, 'another change\n');
git('commit', '-qam', 'another change');
const stopped = ci(base);
must(!stopped.passes && stopped.text.includes(`${TASK}-later-1 is late since`), 'another change of the file is stopped');
git('checkout', '-q', branch);
const third = ends();
must(third.includes(`${TASK}-later-1: done`), 'the task runs by itself');
git('checkout', '-q', last());
const solved = ci(base);
must(solved.passes && solved.text.includes('solves the postponed problem'), 'the work that solves it passes');

/** Where the problem stands: its way so far, the date, and what a merge of the file does now. */
const WAY = ['You postpone it', 'It is a task', 'Its date', 'It is solved'];
const place = async (step, color, title, lines) => {
  await page.setContent(`<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;width:760px;height:540px;padding:34px 36px;color:#10223a;font:20px/1.45 Inter,"DejaVu Sans",sans-serif}
ol{list-style:none;margin:0 0 40px;padding:0;display:grid;grid-template-columns:repeat(4,1fr)}li{text-align:center;font-size:17px;color:#4a5d73;position:relative;padding-top:44px}
li::before{content:"";position:absolute;top:0;left:50%;width:30px;height:30px;margin-left:-15px;border-radius:50%;border:3px solid #66798c;background:#fff;z-index:1}
li+li::after{content:"";position:absolute;top:13px;right:50%;width:100%;height:4px;background:#c3ccd6}
li.past::before{background:#66798c}li.now{color:#10223a;font-weight:700}li.now::before{border-color:${color};background:${color}}
section{border:3px solid ${color};border-radius:12px;padding:22px 26px}h1{font-size:28px;margin:0 0 12px;color:${color}}p{margin:0 0 10px}
</style><ol>${WAY.map((w, i) => `<li class="${i < step ? 'past' : i === step ? 'now' : ''}">${w}</li>`).join('')}</ol>
<section><h1>${title}</h1>${lines.map(l => `<p>${l}</p>`).join('')}</section>`);
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 86 })).toString('base64'));
  return shots.length - 1;
};
const BLUE = '#1c6f9e', RED = '#a62b1f', GREEN = '#2c6b2f';
const s1 = await place(0, BLUE, 'It waits', ['The task file is in the same pull request as the work.', 'It counts when you merge.']);
const s2 = await place(1, BLUE, `A task until ${day(5)}`, ['It starts when a session is free.', 'A week before its date, it goes before other new work.', 'Until the date, changes of the file are merged as always.']);
const s3 = await place(2, RED, 'Late: other changes are stopped', [`Only for the file ${TASK}.txt.`, 'It ends when the problem is solved, or when you give it another date.']);
const s4 = await place(2, BLUE, 'The task runs', ['A session solves the problem, and the checks and a review follow.']);
const s5 = await place(3, GREEN, 'Solved: this change may be merged', ['pdd took the date out of the task file.', 'pdd cannot see whether the problem is really gone. So it asks you to read that.']);
await browser.close();

const shown = file.split('\n').filter(l => /^(due|reason|repairs|outputs|The problem)/.test(l)).join('\n');
await pageVideo({
  title: 'A postponed problem comes back by itself', stand_in: 'the sessions are a stand-in', pdd, shots, target, cover: 30,
  before: 'The page opens here', after: 'The page is answered',
  beats: [
    [6, 'The reviewer found a problem, and pdd asks you about it.', p1, 'pdd questions', `questions: ${asked.questions}`],
    [8, 'You say: yes, but later. You give a reason and a date, and you see what happens then.', p2],
    [6, 'The work goes on without it. The text of the pull request names the new task.', s1, 'pdd run', second + '\n\n' + pull.replace(/^- |`|\\/g, '')],
    [8, 'After the merge, the problem is a task with your date and your reason.', s2, `cat ${LATER}`, shown],
    [8, 'When the date is over, no other change of that file can be merged. (The recording set the date to yesterday.)', s3, 'pdd ci --base main', stopped.text],
    [6, 'Nobody has to remember the task: the next run starts it, and before other new work.', s4, 'pdd run', third],
    [8, 'The change that solves the problem passes, and tells you to read whether it does.', s5, 'pdd ci --base main', solved.text],
  ],
});
