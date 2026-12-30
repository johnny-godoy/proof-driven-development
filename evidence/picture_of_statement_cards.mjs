// A picture of the page with the cards of the statements (evidence/statement-cards.sh): PAGE.jpg beside PAGE.html.
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const { chromium } = createRequire(new URL('../scripts/page_check/', import.meta.url))('playwright-core');
const html = path.resolve(process.argv[2]);
const browser = await chromium.launch({ executablePath: process.env.CHROME || '/opt/pw-browsers/chromium', args: ['--no-sandbox'] });
const page = await browser.newPage({ viewport: { width: 900, height: 900 }, deviceScaleFactor: 2 });
await page.goto(pathToFileURL(html).href);
await page.locator('article').first().screenshot({ path: html.replace(/\.html$/, '.jpg'), type: 'jpeg', quality: 80 });
await browser.close();
