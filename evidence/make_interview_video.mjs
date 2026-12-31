// Show `/pdd:interview`: make the pages of three rounds with the real driver, answer them in a browser, and make a video.
//
//     node evidence/make_interview_video.mjs target/debug/pdd evidence/interview.mp4
//
// The commands and the pages are real, and round 2 and the files are the examples of the skill itself. The part of Claude is a
// stand-in: the questions were written before, so this shows how an interview looks and not how well Claude asks. The script
// stops when a command or a page does not do what a caption says. Beside the video it leaves the last page (.html).
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { pageVideo } from './page_video.mjs';
import { must } from '../scripts/page_check/video.mjs';

const { chromium } = createRequire(new URL('../scripts/page_check/', import.meta.url))('playwright-core');
const pdd = path.resolve(process.argv[2]), target = process.argv[3];
const root = mkdtempSync(path.join(tmpdir(), 'pdd-recording-')), repo = path.join(root, 'restaurant'), rounds = path.join(root, 'rounds');
process.on('exit', () => rmSync(root, { recursive: true, force: true }));
mkdirSync(rounds);

const skill = readFileSync(new URL('../plugin/skills/interview/SKILL.md', import.meta.url), 'utf8');
const example = name => skill.split('```' + name + '\n')[1].split('```')[0];
const write = (name, text) => { const p = path.join(repo, name); mkdirSync(path.dirname(p), { recursive: true }); writeFileSync(p, text); };
write('README.md', 'A restaurant\n');
const run = (...args) => {
  const r = spawnSync(pdd, ['interview', ...args], { cwd: repo, encoding: 'utf8' });
  must(r.stdout.startsWith('{'), `pdd interview prints JSON: ${r.stdout}${r.stderr}`);
  return JSON.parse(r.stdout);
};

const head = (n, about) => `id = "bookings-${n}"\nround = ${n}\ntitle = "Booking a table"\nsubtitle = "Round ${n}: ${about}"\nsource = "/pdd:interview"\n`;
const open = (id, title, question, example) => `[[question]]\nid = "${id}"\nsection = "s"\ntitle = "${title}"\nquestion = "${question}"\nexample = "${example}"\nkind = "open"\nno_picture = "An open question has no answers to show."\n`;
const requirements = example('requirements'), glossary = example('glossary');
const part = (text, table, fields) => text.split(`[[${table}]]`).slice(1).map(t => `[[${table}]]\n` + t.split('\n').filter(l => fields.some(f => l.startsWith(f + ' ='))).join('\n')).join('\n');
const TOML = [
  head(1, 'what you want') + 'intro = "Two short questions, in your own words."\nunderstood = "You run a restaurant, and guests book a table on your web page. Paying is part of it."\nstill_open = ["The odd cases", "The words for things"]\n[[section]]\nid = "s"\ntitle = "Your goal"\n'
    + open('goal', 'What must never happen', 'What must never happen with a booking?', 'A guest arrives, and something is wrong with the table.')
    + open('case', 'One real case', 'Tell me about one booking, from start to end.', 'Ada opens the page on Monday.'),
  example('toml'),
  head(3, 'is this right?') + 'intro = "This is everything that will be built. Nothing starts before you say yes."\nout_of_scope = ["Payments"]\n'
    + part(requirements, 'requirement', ['id', 'text']) + '\n'
    + part(glossary, 'term', ['word', 'meaning', 'avoid']).replace(/avoid = \[(.*)\]/g, 'avoid = $1')
    + '\n[[section]]\nid = "s"\ntitle = "Confirm"\n[[question]]\nid = "confirm"\nsection = "s"\ntitle = "Your confirmation"\nquestion = "Is this what must be built?"\nexample = "Ben books table 4 from 20:00, when Ada leaves. He gets it."\ndefault = "Yes. Build exactly this."\nalternatives = ["No. Something is wrong or missing."]\nmust_choose = true\nno_picture = "The list above is the picture."\n',
];

const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 760, height: 540 }, deviceScaleFactor: 1.5 });
const shots = [], made = [];
const shot = async (selector, block = 'center') => {
  await page.evaluate(([s, block]) => { if (s) document.querySelector(s).scrollIntoView({ block }); else scrollTo(0, 0); }, [selector, block]);
  shots.push('data:image/jpeg;base64,' + (await page.screenshot({ type: 'jpeg', quality: 82 })).toString('base64'));
  return shots.length - 1;
};
const go = async n => {
  const file = path.join(rounds, `round-${n}.toml`);
  writeFileSync(file, TOML[n - 1]);
  const said = run(file);
  must(said.round === n && said.page, `round ${n} makes a page: ${JSON.stringify(said)}`);
  made.push(said);
  await page.goto(pathToFileURL(said.page).href);
};
const copied = () => page.locator('#out').inputValue();
const missing = async () => (await copied()).includes('STILL WITHOUT AN ANSWER');

await go(1);
const understood = await shot('#known', 'start');
await page.locator('#correction').fill('Paying is not part of it.');
const corrected = await shot('#known', 'start');
await page.locator('#own-goal').fill('Two parties get the same table.');
await page.locator('#own-case').fill('Ada books table 4 from 18:00 to 20:00. She eats and leaves.');
const goal = await shot('#card-goal');
must((await copied()).includes('correct it like this: Paying is not part of it.') && !(await missing()), 'the answer of round 1 is whole');

await go(2);
must((await page.locator('#known').textContent()).includes('Paying is not part of it.'), 'round 2 says the corrected text');
must(await missing(), 'no answer is chosen before you click');
const choice = await shot('#card-touching', 'start');
await page.locator('#r-touching-default').check();
await page.locator('#r-late-unknown').check();
must((await copied()).includes('(does not know)') && !(await missing()), '"I do not know" is an answer');
const unknown = await shot('#card-late');

await go(3);
const all = await shot('#known', 'start');
must(await missing(), 'the page does not say yes for you');
await page.locator('#r-confirm-default').check();
must((await copied()).includes('Your confirmation (recommended): Yes. Build exactly this.'), 'the confirmation is in the answer');
const confirm = await shot('#card-confirm');
copyFileSync(made[2].page, target.replace(/\.mp4$/, '.html'));
await browser.close();

write('requirements/bookings.toml', requirements.replace('id = "R2"', 'id = "R1"'));
write('plan/units/bookings.toml', example('unit'));
write('glossary.toml', glossary);
const wrong = run('--check', 'bookings');
must(wrong.problems?.length === 1 && wrong.problems[0].reason === 'two requirements have the number R1', 'the check finds the mistake');
write('requirements/bookings.toml', requirements);
const ready = run('--check', 'bookings');
must(ready.interview === 'ready' && ready.requirements === 2, 'the files are ready');

const list = o => Object.entries(o).map(([k, v]) => `${k}: ${v}`).join('\n');
const name = r => list({ ...r, page: path.basename(r.page) });
await pageVideo({
  title: 'An interview before anything is built', stand_in: 'the part of Claude is a stand-in', pdd, shots, target, cover: 24,
  before: 'The page opens here', after: 'The page is answered',
  beats: [
    [5, 'You type /pdd:interview. Claude writes the first round, and pdd makes the page.', null, 'pdd interview round-1.toml', name(made[0])],
    [5, 'It first says what it understood. Here something is wrong.', understood],
    [4, 'You correct it.', corrected],
    [5, 'The first questions are open. You answer in your own words.', goal],
    [7, 'Round 2 asks about odd cases, and shows what each answer means.', choice, 'pdd interview round-2.toml', name(made[1])],
    [6, 'You may say that you do not know. Then Claude looks it up, and does not guess.', unknown],
    [6, 'The last page shows everything that will be built, and the words for it.', all, 'pdd interview round-3.toml', name(made[2])],
    [5, 'Nothing is chosen for you. You say yes yourself.', confirm],
    [6, 'Claude writes the files, and pdd checks them. It finds a number that is there twice.', null, 'pdd interview --check bookings', `${wrong.interview}: ${wrong.problems[0].reason}`],
    [6, 'Now they are ready. You read them, commit them and start the unit.', null, 'pdd interview --check bookings', list(ready)],
  ],
});
