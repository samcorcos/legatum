// On a phone every word a player reads while deciding is 12 px or more, and every control a thumb can reach is at
// least 44 px each way. A phone-native review found 9–11 px labels on the build cards, 11 px buttons, a 9 px
// disclosure mark and 30 px orders: each looked fine in a still and was too small in the hand.
import { devices, type Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';

const PHONES = ['iPhone SE', 'iPhone 13'] as const;

/**
 * Small on purpose, each with its reason. A selector here is matched with `closest`, so it covers what is inside.
 * Keep it short: a new entry needs a reason a reviewer would accept.
 */
const TEXT_ALLOWED: { selector: string; why: string }[] = [
  // The map's own labels are drawn on the canvas; nothing else is exempt from the text rule.
];
const TARGET_ALLOWED: { selector: string; why: string }[] = [
  // A link inside a sentence is a word in the prose, tapped with the line around it, not a button of its own.
  { selector: 'p a[href], li a[href], p .link, li .link', why: 'inline link inside prose' },
];

type Finding = { kind: 'text' | 'target'; what: string };

/** Every visible, uncovered text node under 12 px and every enabled control under 44 px tall or wide. */
async function audit(page: Page, where: string): Promise<string[]> {
  const found = await page.evaluate(({ textAllowed, targetAllowed }) => {
    const out: Finding[] = [];
    const vw = innerWidth, vh = innerHeight;
    const label = (el: Element) => `${el.tagName.toLowerCase()}${el.className && typeof el.className === 'string' ? `.${el.className.trim().split(/\s+/).join('.')}` : ''}`;
    // Uncovered: the topmost element at the point belongs to this one (a sheet or dialog over it hides it).
    const uncovered = (el: Element, x: number, y: number) => {
      if (x < 0 || y < 0 || x >= vw || y >= vh) return false;
      const top = document.elementFromPoint(x, y);
      return !!top && (el === top || el.contains(top) || top.contains(el));
    };
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const seen = new Set<Element>();
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.textContent?.trim();
      const el = node.parentElement;
      if (!text || !el || seen.has(el)) continue;
      if (el.closest('script, style, svg, canvas, noscript, .sr-only')) continue;
      if (textAllowed.some((a) => el.closest(a))) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const rect = [...range.getClientRects()].find((r) => r.width > 1 && r.height > 1);
      if (!rect || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      // Visually hidden (a 1 px clipped box kept for screen readers) is not text on screen.
      const own = el.getBoundingClientRect();
      if (own.width <= 1 || own.height <= 1) continue;
      if (!uncovered(el, rect.left + rect.width / 2, rect.top + rect.height / 2)) continue;
      seen.add(el);
      const size = parseFloat(getComputedStyle(el).fontSize);
      if (size < 12) out.push({ kind: 'text', what: `${size}px ${label(el)} "${text.slice(0, 32)}"` });
    }
    for (const el of document.querySelectorAll('button, a[href], input:not([type="hidden"]), select, textarea, [role="button"]')) {
      if ((el as HTMLButtonElement).disabled || el.getAttribute('aria-disabled') === 'true') continue;
      if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      if (targetAllowed.some((a) => el.matches(a))) continue;
      const box = el.getBoundingClientRect();
      if (!box.width || !box.height) continue;
      if (!uncovered(el, box.left + box.width / 2, box.top + box.height / 2)) continue;
      if (box.width < 43.5 || box.height < 43.5) {
        const name = (el.getAttribute('aria-label') || (el as HTMLElement).innerText || '').trim().replace(/\s+/g, ' ');
        out.push({ kind: 'target', what: `${Math.round(box.width)}x${Math.round(box.height)} ${label(el)} "${name.slice(0, 32)}"` });
      }
    }
    return out;
  }, { textAllowed: TEXT_ALLOWED.map((a) => a.selector), targetAllowed: TARGET_ALLOWED.map((a) => a.selector) });
  return found.map((f) => `${where}: ${f.kind} ${f.what}`);
}

/** Scroll a sheet through its content a screen at a time, auditing each stop: nothing in it hides below the fold. */
async function auditScrolling(page: Page, where: string): Promise<string[]> {
  const out: string[] = [];
  const body = page.locator('.phone-sheet-body').first();
  await body.evaluate((el) => { el.scrollTop = 0; });
  for (let stop = 0; stop < 30; stop++) {
    await page.waitForTimeout(120);
    out.push(...await audit(page, `${where} (scrolled ${stop})`));
    const moved = await body.evaluate((el) => { const before = el.scrollTop; el.scrollTop += el.clientHeight * 0.8; return el.scrollTop !== before; });
    if (!moved) break;
  }
  return out;
}

test.describe.configure({ mode: 'parallel' });
for (const name of PHONES) test.describe(`phone type and touch targets on ${name}`, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);
  test('turn 1: text is 12 px or more and every control is 44 px each way', async ({ page }) => {
    test.setTimeout(180_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    // The game opens on the capital's tray, which carries the turn's primary in the dock's place.
    await expect(page.locator('.phone-turn-main')).toBeVisible();
    await page.waitForTimeout(1500);
    const problems: string[] = [];
    problems.push(...await audit(page, 'turn 1 with the advisor'));
    // The advisor off, as a player who knows the game plays: the rest is the bare HUD.
    const off = page.getByTestId('advisor').getByRole('button', { name: 'Turn off' });
    if (await off.count()) await off.tap();
    await page.waitForTimeout(400);
    problems.push(...await audit(page, 'map'));

    // The capital's sheet, short and then tall, through all its content.
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { views: Record<number, { me: number; cities: { id: number; owner: number }[] }>; seat: number; select(x: unknown): void } } }).legatum.getState();
      const v = s.views[s.seat];
      s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    await expect(page.locator('.phone-sheet')).toBeVisible();
    await page.waitForTimeout(500);
    problems.push(...await audit(page, 'city sheet'));
    await page.getByRole('button', { name: 'All builds & Buy' }).tap();
    await expect(page.locator('.phone-sheet[data-tall]')).toBeVisible();
    problems.push(...await auditScrolling(page, 'city sheet tall'));
    await page.locator('.phone-sheet-close').tap();

    // A unit's sheet: its short form, then the full card.
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { views: Record<number, { me: number; units: { id: number; owner: number; kind: string }[] }>; seat: number; select(x: unknown): void } } }).legatum.getState();
      const v = s.views[s.seat];
      s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!.id });
    });
    await expect(page.locator('.phone-sheet')).toBeVisible();
    await page.waitForTimeout(500);
    problems.push(...await audit(page, 'unit sheet'));
    await page.locator('.phone-sheet-grip').tap();
    await expect(page.locator('.phone-sheet[data-tall]')).toBeVisible();
    problems.push(...await auditScrolling(page, 'unit card'));
    await page.locator('.phone-sheet-close').tap();

    // This Turn, short and tall.
    await page.locator('.phone-turn-dock').getByRole('button', { name: 'This Turn' }).tap();
    await expect(page.locator('.phone-sheet')).toBeVisible();
    await page.waitForTimeout(400);
    problems.push(...await audit(page, 'This Turn'));
    // A short sheet whose content all shows offers no taller form (its handle is put away).
    if (await page.locator('.phone-sheet-grip').getAttribute('data-fits') === null) {
      await page.locator('.phone-sheet-grip').tap();
      problems.push(...await auditScrolling(page, 'This Turn tall'));
    } else {
      await expect(page.locator('.phone-sheet-grip')).toBeHidden();
      expect(await page.locator('.phone-sheet-body').evaluate((e) => e.scrollHeight <= e.clientHeight + 1)).toBe(true);
    }
    await page.locator('.phone-sheet-close').tap();

    // The Lens, open.
    await page.locator('.map-lenses .lens-toggle').tap();
    await expect(page.locator('.map-lenses')).toHaveAttribute('data-open', 'true');
    problems.push(...await audit(page, 'Lens'));
    await page.getByRole('button', { name: 'Close map options' }).tap();

    // With decisions pending the turn bar's primary walks to them; ending early is This Turn's quiet "End turn
    // anyway", and the check opens as a bottom sheet.
    await expect(page.locator('.phone-turn-dock').getByRole('button', { name: 'End turn' })).toHaveCount(0);
    await page.locator('.phone-turn-dock').getByRole('button', { name: 'This Turn' }).tap();
    await page.getByTestId('phone-end-anyway').tap();
    const check = page.locator('dialog.end-turn-confirmation[open]');
    await expect(check).toBeVisible();
    await page.waitForTimeout(400);
    problems.push(...await audit(page, 'end-turn check'));
    const sheet = (await check.boundingBox())!, vp = page.viewportSize()!;
    expect(Math.round(sheet.x), 'the end-turn check spans the screen').toBe(0);
    expect(Math.round(sheet.width), 'the end-turn check spans the screen').toBe(vp.width);
    expect(Math.round(sheet.y + sheet.height), 'the end-turn check sits on the bottom edge').toBe(vp.height);
    // The primary (what to do instead) is the last button, nearest the thumb.
    const buttons = check.locator('.end-turn-actions .btn');
    const first = (await buttons.nth(0).boundingBox())!, anyway = (await buttons.nth(1).boundingBox())!;
    expect(first.y, 'the primary sits below End turn anyway').toBeGreaterThan(anyway.y);
    await check.getByRole('button', { name: 'Keep planning' }).tap();

    expect(problems, problems.join('\n')).toEqual([]);
  });
});
