// The phone shell's Research page (docs/design/phone-native/02-spec.md, section 10; issue 2082): a page, not the
// desktop tree. An era scrubber, what is being researched now, each era as a list of cards whose state reads without
// a tap, a card that opens in place (opening changes nothing) with its own buttons, and the queue in the dock with
// Done, quiet until something is queued. The advisor's research steps ring real controls on the page.
import type { Page } from '@playwright/test';
import { mkdirSync, readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { TECH_NAME } from '../src/data';
import type { TechId } from '../src/types';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const LONGEST = (Object.keys(TECH_NAME) as TechId[]).reduce((a, b) => TECH_NAME[b].length > TECH_NAME[a].length ? b : a);
const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const SHOTS = process.env.LEGATUM_SHOTS;
const shot = async (page: Page, name: string) => {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}-${page.viewportSize()!.width}.png` });
};
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');
const queue = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), r = s.views![s.seat].research;
  const o = (s.orders[s.seat] ?? []).findLast((x) => x.type === 'SetResearch' || x.type === 'SetResearchQueue');
  return o?.type === 'SetResearchQueue' ? o.techs : o?.type === 'SetResearch' ? [o.tech] : r.queue?.length ? r.queue : r.current ? [r.current] : [];
});
/** Ink-filled controls on the page that act. */
const filled = (page: Page) => page.locator('.m-rp .m-btn.pri:visible:not(:disabled)').count();
/** Whether a tap at the middle of this element reaches it (nothing covers it). */
const uncovered = (page: Page, selector: string) => page.locator(selector).first().evaluate((el) => {
  const r = el.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
  return y > 0 && y < innerHeight && el.contains(document.elementFromPoint(x, y));
});

/** What a phone page must hold to at both sizes: nothing sideways, no text under 12 px, 44 px targets. */
async function phoneRules(page: Page) {
  // The page pushes in (240 ms): measure where it comes to rest.
  await page.getByTestId('research-page').evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'no sideways scroll').toBe(true);
  const rp = page.getByTestId('research-page');
  expect(await rp.evaluate((root) => {
    const bad: string[] = [];
    for (const el of root.querySelectorAll<HTMLElement>('*')) {
      const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim());
      if (own && el.getClientRects().length && parseFloat(getComputedStyle(el).fontSize) < 12) bad.push(`${el.className || el.tagName}: ${el.textContent!.trim().slice(0, 20)}`);
      // Off the right edge, unless an ancestor clips it (an ellipsis line).
      const r = el.getBoundingClientRect();
      if (r.width && (r.right > innerWidth + 0.5 || r.left < -0.5)) {
        let clipped = false;
        for (let a = el.parentElement; a && a !== root; a = a.parentElement) if (getComputedStyle(a).overflowX !== 'visible') { clipped = true; break; }
        if (!clipped) bad.push(`${el.className || el.tagName} spills sideways`);
      }
    }
    for (const b of root.querySelectorAll<HTMLElement>('button')) {
      const r = b.getBoundingClientRect();
      if (r.height && r.height < 40 && !b.matches('.m-tc-link')) bad.push(`${b.className || b.textContent}: ${Math.round(r.height)} px tall`);
    }
    return bad;
  })).toEqual([]);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Research page at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('a research goal with nothing queued can be cleared from the now card (#2807)', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^New game/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    const rp = page.getByTestId('research-page'), now = rp.locator('.m-rp-now-card.empty');
    // A short name and the longest one: both must fit beside the button.
    for (const [tech, name] of [['Gunpowder', 'Gunpowder'], [LONGEST, TECH_NAME[LONGEST]]] as const) {
      await page.evaluate((tech) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.select(null);
        s.editOrders((o) => [...o, { type: 'SetResearchGoal', tech }], 'queue');
        s.set({ techOpen: true });
      }, tech);
      await expect(now).toContainText(name);
      await phoneRules(page);
      expect(await now.locator('b').evaluate((el) => el.scrollWidth <= el.clientWidth + 1), `${name} is shown whole`).toBe(true);
      await shot(page, `research-goal-${tech}`);
      await page.getByTestId('clear-goal').tap();
      await expect(now).toContainText('Tap a technology to choose');
      await expect(page.getByTestId('clear-goal')).toHaveCount(0);
      await expect(page.getByTestId('research-done')).not.toHaveClass(/pri/);
      await shot(page, `research-goal-cleared-${tech}`);
    }
  });

  test('turn 1: the advisor rings a card, then Research, then + Queue for its picks, then Done', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: ['welcome'] })));
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^New game/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(page.locator('.m-research')).toBeVisible();
    await page.locator('.m-research').tap();
    const rp = page.getByTestId('research-page');
    await expect(rp).toBeVisible();
    // The desktop research screen is not mounted in the shell.
    await expect(page.locator('dialog.tech-modal')).toHaveCount(0);
    await expect(rp.locator('.m-rp-nav h1')).toHaveText('Research');
    expect((await rp.locator('.m-rp-nav').boundingBox())!.height).toBe(52);
    // Nothing queued: Done is quiet, nothing is filled, and Now researching says what to do.
    await expect(page.getByTestId('research-done')).not.toHaveClass(/pri/);
    expect(await filled(page)).toBe(0);
    await expect(rp.locator('.m-rp-now-card.empty')).toContainText('Tap a technology to choose');
    // States read without a tap: era I has raised cards with a +, later eras are dashed and say what they need.
    await expect(rp.locator('.m-tc.available .m-tc-mark').first()).toBeVisible();
    await expect(rp.locator('.m-tc.locked').first()).toBeAttached();
    await phoneRules(page);
    await shot(page, 'research-turn1');

    // Follow the advisor: each step rings a real, uncovered control on the page.
    const card = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
    await expect(card).toBeVisible();
    const seen: string[] = [];
    for (let i = 0; i < 12; i++) {
      const control = await card.getAttribute('data-advisor-control');
      const text = (await card.innerText()).replace(/\s+/g, ' ');
      seen.push(`${control}: ${text}`);
      if (!control) { await card.getByRole('button').first().tap(); await page.waitForTimeout(400); continue; }
      await expect(ring, `ring for ${text}`).toBeVisible();
      const box = (await ring.boundingBox())!;
      const x = box.x + box.width / 2, y = box.y + box.height / 2;
      const hit = await page.evaluate(([x, y]) => { const el = document.elementFromPoint(x!, y!); return el?.closest('.m-rp') ? (el.closest('button')?.textContent ?? '') : null; }, [x, y]);
      expect(hit, `the ringed control is on the page and uncovered: ${text}`).not.toBeNull();
      if (control === 'closeResearch') {
        expect(text).toContain('Tap Done.');
        await shot(page, 'research-done-ring');
        await page.touchscreen.tap(x, y);
        break;
      }
      if (/Tap \+ Queue\./.test(text) && !seen.slice(0, -1).some((s) => s.includes('Tap + Queue.'))) await shot(page, 'research-queue-ring');
      await page.touchscreen.tap(x, y);
      // Chromium's emulated mouse stays where the finger was and "hovers" whatever scrolls under it: park it on the nav.
      await page.mouse.move(2, 2);
      await page.waitForTimeout(500);
      if (await filled(page)) expect(await filled(page)).toBe(1);
      // While the advisor rings a button on the open card the ring is the call: the toast's Got it is a quiet link and
      // the card's Research steps back to paper.
      const now = (await card.innerText()).replace(/\s+/g, ' ');
      if (/Tap (Research to start it|\+ Queue)\./.test(now)) {
        await expect(card.locator('.btn.primary')).toHaveCount(0);
        expect(await page.locator('.m-rp').evaluate((rp) => [...rp.querySelectorAll<HTMLElement>('.m-tc-acts .m-btn.pri')]
          .every((b) => getComputedStyle(b).backgroundColor === getComputedStyle(rp.querySelector('[data-testid="research-done"]')!).backgroundColor))).toBe(true);
      }
    }
    expect(seen.some((s) => /^tech: .*Tap Research to start it\./.test(s)), seen.join('\n')).toBe(true);
    expect(seen.some((s) => /^queueTech: .*Tap \+ Queue\./.test(s)), seen.join('\n')).toBe(true);
    await expect(rp).toHaveCount(0);
    const picked = await queue(page);
    expect(picked.length).toBeGreaterThanOrEqual(2);
    // Reopened, the queue is in the dock and Done is the one filled button.
    await page.locator('.m-research').tap();
    await expect(rp.locator('.m-rp-q b')).toHaveText(new RegExp(`^${picked.length} queued`));
    await expect(page.getByTestId('research-done')).toHaveClass(/pri/);
    expect(await filled(page)).toBe(1);
    await expect(rp.locator('.m-tc-qn').first()).toBeVisible();
    await phoneRules(page);
    await shot(page, 'research-turn1-queued');
  });

  test('turn 203: later eras, a full queue, prerequisites by name, and queue edits in the open card', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript((save) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', save);
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, save());
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
    await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.locator('.m-research').tap();
    const rp = page.getByTestId('research-page');
    await expect(rp).toBeVisible();
    // It opens on what is being researched now, in view under the scrubber.
    await rp.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    const now = rp.locator('[data-now]');
    await expect(now).toBeInViewport();
    expect(await uncovered(page, '.m-rp-now-card')).toBe(true);
    // Its lines are whole at 320 too (no order badge: Researching now already says it is first).
    expect(await rp.locator('.m-rp-now-card small').evaluateAll((smalls) => smalls.filter((el) => el.scrollWidth > el.clientWidth).map((el) => el.textContent))).toEqual([]);
    // The scrubber: your era underlined in gilt, earlier eras in ink.
    const eras = rp.locator('.m-rp-eras button');
    expect(await eras.count()).toBeGreaterThanOrEqual(8);
    await expect(rp.locator('.m-rp-eras button.on')).toHaveCount(1);
    await phoneRules(page);
    await shot(page, 'research-late');

    // Fill the queue: + Queue on every available card that is not queued yet (each opens in place first).
    const before = (await queue(page)).length;
    let added = 0;
    for (let i = 0; i < 6; i++) {
      const card = rp.locator('.m-tc.available').first();
      if (!(await card.count())) break;
      const tech = await card.getAttribute('data-tech');
      await card.locator('.m-tc-hd').tap();
      // Opening a card changes nothing.
      expect((await queue(page)).length).toBe(before + added);
      const add = rp.locator(`[data-queue-tech="${tech}"]`);
      await expect(add).toBeVisible();
      // While an unqueued card is open its Research is the one filled button; Done steps back.
      expect(await filled(page)).toBe(1);
      await expect(rp.locator(`[data-research-now="${tech}"]`)).toHaveClass(/pri/);
      await expect.poll(() => uncovered(page, `[data-queue-tech="${tech}"]`)).toBe(true);
      await add.tap();
      await page.mouse.move(2, 2);
      added++;
      await expect.poll(async () => (await queue(page)).length).toBe(before + added);
      // Its order badge: last, unless the save's queue needed it earlier (this save's queue predates a prerequisite).
      const order = (await queue(page)).indexOf(tech as never) + 1;
      expect(order).toBeGreaterThan(0);
      await expect(rp.locator(`.m-tc[data-tech="${tech}"] .m-tc-qn`)).toHaveText(String(order));
    }
    expect(added).toBeGreaterThan(0);
    // The engine takes every queue the page sends.
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.errors[s.seat] ?? []).map((e) => JSON.stringify(e)); })).toEqual([]);
    const full = await queue(page);
    await expect(rp.locator('.m-rp-q b')).toHaveText(new RegExp(`^${full.length} queued · done turn \\d+`));
    // Every queued card names its arrival turn (an open card's header keeps only its name; its label still says it).
    for (const t of full) await expect(rp.locator(`.m-tc[data-tech="${t}"] .m-tc-hd`)).toHaveAttribute('aria-label', /turn \d+/);
    await phoneRules(page);
    await shot(page, 'research-late-queue');

    // The last queued card: Research first moves it to the front, Remove takes it out.
    const last = full.at(-1)!;
    // The card just queued is still open (queueing does not close it).
    if (!(await rp.locator(`.m-tc[data-tech="${last}"].open`).count())) await rp.locator(`.m-tc[data-tech="${last}"] .m-tc-hd`).tap();
    await expect(rp.locator(`.m-tc[data-tech="${last}"] .m-tc-body`)).toBeVisible();
    await shot(page, 'research-late-open');
    expect(await filled(page)).toBe(1);
    const first = rp.locator(`[data-research-first="${last}"]`);
    if (await first.count()) {
      await first.tap();
      await expect.poll(async () => (await queue(page))[0]).toBe(last);
    }
    await rp.getByRole('button', { name: `Remove ${await rp.locator(`.m-tc[data-tech="${last}"] .m-tc-text b`).innerText()} from the queue` }).tap();
    await expect.poll(async () => (await queue(page)).includes(last)).toBe(false);

    // A later era: the scrubber jumps there; a locked card names what it needs, and the name goes to that card.
    await eras.last().tap();
    const lastEra = rp.locator('[data-era-section]').last();
    await expect(lastEra.locator('h2')).toBeInViewport();
    // A Needs line is text with inline links: each line is one line tall (the links take their 44 px from ::before).
    expect(await rp.evaluate((root) => [...root.querySelectorAll<HTMLElement>('.m-tc-needs')].filter((p) => p.getClientRects().length).flatMap((p) => {
      const lh = parseFloat(getComputedStyle(p).lineHeight) || parseFloat(getComputedStyle(p).fontSize) * 1.2;
      const range = document.createRange();
      range.selectNodeContents(p);
      const lines = new Set([...range.getClientRects()].map((r) => Math.round(r.bottom))).size;
      const h = p.getBoundingClientRect().height;
      const tall = [...p.querySelectorAll('.m-tc-link')].some((a) => a.getBoundingClientRect().height >= 2 * lh && a.getClientRects().length === 1);
      return h > lines * lh + 2 || tall ? [`${p.textContent}: ${Math.round(h)} px for ${lines} lines of ${lh}`] : [];
    }))).toEqual([]);
    const locked = rp.locator('.m-tc.locked:has(.m-tc-link)').last();
    const need = locked.locator('.m-tc-link').first();
    const needName = await need.innerText();
    await need.tap();
    const opened = rp.locator('.m-tc.open');
    await expect(opened.locator('.m-tc-text b')).toHaveText(needName);
    await expect(opened).toBeInViewport();
    await phoneRules(page);
    await shot(page, 'research-late-future');
    // A far technology's date counts the ones it needs, and says so in the same line.
    // (by name: once it is open its Needs links go, and the locator above would find another card)
    const far = rp.locator(`.m-tc[data-tech="${await locked.getAttribute('data-tech')}"]`);
    await far.locator('.m-tc-hd').tap();
    await page.mouse.move(2, 2);
    await expect(far.locator('.m-tc-facts').last()).toHaveText(/turn \d+, counting the \d+ it needs$/);

    // A game that ends this turn: no date names a turn the game never reaches, and no length sits beside it (#2133).
    await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState();
      g.setState({ views: s.views!.map((v) => ({ ...v, turn_limit: v.turn })) });
    });
    await expect(far.locator('.m-tc-facts').last()).toHaveText(/· after the game ends$/);
    await expect(rp.locator('.m-rp-q b')).toHaveText(/ queued · after the game ends$/);
    await expect(rp.locator('.m-rp-now-card small').last()).toHaveText('After the game ends');
    for (const t of await queue(page)) await expect(rp.locator(`.m-tc[data-tech="${t}"] .m-tc-hd`)).toHaveAttribute('aria-label', /, after the game ends\.$/);
    await phoneRules(page);
    await shot(page, 'research-late-ended');

    // Done (or the back chevron) puts the page away.
    await page.getByTestId('research-done').tap();
    await expect(rp).toHaveCount(0);
    await expect(page.locator('.m-turn')).toBeVisible();
  });
});
