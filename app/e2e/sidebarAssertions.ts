import type { Locator, Page } from '@playwright/test';
import { expect } from './fixtures';
import { openRivals } from './rivalsDrawer';

/** A visible control is whole, in the column, and receives clicks at both edges. */
async function whole(control: Locator) {
  await expect(control).toBeVisible();
  // Polled: a list that has just opened still moves its neighbours for a moment.
  await expect.poll(() => control.evaluate(el => {
    const b = el.getBoundingClientRect();
    // A disabled control lets the pointer through to its Tip wrapper (styles.css, `.tip-trigger button:disabled`), which is the hover and focus target.
    const on = (y: number) => { const hit = document.elementFromPoint(b.x + b.width / 2, y); return hit === el || (hit && (el.contains(hit) || (hit.classList.contains('tip-trigger') && hit.contains(el)))); };
    return b.left >= 0 && b.right <= innerWidth + 1 && b.top >= 0 && b.bottom <= innerHeight + 1 && on(b.top + 2) && on(b.bottom - 2);
  }), { message: `${await control.textContent()} is whole and unobscured`, timeout: 5_000 }).toBe(true);
}

export async function expectSidebarGlance(page: Page) {
  const sidebar = page.getByRole('complementary', { name: 'Empire sidebar' });
  await expect(sidebar).toBeVisible();
  for (const selector of ['.race-headline', '.sidebar-goal > summary, .sidebar-goal-action .goal-action-btn', '.cta']) {
    const el = sidebar.locator(selector);
    if (!await el.count() || !await el.isVisible()) continue;
    await whole(el);
    await sidebar.locator('.sidebar-scroll').evaluate(el => { el.scrollTop = 0; });
  }
  await sidebar.locator('.sidebar-scroll').evaluate(el => { el.scrollTop = 0; });
  // Minimap is pinned bottom-left with docked lenses; verify it stays inside the viewport when shown.
  const mini = await page.locator('.minimap').boundingBox();
  if (mini) {
    expect(mini.x).toBeGreaterThanOrEqual(0);
    expect(mini.y + mini.height).toBeLessThanOrEqual(await page.evaluate(() => innerHeight + 1));
  }
  const overflows = await sidebar.evaluate(el => [...el.querySelectorAll<HTMLElement>('p, summary, .cta-label, .cta-sub, .sidebar-section-link, .goal-action-note, .goal-action-why, .siege-title, .siege-who, .siege-forecast')].filter(x => x.checkVisibility() && x.clientWidth > 0 && x.scrollWidth > x.clientWidth + 1).map(x => `${x.className}: ${x.scrollWidth}/${x.clientWidth}`));
  expect(overflows, 'no horizontally clipped sidebar text').toEqual([]);
  const ledgerBtn = page.locator('[data-testid="leader-ribbon-ledger"], .vp .vhc-head button.link').first();
  if (await ledgerBtn.count()) await expect(ledgerBtn).not.toContainText(/\d|wins? in/);
}

export async function expectSidebarReachable(page: Page) {
  const sidebar = page.getByRole('complementary', { name: 'Empire sidebar' });
  const scroll = sidebar.locator('.sidebar-scroll');
  // Open the collapsed Rivals table and check its last row alongside the pinned turn action.
  const rivalsToggle = sidebar.getByTestId('leader-ribbon-toggle').first();
  const rivalsWasOpen = (await rivalsToggle.getAttribute('aria-expanded')) === 'true';
  await openRivals(page);
  const rivals = sidebar.getByTestId('leader-ribbon-popover');
  const lastRival = rivals.getByRole('table', { name: 'Rivals' }).locator('.rv-row').last();
  await expect(lastRival).toBeVisible();
  await lastRival.evaluate(el => el.scrollIntoView({ block: 'center' }));
  await whole(lastRival);
  await whole(sidebar.locator('.cta'));
  if (!rivalsWasOpen) {
    await rivals.getByRole('button', { name: 'Close Rivals table' }).click();
    await expect(rivals).toBeHidden();
  }
  const groups = ['.sidebar-alerts', '.sidebar-goal', '.sidebar-turn-more'];
  for (const selector of groups) {
    const detail = sidebar.locator(selector);
    // An empty This Turn (no report, orders or alerts) is hidden beside the race.
    if (!await detail.count() || !await detail.isVisible()) continue;
    const summary = detail.locator(':scope > summary');
    if (!await summary.count()) {
      await detail.locator('button.goal-action-btn').evaluate(el => el.scrollIntoView({ block: 'center' }));
      continue;
    }
    await summary.evaluate(el => el.scrollIntoView({ block: 'center' }));
    if (!await detail.evaluate(el => (el as HTMLDetailsElement).open)) await summary.click();
    if (selector === '.sidebar-turn-more') {
      const orders = detail.locator('.orders-toggle');
      await orders.evaluate(el => el.scrollIntoView({ block: 'center' }));
      if (await orders.getAttribute('aria-expanded') === 'false') await orders.click();
    }
    const targets = detail.locator('button:visible, p:visible');
    if (await targets.count()) {
      const last = targets.last();
      await last.evaluate(el => el.scrollIntoView({ block: 'center' }));
      await whole(last);
    }
    await whole(sidebar.locator('.cta'));
  }
  expect(await scroll.evaluate(el => getComputedStyle(el).overflowY)).toBe('auto');
  expect(await scroll.evaluate(el => getComputedStyle(el).scrollbarWidth)).not.toBe('none');
  if (await scroll.evaluate(el => el.scrollHeight > el.clientHeight + 1)) {
    const wheelTarget = scroll.locator('.hud-card, .sidebar-goal').first();
    await wheelTarget.hover();
    // Reset after hover so Playwright's scroll-into-view during hover cannot satisfy the wheel check.
    await scroll.evaluate(el => { el.scrollTop = 0; });
    await page.mouse.wheel(0, 2000);
    await expect.poll(() => scroll.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  }
  // Open map space below the left side of the wider Leader Ribbon (outside .sidebar-scroll) stays click-through.
  const ribbonBox = await sidebar.locator('.leader-ribbon').boundingBox();
  const scrollBox = await scroll.boundingBox();
  if (ribbonBox && scrollBox && scrollBox.x - ribbonBox.x >= 20 && scrollBox.height >= 20) {
    const mapHit = await page.evaluate(({ x, y }) => {
      const hit = document.elementFromPoint(x, y);
      return !!hit && !hit.closest('.right-sidebar');
    }, { x: ribbonBox.x + 10, y: scrollBox.y + 10 });
    expect(mapHit, 'open map below left side of Leader Ribbon stays click-through').toBe(true);
  }
  const turnMore = sidebar.locator('.sidebar-turn-more');
  const last = await turnMore.isVisible() ? turnMore : sidebar.locator('.rivals');
  if (await last.count() && await last.isVisible()) await last.evaluate(el => el.scrollIntoView({ block: 'end' }));
  await whole(sidebar.locator('.cta'));
  // The race headline exists only while a team holds its VP target.
  if (await sidebar.locator('.race-headline').count()) {
    await sidebar.locator('.race-headline').evaluate(el => el.scrollIntoView({ block: 'nearest' }));
    await whole(sidebar.locator('.race-headline'));
  }
  // Keyboard also reaches the expanded content without being captured by the map.
  const focusTarget = await turnMore.isVisible()
    ? turnMore.locator(':scope > summary')
    : sidebar.locator('.rivals button.rv-row, .rivals-foot button, .leader-ribbon button').first();
  await focusTarget.focus();
  await page.keyboard.press('Tab');
  expect(await sidebar.evaluate(el => el.contains(document.activeElement))).toBe(true);
}

/** The player can drag the sidebar's scrollbar. Only for a spec that shows scrollbars and a sidebar that overflows. */
export async function expectSidebarScrollbarDrags(page: Page) {
  const scroll = page.getByRole('complementary', { name: 'Empire sidebar' }).locator('.sidebar-scroll');
  const fromBottom = () => scroll.evaluate(el => el.scrollHeight - el.clientHeight - el.scrollTop);
  const { client, content, bar } = await scroll.evaluate(el => ({ client: el.clientHeight, content: el.scrollHeight, bar: (el as HTMLElement).offsetWidth - el.clientWidth }));
  expect(content, 'the sidebar overflows').toBeGreaterThan(client + 1);
  expect(bar, 'scrollbar width').toBeGreaterThanOrEqual(4);
  // The wheel puts the thumb at the bottom. After a scroll from code, a press at once can find it in its old place (#4701).
  await scroll.locator('.hud-card, .sidebar-goal').first().hover();
  await page.mouse.wheel(0, content);
  await expect.poll(fromBottom).toBeLessThanOrEqual(1);
  const box = (await scroll.boundingBox())!;
  // The middle of the thumb, allowing for an arrow button as tall as the bar is wide at each end.
  const x = box.x + box.width - bar / 2, y = box.y + box.height - bar - (client - 2 * bar) * client / content / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, Math.max(box.y + 1, y - 75), { steps: 6 });
  // Past halfway and back. A press on the track beside the thumb also scrolls up, but never comes back with the pointer.
  const half = (content - client) / 2;
  await expect.poll(fromBottom, 'dragging the thumb up scrolls up').toBeGreaterThan(half);
  await page.mouse.move(x, y, { steps: 6 });
  await expect.poll(fromBottom, 'dragging the thumb back down scrolls down').toBeLessThan(half);
  await page.mouse.up();
}

/** Navigate through the real disclosure before interacting with its controls. */
export async function revealSidebar(page: Page, group: 'goal' | 'alerts' | 'turn-more') {
  const detail = page.locator(`.right-sidebar .sidebar-${group}`);
  if (group === 'goal' && await detail.locator(':scope > .goal-action').count()) return;
  if (!await detail.count() || await detail.evaluate(el => (el as HTMLDetailsElement).open)) return;
  const summary = detail.locator(':scope > summary');
  await summary.evaluate(el => el.scrollIntoView({ block: 'center' }));
  await summary.click();
}

/**
 * The slim 200 px rail (1000x600 with the unit panel open, the commonest state there) is its own layout: every row
 * stays inside the rail, a summary's count never spills out of its row onto the next (8.9.14 review: "0/3 · +2"
 * wrapped across the divider), and a race list cut by the column says "+N more".
 */
export async function expectSlimRail(page: Page) {
  const sidebar = page.getByRole('complementary', { name: 'Empire sidebar' });
  await expect(page.locator('.game:has(.unit-panel)')).toBeVisible();
  await revealSidebar(page, 'goal');
  const problems = await sidebar.evaluate((root) => {
    const rail = root.getBoundingClientRect();
    const out: string[] = [];
    const name = (el: Element) => `${el.tagName.toLowerCase()}.${String(el.className).split(' ')[0]}`;
    const rows = root.querySelectorAll<HTMLElement>('.race-headline, .sidebar-alerts > summary, .sidebar-goal > summary, .sidebar-turn-more > summary, .rivals .rv-row, .turn-details > .ph, .cta, .cta-sub, .cta .kbd, .sidebar-more');
    for (const el of rows) {
      if (!el.checkVisibility()) continue;
      const b = el.getBoundingClientRect();
      if (b.right > rail.right + 1 || b.left < rail.left - 1) out.push(`${name(el)} sticks out of the rail (${Math.round(b.left)}..${Math.round(b.right)} of ${Math.round(rail.left)}..${Math.round(rail.right)})`);
      if (el.scrollWidth > el.clientWidth + 1) out.push(`${name(el)} is clipped (${el.scrollWidth}/${el.clientWidth})`);
    }
    // A float or wrapped count must stay inside its own summary, never across the divider below it.
    for (const summary of root.querySelectorAll<HTMLElement>('summary')) {
      if (!summary.checkVisibility()) continue;
      const box = summary.getBoundingClientRect();
      for (const child of summary.children) if (child.getBoundingClientRect().bottom > box.bottom + 1) out.push(`${name(child)} spills out of its summary`);
    }
    return out;
  });
  expect(problems, 'the slim rail keeps every row whole').toEqual([]);
  const more = sidebar.getByTestId('sidebar-more');
  if (await more.count()) {
    await expect(more).toHaveText(/^\+\d+ more empires?$/);
    await whole(more);
  }
}
