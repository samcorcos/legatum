import fs from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(new URL('../../../../app/package.json', import.meta.url));
const { chromium } = require('@playwright/test');
const OUT = process.argv[2]; const ONLY = process.argv[3] ? process.argv[3].split(',') : null;
const prototypeUrl = 'http://127.0.0.1:8377/docs/design/phone-native/prototype/index.html';
const browser = await chromium.launch({ headless: true, executablePath: process.env.PW_CHROME || undefined });
for (const [w, h] of [[390, 664], [320, 568]]) {
  fs.mkdirSync(`${OUT}/${w}`, { recursive: true });
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
  const page = await ctx.newPage();
  page.on('console', (m) => { if (m.type() === 'error') console.log('ERR', m.text()); });
  await page.goto(`${prototypeUrl}?w=${w}`, { waitUntil: 'load' });
  await page.waitForTimeout(600);
  const info = await page.evaluate(() => ({
    ids: [...document.querySelectorAll('.phone')].map((p) => [p.dataset.id, p.dataset.clear || '']),
    broken: [...document.images].filter((i) => !i.naturalWidth).map((i) => i.getAttribute('src').split('/assets/')[1]),
    overflow: [...document.querySelectorAll('.phone')].flatMap((p) => { const r = p.getBoundingClientRect(); return [...p.querySelectorAll('.fl,.dock,.btn,.orb,.plq,.li,.nav h1,.th h2')].filter((e) => { const b = e.getBoundingClientRect(); return b.width && (b.right > r.right + 1 || b.left < r.left - 1 || b.bottom > r.bottom + 1); }).map((e) => p.dataset.id + ':' + e.className + ':' + e.textContent.trim().slice(0, 24)); }),
  }));
  console.log(w, 'clear', info.ids.filter((i) => i[1]).map((i) => i.join('=')).join(' '));
  console.log(w, 'broken', [...new Set(info.broken)].join(' ') || 'none');
  console.log(w, 'overflow', info.overflow.join(' | ') || 'none');
  for (const [id] of info.ids) { if (ONLY && !ONLY.includes(id)) continue; await page.locator(`.phone[data-id="${id}"]`).screenshot({ path: `${OUT}/${w}/${id}.png` }); }
  await ctx.close();
}
await browser.close();
