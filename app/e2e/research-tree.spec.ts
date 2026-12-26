// Research takeover regression coverage replaces the removed alternate-era view and shortcut suites.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { dismissInterstitials, endPlanning } from './turnActions';
import { TECHS } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import type { useGame } from '../src/store';
import type { TechId } from '../src/types';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const out = fileURLToPath(new URL('../test-results/research-tree/', import.meta.url));
const KNOWN: TechId[] = ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing', 'Mathematics', 'Engineering', 'IronWorking', 'CodeOfLaws', 'Philosophy', 'Feudalism', 'Education', 'CropRotation'];

async function load(page: Page, known: TechId[] = KNOWN) {
  const f = researchFixture('Switzerland');
  f.players[0].techs = [...known];
  f.players[0].science = 60;
  f.players[1].techs = [...known, 'Chivalry'];
  f.players[0].research = null as never;
  f.players[0].research_queue = [] as never;
  for (const c of f.cities) c.population = 6;
  const game = coreFixture(f);
  await page.addInitScript(({ game }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    // The default view: no remembered choice.
  }, { game });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await dismissInterstitials(page);
  await page.locator('.topbar .research-chip').click();
  await expect(page.locator('dialog.tech-modal')).toBeVisible();
}

const plan = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const orders = s.orders[s.seat];
  const q = orders.findLast((x) => x.type === 'SetResearchQueue');
  const g = orders.findLast((x) => x.type === 'SetResearchGoal');
  return { queue: q?.type === 'SetResearchQueue' ? q.techs : [], goal: g?.type === 'SetResearchGoal' ? g.tech : undefined };
});

async function shot(page: Page, size: { width: number; height: number }, name: string, keepPointer = false) {
  if (!keepPointer) await page.mouse.move(size.width - 2, size.height - 2);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(500);
  await mkdir(`${out}${size.width}x${size.height}/`, { recursive: true });
  await page.screenshot({ path: `${out}${size.width}x${size.height}/${name}.png`, animations: 'disabled' });
}

for (const size of SIZES) {
  test(`research takeover and committed queue at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    await load(page, []);
    const panel = page.locator('dialog.tech-modal');
    const tree = page.getByTestId('tech-tree');
    // gate-allow: negative assertion proves the obsolete view toggle is absent.
    await expect(page.getByRole('group', { name: 'Research view' })).toHaveCount(0);
    expect(await panel.boundingBox()).toEqual({ x: 0, y: 0, ...size });
    const cards = tree.locator('.tree-node');
    await expect.poll(() => cards.evaluateAll((nodes) => nodes.map((el) => el.getAttribute('data-tech')).sort()))
      .toEqual([...TECHS].sort());
    const node = (id: string) => tree.locator(`.tree-node[data-tech="${id}"]`);
    await expect(node('Irrigation')).toBeInViewport({ ratio: .98 });
    // Five rows always fit: the tree never scrolls vertically, and every card shows all its benefits.
    const scroller = page.locator('.tree-scroll');
    expect(await scroller.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await expect(node('Writing')).toBeInViewport({ ratio: .98 });
    await expect(tree).not.toContainText('more benefit');
    await expect(node('Masonry')).toContainText('Alpine Redoubt'); // Switzerland's Walls
    for (const card of await cards.all()) {
      expect(await card.locator('.tn-benefits').evaluate((el) => el.scrollHeight - el.clientHeight), await card.getAttribute('data-tech') ?? '').toBeLessThanOrEqual(1);
    }
    await shot(page, size, '01-choose');
    // Plain click replaces the research queue; Shift+click or the + button appends in order.
    await node('Masonry').click();
    expect((await plan(page)).queue).toEqual(['Masonry']);
    await node('Writing').click();
    expect((await plan(page)).queue).toEqual(['Writing']);
    // Restore Masonry first, then append Writing via Shift+click.
    await node('Masonry').click();
    await node('Writing').click({ modifiers: ['Shift'] });
    expect((await plan(page)).queue).toEqual(['Masonry', 'Writing']);
    await expect(node('Masonry').getByTestId('tree-order-badge')).toHaveText('1');
    await expect(node('Writing').getByTestId('tree-order-badge')).toHaveText('2');
    await expect(node('Masonry').locator('[role="progressbar"]')).toBeVisible();
    await shot(page, size, '02-queue');
    // Two eras ahead: Shift+click appends every technology on the way; nothing is refused.
    await node('Feudalism').click({ modifiers: ['Shift'] });
    const toFeudalism = (await plan(page)).queue;
    expect(toFeudalism.slice(0, 2)).toEqual(['Masonry', 'Writing']);
    expect(toFeudalism.at(-1)).toBe('Feudalism');
    // gate-allow: negative assertion proves the old too-far refusal is gone.
    await expect(page.getByTestId('tree-refusal')).toHaveCount(0);
    await expect(node('Feudalism').getByTestId('tree-order-badge')).toHaveText(String(toFeudalism.length));
    await shot(page, size, '03-far-path-queued');
    // Back to the two-technology queue for the steps below.
    await node('Feudalism').click();
    await page.getByRole('button', { name: 'Remove Feudalism from the queue' }).click();
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.editOrders((o) => o.map((x) => x.type === 'SetResearchQueue' ? { ...x, techs: ['Masonry', 'Writing'] } : x)); });
    expect((await plan(page)).queue).toEqual(['Masonry', 'Writing']);
    // A mouse hover previews switching the path, and hovering the + button previews appending.
    await node('Engineering').hover();
    await expect(node('Engineering').getByTestId('tree-preview-badge')).toBeVisible();
    await expect(page.getByTestId('tree-status')).toContainText(/Click to switch to Engineering \(\d+ technologies\) \(done turn \d+\)/); // gate-allow: the status text is unchanged; eraResearch.ts::arrivalText writes the date now.
    expect((await plan(page)).queue).toEqual(['Masonry', 'Writing']);
    await shot(page, size, '04a-hover-preview', true);
    const addBtn = tree.locator('[data-tech-add="Engineering"]');
    await addBtn.hover();
    await expect(page.getByTestId('tree-status')).toContainText(/Click to add \d+ technologies to queue \(done turn \d+\)/); // gate-allow: the status text is unchanged; eraResearch.ts::arrivalText writes the date now.
    await shot(page, size, '04a2-hover-add-queue', true);
    // One era ahead: Shift+click (or + button) appends the whole path behind the current queue.
    await node('Engineering').click({ modifiers: ['Shift'] });
    const queued = (await plan(page)).queue;
    expect(queued.slice(0, 2)).toEqual(['Masonry', 'Writing']);
    expect(queued.at(-1)).toBe('Engineering');
    expect(queued.length).toBeGreaterThan(3);
    for (const [i, tech] of queued.entries()) await expect(node(tech).getByTestId('tree-order-badge')).toHaveText(String(i + 1));
    await shot(page, size, '04-path-queued');
    // Shift+click on a technology already queued changes nothing.
    await node('Engineering').click({ modifiers: ['Shift'] });
    expect((await plan(page)).queue).toEqual(queued);
    // Hide details: the tree takes the whole width and a third era fits; the choice survives reopening.
    const before = await scroller.evaluate((el) => el.clientWidth);
    await page.getByTestId('tree-details-toggle').click();
    await expect(page.locator('.tree-inspector')).toHaveCount(0);
    expect(await scroller.evaluate((el) => el.clientWidth)).toBeGreaterThan(before + 250);
    await shot(page, size, '04b-details-hidden');
    await page.getByTestId('tree-details-toggle').click();
    await expect(page.locator('.tree-inspector')).toBeVisible();
    await node('Writing').click();
    await page.getByRole('button', { name: 'Remove Writing from the queue' }).click();
    expect((await plan(page)).queue).not.toContain('Engineering');
    await page.keyboard.press('Escape');
    await expect(panel).toHaveCount(0);
    await expect(page.locator('[data-game-map]')).toBeFocused();
    await page.locator('.topbar .research-chip').click();
    await expect(node('Irrigation')).toBeInViewport();
    await page.keyboard.press('Escape');
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 20_000 });
    await dismissInterstitials(page);
  });
}

for (const size of SIZES) {
  test(`the victory race fills the window; Cities and Diplomacy are centred frames inside it at ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size); await load(page); await page.keyboard.press('Escape');
    for (const [state, selector, name] of [['citiesOpen', 'dialog.co-sheet', 'cities'], ['vpExpanded', 'dialog.vh-sheet', 'victory'], ['diplomacyOpen', 'dialog.diplomacy-takeover', 'diplomacy']] as const) {
      await page.evaluate((key) => (window as unknown as GameWindow).legatum.setState({ [key]: true }), state);
      const surface = page.locator(selector); await expect(surface).toBeVisible();
      const box = (await surface.boundingBox())!;
      if (name === 'victory') expect(box).toEqual({ x: 0, y: 0, ...size });
      else {
        expect(box.x, `${name} left edge`).toBeGreaterThan(0);
        expect(box.y, `${name} top edge`).toBeGreaterThan(0);
        expect(Math.abs(box.x * 2 + box.width - size.width), `${name} centred across`).toBeLessThanOrEqual(1);
        expect(Math.abs(box.y * 2 + box.height - size.height), `${name} centred down`).toBeLessThanOrEqual(1);
      }
      await shot(page, size, `05-${name}`);
      await page.keyboard.press('Escape'); await expect(surface).toHaveCount(0);
    }
  });
}

for (const size of SIZES) {
  test(`a queued card keeps its name on one line beside its date at ${size.width} (#2133)`, async ({ page }) => {
    await page.setViewportSize(size); await load(page, []);
    const tree = page.getByTestId('tech-tree');
    // The last technology queues the whole tree: the longest names, with "Done turn N" and "After the game ends".
    const last = tree.locator('.tree-node[data-tech="AutonomousSystems"]');
    await last.scrollIntoViewIfNeeded();
    await last.click({ modifiers: ['Shift'] });
    await expect(last.getByTestId('tree-order-badge')).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const queued = tree.locator('.tree-node:is(.queued, .researching)');
    await expect(queued.locator('.tn-meta[data-late]').first()).toHaveText('After the game ends');
    const heads = await queued.evaluateAll((cards) => cards.map((card) => {
      const name = card.querySelector<HTMLElement>('.tn-head b')!, list = card.querySelector<HTMLElement>('.tn-benefits')!;
      return { tech: card.getAttribute('data-tech'), lines: Math.round(name.offsetHeight / parseFloat(getComputedStyle(name).lineHeight)), cut: list.scrollHeight - list.clientHeight };
    }));
    expect(heads.length).toBeGreaterThan(30);
    expect(heads.filter((h) => h.lines !== 1 || h.cut > 1)).toEqual([]);
    await shot(page, size, '06-long-names-queued');
  });
}

for (const size of SIZES) {
  test(`Clear goal keeps the keyboard on the selected technology at ${size.width}x${size.height} (#2807)`, async ({ page }) => {
    await page.setViewportSize(size);
    await load(page, []);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().editOrders((o) => [...o, { type: 'SetResearchGoal', tech: 'Gunpowder' }], 'queue'));
    const goal = page.getByTestId('tree-goal');
    await goal.scrollIntoViewIfNeeded();
    await shot(page, size, 'goal');
    const selected = await page.locator('.tree-inspector').getAttribute('data-tech');
    // Return presses a control reached with Tab (gameplayKeys.ts), so get there as a keyboard player does.
    const clear = goal.getByRole('button', { name: 'Clear goal' });
    for (let i = 0; i < 30 && !(await clear.evaluate((el) => el === document.activeElement)); i++) await page.keyboard.press('Tab');
    await expect(clear).toBeFocused();
    // Browsing another era first: the technology that gets the focus must come back into view.
    const node = page.locator(`.tree-node[data-tech="${selected}"]`);
    await node.evaluate((el) => { for (let a = el.parentElement; a; a = a.parentElement) a.scrollLeft = 3000; });
    await expect(node).not.toBeInViewport();
    await page.keyboard.press('Enter');
    await expect(goal).toHaveCount(0);
    expect((await plan(page)).goal ?? null).toBeNull();
    await expect(node).toBeFocused();
    await expect(node).toBeInViewport();
    await shot(page, size, 'goal-cleared');
  });
}

test('the finished tree opens on its last era, and a click opens no hover card by itself at 1000x600', async ({ page }) => {
  const size = { width: 1000, height: 600 };
  await page.setViewportSize(size);
  await load(page, [...TECHS]);
  const tree = page.getByTestId('tech-tree');
  // The pips stand right after the era's name.
  await expect(tree.locator('.tree-era.current .tree-era-pips')).toBeInViewport({ ratio: .98 });
  await expect(tree.locator('.tree-node.selected')).toBeInViewport({ ratio: .98 });
  await shot(page, size, '08-finished-tree');
  // A researched card can be clicked to read it, so it looks clickable: a hand, and an ink border under the pointer.
  // The selected card keeps its ink outline there.
  const border = (el: Element) => getComputedStyle(el).borderTopColor;
  const outline = await tree.locator('.tree-node.selected').evaluate(border);
  const other = tree.locator('.tree-node.known:not(.selected)').last();
  await expect(other).toHaveCSS('cursor', 'pointer');
  await expect(other).not.toHaveCSS('border-top-color', outline);
  for (const node of [other, tree.locator('.tree-node.selected')]) {
    await node.hover();
    await expect(node).toHaveCSS('border-top-color', outline);
  }
  // With the details put away, clicking a card on the right brings them back under the pointer, which has not moved.
  await page.getByTestId('tree-details-toggle').click();
  const card = tree.locator('.tree-node[data-tech="FusionPower"]');
  await card.evaluate((el) => { const s = el.closest('.tree-scroll')!; s.scrollLeft += el.getBoundingClientRect().left - 700; });
  const box = (await card.boundingBox())!, at = { x: box.x + 200, y: box.y + box.height / 2 };
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.up();
  await expect(page.locator('.tree-inspector')).toBeVisible();
  expect(await page.evaluate(({ x, y }) => !!document.elementFromPoint(x, y)?.closest('[data-unlock-hover]'), at)).toBe(true);
  await page.waitForTimeout(700);
  // gate-allow: negative assertion proves a still pointer opens nothing.
  await expect(page.getByTestId('unlock-card')).toHaveCount(0);
  await shot(page, size, '09-finished-tree-details-back', true);
  // Moving onto a row still shows its card.
  await page.locator('.tree-inspector [data-unlock-hover]').first().hover();
  await expect(page.getByTestId('unlock-card')).toBeVisible();
});
