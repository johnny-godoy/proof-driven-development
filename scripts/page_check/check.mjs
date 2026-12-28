// Checks in a real browser that a page works for everyone.
//
//     npm ci --prefix scripts/page_check
//     node scripts/page_check/check.mjs PAGE...          check pages: a file, or an address such as http://localhost:3000/
//     node scripts/page_check/check.mjs --controls       check that this script finds each planted fault
//
// In a project that uses pdd it is in .pdd/tools/page_check/, and the planted faults stay in the repository of pdd. It loads
// nothing from other addresses than the one of the page.
//
// CHROME names the browser. axe-core finds what a machine can find: names, roles, contrast. The rest is tested here:
// every answer can be given with the keyboard alone, the focus is visible, nothing needs a sideways scroll at 320
// pixels, and no control is smaller than 24 pixels. A machine cannot judge whether a text is clear.
import { chromium } from 'playwright-core';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const axe = await readFile(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

/** Go through the page with Tab, and give one answer to each question with the arrow keys. */
async function keyboard(page, found) {
  const groups = await page.evaluate(() => new Set([...document.querySelectorAll('input[type=radio]')]
    .filter(e => e.checkVisibility() && !e.disabled).map(e => e.name)).size);
  const seen = new Set();
  const controls = await page.locator('a[href], button, input, select, textarea, summary, video[controls], [tabindex]').count();
  for (let i = 0; i < 3 * controls + 10; i++) {
    await page.keyboard.press('Tab');
    const at = await page.evaluate(() => {
      const e = document.activeElement;
      if (!e || e === document.body) return null;
      const b = e.getBoundingClientRect();
      // An outline of 2 pixels is enough. Else the look must differ from the one without the focus.
      const look = () => { const s = getComputedStyle(e); return [s.boxShadow, s.borderColor, s.borderWidth, s.backgroundColor, s.textDecorationLine].join(); };
      const outlined = () => { const s = getComputedStyle(e); return s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2; };
      let visible = outlined();
      if (!visible) {
        const still = document.head.appendChild(Object.assign(document.createElement('style'), { textContent: '*{transition:none!important}' }));
        const focused = look();
        e.blur();
        visible = look() !== focused;
        e.focus();
        still.remove();
      }
      return {
        what: e.id || e.textContent.trim().slice(0, 40) || e.tagName.toLowerCase(), radio: e.type === 'radio' && e.name,
        visible,
        onScreen: b.bottom > 0 && b.top < innerHeight && b.right > 0 && b.left < innerWidth,
      };
    });
    if (!at) break;
    if (!at.visible) found.add(`keyboard: the focus on "${at.what}" is not visible`);
    if (!at.onScreen) found.add(`keyboard: the focus on "${at.what}" is outside the screen`);
    if (at.radio && !seen.has(at.radio)) {
      seen.add(at.radio);
      const picked = () => page.evaluate(n => document.querySelector(`input[name="${n}"]:checked`)?.value, at.radio);
      const before = await picked();
      const several = await page.evaluate(n => document.getElementsByName(n).length > 1, at.radio);
      await page.keyboard.press('ArrowDown');
      if (several && (await picked()) === before) found.add(`keyboard: the arrow keys do not change ${at.radio}`);
    }
  }
  if (seen.size !== groups) found.add(`keyboard: Tab reaches ${seen.size} of ${groups} questions`);
}

/** Every finding of one page, as text. `change` runs in the page first; the controls plant their faults with it. */
async function check(browser, url, change) {
  const found = new Set();
  await Promise.all([['light', 1280], ['dark', 1280], ['light', 320], ['dark', 320]].map(async ([colorScheme, width]) => {
    const page = await browser.newPage({ colorScheme, viewport: { width, height: 800 }, reducedMotion: 'reduce' });
    page.on('pageerror', e => found.add(`script: ${e.message}`));
    const own = new URL(url).origin;
    await page.route(/^https?:/, r => (new URL(r.request().url()).origin === own ? r.continue() : r.abort()));
    await page.goto(url, { waitUntil: own === 'null' ? 'load' : 'networkidle' });
    if (change) await page.evaluate(change);
    await page.evaluate(axe);
    const result = await page.evaluate(tags => axe.run(document, { runOnly: tags }), TAGS);
    for (const v of result.violations) for (const n of v.nodes) found.add(`${v.id}: ${v.help}: ${n.target.join(' ')} (${colorScheme})`);
    // axe-core takes a placeholder for a name, and says nothing about a group without one.
    const unnamed = await page.evaluate(() => [...document.querySelectorAll('textarea, input, video, [role=radiogroup]')]
      .filter(e => e.checkVisibility() && !['submit', 'button', 'reset', 'image'].includes(e.type) && !e.labels?.length && !e.getAttribute('aria-label')?.trim() && !(e.getAttribute('aria-labelledby') || '').split(' ').some(i => document.getElementById(i)?.textContent.trim()))
      .map(e => e.id || e.className || e.tagName));
    for (const u of unnamed) found.add(`name: "${u}" has no name for a screen reader`);
    // axe-core also gives up on some colours; those count here, because nobody else looks at them.
    for (const v of result.incomplete) if (v.id === 'color-contrast') for (const n of v.nodes) found.add(`contrast not decided: ${n.target.join(' ')}: ${n.any[0]?.message} (${colorScheme})`);
    const sizes = await page.evaluate(() => ({
      wide: document.documentElement.scrollWidth - innerWidth,
      small: [...document.querySelectorAll('button, nav a, label:has(input), summary, textarea')]
        .filter(e => { const b = e.getBoundingClientRect(); return b.width && (b.width < 24 || b.height < 24); }).map(e => e.id || e.textContent.trim().slice(0, 40)),
    }));
    if (sizes.wide > 0) found.add(`width: at ${width} pixels the page scrolls sideways by ${sizes.wide}`);
    for (const s of sizes.small) found.add(`size: "${s}" is smaller than 24 pixels`);
    if (colorScheme === 'light') await keyboard(page, found);
    await page.close();
  }));
  return [...found];
}

/** Each control: what is broken, how, what the check must say, and the page when it is not control.html. */
const PDD = 'control-pdd.html', OWN = 'own-page.html';
const CONTROLS = [
  ['the good page', null, null],
  ['the good page of `pdd questions`', null, null, PDD],
  ['a good page of a project, with plain radio buttons, a hidden field and a shadow as the focus', null, null, OWN],
  ['no shadow for the focus', () => document.head.append(Object.assign(document.createElement('style'), { textContent: ':focus-visible{box-shadow:none!important}' })), 'is not visible', OWN],
  ['plain radio buttons that Tab skips', () => document.querySelectorAll('input[type=radio]').forEach(i => { i.tabIndex = -1; }), 'Tab reaches 0 of 1', OWN],
  ['a date field without a name', () => { const d = document.querySelector('input[type=date]'); d.closest('label').replaceWith(d); }, 'has no name', PDD],
  ['a text box without a name', () => document.querySelector('textarea.own').removeAttribute('aria-label'), 'has no name'],
  ['pale text', () => { document.querySelector('.q').style.color = '#bbb'; document.querySelector('.q').style.background = '#fff'; }, 'color-contrast'],
  ['a question group without a name', () => document.querySelector('[role=radiogroup]').removeAttribute('aria-labelledby'), 'has no name'],
  ['a picture without words for it', () => document.querySelector('main').append(Object.assign(new Image(), { src: 'data:,' })), 'image-alt'],
  ['no visible focus', () => document.head.append(Object.assign(document.createElement('style'), { textContent: ':focus-visible{outline:none!important}' })), 'is not visible'],
  ['no visible focus on the video', () => document.head.append(Object.assign(document.createElement('style'), { textContent: 'video{outline:none!important}' })), 'is not visible'],
  ['a question that Tab skips', () => document.querySelectorAll('[role=radiogroup]')[0].querySelectorAll('input').forEach(i => { i.tabIndex = -1; }), 'Tab reaches'],
  ['a step that is too wide', () => { document.querySelector('.path li').style.minWidth = '500px'; }, 'scrolls sideways'],
  ['a tiny button', () => { document.querySelector('#copy').style.cssText = 'min-height:0;height:12px;padding:0;font-size:9px'; }, 'smaller than 24'],
  ['a script that fails', () => setTimeout(() => { throw new Error('planted'); }, 0), 'script: planted'],
];

const args = process.argv.slice(2);
if (!args.length) { console.error('usage: check.mjs PAGE... | --controls'); process.exit(2); }
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
let bad = 0;
if (args[0] === '--controls') {
  const here = name => fileURLToPath(new URL(name, import.meta.url));
  for (const page of ['control', 'control-pdd']) execFileSync('python3', [here('../render_questionnaire.py'), here(page + '.toml')]);
  const all = await Promise.all([0, 1, 2].map(async lane => {
    const mine = [];
    for (let i = lane; i < CONTROLS.length; i += 3) mine.push([i, await check(browser, pathToFileURL(here(CONTROLS[i][3] || 'control.html')).href, CONTROLS[i][1])]);
    return mine;
  }));
  for (const [i, found] of all.flat().sort((a, b) => a[0] - b[0])) {
    const [name, , expect] = CONTROLS[i];
    const ok = expect ? found.some(f => new RegExp(expect).test(f)) : !found.length;
    console.log(`${ok ? 'ok  ' : 'FAIL'}  ${expect ? 'reject' : 'accept'} ${name}`);
    if (!ok) { bad++; for (const f of found) console.log('      ' + f); }
  }
} else {
  for (const p of args) {
    const address = /^https?:/.test(p);
    const found = await check(browser, address ? p : pathToFileURL(path.resolve(p)).href);
    console.log(`${found.length ? 'FAIL' : 'pass'}  ${address ? p : path.basename(p)}`);
    for (const f of found) console.log('      ' + f);
    bad += found.length ? 1 : 0;
  }
}
await browser.close();
process.exit(bad ? 1 : 0);
