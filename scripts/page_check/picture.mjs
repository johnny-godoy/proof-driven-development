// Take a picture of a whole page: node scripts/page_check/picture.mjs PAGE.html PICTURE.jpg
// CHROME names the browser. The picture is as wide as a comment on GitHub needs.
import { chromium } from 'playwright-core';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [html, target] = process.argv.slice(2);
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 1000, height: 900 }, deviceScaleFactor: 2, reducedMotion: 'reduce' });
await page.goto(pathToFileURL(path.resolve(html)).href);
await page.screenshot({ path: target, fullPage: true, type: 'jpeg', quality: 80 });
await browser.close();
