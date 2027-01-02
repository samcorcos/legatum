// Research takeover regression coverage replaces the removed alternate-era view and shortcut suites.
import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { setMapSeed } from './mapSeed';
import { loadFixture } from './tour/helpers';
import { dismissInterstitials, endPlanning } from './turnActions';
import { RULES, TECHS, TECH_ERA, eraTechs, treeTechs } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import type { useGame } from '../src/store';
import type { TechId } from '../src/types';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const out = fileURLToPath(new URL('../test-results/research-tree/', import.meta.url));
const KNOWN: TechId[] = ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing', 'Mathematics', 'Engineering', 'IronWorking', 'CodeOfLaws', 'Philosophy', 'Feudalism', 'Education', 'CropRotation'];

async function load(page: Page, known: TechId[] = KNOWN, industry = false) {
  const f = researchFixture('Switzerland');
  if (industry) f.setup = { ...f.setup, industry: true, rule_experiments: { ...f.setup.rule_experiments, industry: true } } as never;
  f.players[0].techs = [...known];
  f.players[0].science = 60;
  f.players[1].techs = [...known, 'Chivalry'];
  f.players[0].research = null as never;
  f.players[0].research_queue = [] as never;
  for (const c of f.cities) c.population = 6;
  await openGame(page, coreFixture(f), { turn: 2, waitTurn: false });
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
    // Five lanes always fit: the tree never scrolls vertically, and every card shows all its benefits.
    const scroller = page.locator('.tree-scroll');
    expect(await scroller.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await expect(node('Writing')).toBeInViewport({ ratio: .98 });
    // Writing starts a line of its own, and no line comes into it.
    await expect(tree.locator('[data-link$="-Writing"]')).toHaveCount(0);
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
  test(`the victory race fills the window at ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size); await load(page); await page.keyboard.press('Escape');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ vpExpanded: true }));
    const surface = page.locator('dialog.vh-sheet'); await expect(surface).toBeVisible();
    expect(await surface.boundingBox()).toEqual({ x: 0, y: 0, ...size });
    await shot(page, size, '05-victory');
    await page.keyboard.press('Escape'); await expect(surface).toHaveCount(0);
  });
}

test.describe('as a new player finds it', () => {
  test.use({ techPanel: 'default' });
  for (const size of SIZES) {
    test(`a click on a far technology moves nothing at ${size.width}x${size.height} (#5283)`, async ({ page }) => {
      await page.setViewportSize(size);
      await load(page, [], true);
      const tree = page.getByTestId('tech-tree');
      await expect(page.locator('.tree-inspector')).toHaveCount(0);
      const far = tree.locator('.tree-node[data-tech="Gunpowder"]');
      await far.hover();
      const slip = page.getByTestId('tree-slip');
      await expect(slip).toContainText('Gunpowder');
      const box = (await slip.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width);
      expect(box.y + box.height).toBeLessThanOrEqual(size.height);
      // Where the tree is scrolled to, and the middle of every technology.
      const places = () => page.evaluate(() => [document.querySelector('.tree-scroll')!.scrollLeft, ...[...document.querySelectorAll<HTMLElement>('.tree-node')].map((el) => {
        const r = el.getBoundingClientRect();
        return `${el.dataset.tech} ${Math.round((r.x + r.width / 2) / 2)} ${Math.round((r.y + r.height / 2) / 2)}`;
      })]);
      const before = await places();
      await far.click();
      await expect(far).toHaveAttribute('data-size', 'full');
      expect(await places()).toEqual(before);
      // The whole way there is queued in the row along the bottom, and × takes the last one out again without moving the tree.
      const strip = page.getByTestId('tree-queue');
      const queue = (await plan(page)).queue;
      expect(queue.at(-1)).toBe('Gunpowder');
      await expect(strip.locator('li')).toHaveCount(queue.length);
      await shot(page, size, '10-far-click');
      await strip.getByRole('button', { name: 'Remove Gunpowder from the queue' }).click();
      await expect(far).toHaveAttribute('data-size', 'later');
      expect(await places()).toEqual(before);
      // A queued technology that can start today can go first.
      const ready = strip.locator('li', { has: page.locator('[data-queue-tech="Writing"]') });
      await ready.hover();
      await ready.getByTestId('tree-queue-now').click();
      expect((await plan(page)).queue[0]).toBe('Writing');
    });

    test(`hovering works again after a drag, and the wheel reaches the end of a long queue at ${size.width}x${size.height} (#5283)`, async ({ page }) => {
      await page.setViewportSize(size);
      await load(page, [], true);
      const tree = page.getByTestId('tech-tree'), far = tree.locator('.tree-node[data-tech="Gunpowder"]');
      const scroll = page.locator('.tree-scroll'), box = (await scroll.boundingBox())!;
      const at = { x: box.x + box.width - 60, y: box.y + box.height - 8 };
      await page.mouse.move(at.x, at.y);
      await page.mouse.down();
      await page.mouse.move(at.x - 360, at.y, { steps: 6 });
      await page.mouse.up();
      expect(await scroll.evaluate((el) => el.scrollLeft)).toBeGreaterThan(300);
      await far.evaluate((el) => { el.closest('.tree-scroll')!.scrollLeft += el.getBoundingClientRect().left - 400; });
      const spot = (await far.boundingBox())!;
      await page.mouse.move(spot.x + spot.width / 2, spot.y + spot.height / 2, { steps: 4 });
      await expect(page.getByTestId('tree-slip')).toContainText('Gunpowder');
      await expect(page.getByTestId('tree-status')).toContainText('Click to research 16 technologies');
      // The details keep clear of the technology's name as well as its pictures.
      const slip = (await page.getByTestId('tree-slip').boundingBox())!, name = (await far.locator('.tn-head b').boundingBox())!;
      expect(slip.x >= name.x + name.width || slip.x + slip.width <= name.x).toBe(true);
      await page.mouse.down();
      await page.mouse.up();
      // The whole message is in view, and the bar is no taller for it.
      const status = page.getByTestId('tree-status'), bar = await page.locator('.tree-toolbar').evaluate((el) => el.clientHeight);
      const later = tree.locator('.tree-node[data-tech="AutonomousSystems"]');
      await later.evaluate((el) => { el.closest('.tree-scroll')!.scrollLeft += el.getBoundingClientRect().left - 400; });
      await later.hover();
      await expect(status).toContainText('Shift+click to queue');
      await shot(page, size, '12-long-message', true);
      expect(await page.locator('.tree-toolbar').evaluate((el) => el.clientHeight)).toBe(bar);
      expect(await status.evaluate((el) => [el.scrollWidth - el.clientWidth, el.getBoundingClientRect().bottom <= el.parentElement!.getBoundingClientRect().bottom])).toEqual([0, true]);
      const strip = page.getByTestId('tree-queue'), row = (await strip.locator('ol').boundingBox())!;
      await page.mouse.move(row.x + row.width / 2, row.y + 12);
      for (let i = 0; i < 8; i++) await page.mouse.wheel(0, 600);
      const gone = strip.getByRole('button', { name: 'Remove Gunpowder from the queue' });
      await expect(gone).toBeInViewport({ ratio: .9 });
      const x = (await gone.boundingBox())!;
      await page.mouse.click(x.x + x.width / 2, x.y + x.height / 2);
      await expect(far).toHaveAttribute('data-size', 'later');
    });
  }
});

test.describe('on a touch screen', () => {
  test.use({ hasTouch: true });
  for (const size of SIZES) {
    test(`a tap on a far picture switches to it, and only its + adds it at ${size.width}x${size.height} (#5283)`, async ({ page }) => {
      await page.setViewportSize(size);
      await load(page, [], true);
      const tree = page.getByTestId('tech-tree');
      const tap = async (selector: string) => {
        const el = tree.locator(selector);
        await el.evaluate((node) => { const s = node.closest('.tree-scroll')!; s.scrollLeft += node.getBoundingClientRect().left - 200; });
        const at = (await el.boundingBox())!;
        await page.touchscreen.tap(at.x + at.width / 2, at.y + at.height / 2);
      };
      await tap('.tree-node[data-tech="Writing"]');
      await expect.poll(async () => (await plan(page)).queue).toEqual(['Writing']);
      // A switch takes the cheapest way there, so Writing is no longer first. An addition keeps what is under way first.
      await tap('.tree-node[data-tech="Gunpowder"]');
      await expect.poll(async () => (await plan(page)).queue.at(-1)).toBe('Gunpowder');
      expect((await plan(page)).queue[0]).not.toBe('Writing');
      const first = (await plan(page)).queue[0]!;
      await tap('[data-tech-add="Banking"]');
      await expect.poll(async () => (await plan(page)).queue.at(-1)).toBe('Banking');
      expect((await plan(page)).queue[0]).toBe(first);
      expect((await plan(page)).queue).toContain('Gunpowder');
      await shot(page, size, '11-touch');
      await expect(tree.locator('.tn-add-queue').first()).toBeAttached();
      const middles = await tree.locator('.tree-node[data-size="later"]').evaluateAll((nodes) => nodes.map((node) => {
        node.scrollIntoView({ block: 'nearest', inline: 'center' });
        const r = node.getBoundingClientRect(), hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
        return node.contains(hit) ? '' : (node as HTMLElement).dataset.tech;
      }));
      expect(middles.filter(Boolean)).toEqual([]);
    });
  }
});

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
      return { tech: card.getAttribute('data-tech'), lines: Math.round(name.offsetHeight / parseFloat(getComputedStyle(name).lineHeight)), cut: list.scrollHeight - list.clientHeight, clipped: name.scrollWidth - name.clientWidth };
    }));
    expect(heads.length).toBeGreaterThan(30);
    expect(heads.filter((h) => h.lines !== 1 || h.cut > 1 || h.clipped > 0)).toEqual([]);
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
  // A researched technology can be clicked to read it, so it looks clickable: a hand, and an ink ring under the pointer.
  const other = tree.locator('.tree-node.known:not(.selected)').last();
  await expect(other).toHaveCSS('cursor', 'pointer');
  const ring = other.locator('.tn-benefits'), ink = await other.evaluate((el) => getComputedStyle(el).color);
  await expect(ring).not.toHaveCSS('border-top-color', ink);
  await other.hover();
  await expect(ring).toHaveCSS('border-top-color', ink);
  // With the details put away, clicking a technology on the right brings them back under the pointer, which has not moved.
  await page.getByTestId('tree-details-toggle').click();
  await expect(page.locator('.tree-inspector')).toHaveCount(0);
  const card = tree.locator('.tree-node[data-tech="FusionPower"]');
  await card.evaluate((el) => { const s = el.closest('.tree-scroll')!; s.scrollLeft += el.getBoundingClientRect().left - 840; });
  const box = (await card.boundingBox())!, at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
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

test.describe('branching research contract and non-selectable text', () => {
  const branchOut = fileURLToPath(new URL('../test-results/research-branches/', import.meta.url));
  for (const size of SIZES) {
    test(`branching research contract at ${size.width}x${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      const fixture = researchFixture('Switzerland');
      fixture.players[0].techs = [];
      fixture.players[0].research_queue = [];
      fixture.players[0].research = null;
      await loadFixture(page, coreFixture(fixture), 2);
      await dismissInterstitials(page);
      await page.locator('.topbar .research-chip').click();
      const research = page.getByRole('dialog', { name: 'Research', exact: true });
      const node = (id: TechId) => research.locator(`.tree-node[data-tech="${id}"]`);
      await expect(research).toBeVisible();
      const expectPlan = async (techs: TechId[]) => {
        const current = await page.evaluate(() => {
          const { orders, errors, seat } = (window as unknown as GameWindow).legatum.getState();
          const queue = orders[seat].find((order) => order.type === 'SetResearchQueue');
          return { techs: queue?.techs ?? [], errors: errors[seat] };
        });
        expect(current).toEqual({ techs, errors: [] });
      };
      await node('Philosophy').click();
      await expectPlan(['Writing', 'Philosophy']);
      await expect(node('Philosophy').getByTestId('tree-order-badge')).toHaveText('2');
      await mkdir(`${branchOut}${size.width}`, { recursive: true });
      await page.mouse.move(0, 0);
      await page.screenshot({ path: `${branchOut}${size.width}/classical-rush.png` });
      await expect(node('Education')).toHaveAttribute('data-state', 'locked');
      await node('Education').click({ modifiers: ['Shift'] });
      await expectPlan(['Writing', 'Philosophy', 'Irrigation', 'BronzeWorking', 'Masonry', 'Sailing', 'Currency', 'IronWorking', 'Mathematics', 'Education']);
      await page.screenshot({ path: `${branchOut}${size.width}/medieval-foundation.png` });
      await node('Writing').click();
      await research.getByRole('button', { name: 'Remove Writing from the queue' }).click();
      await expectPlan(['Irrigation', 'BronzeWorking', 'Masonry', 'Sailing', 'Currency', 'IronWorking']);
      await page.keyboard.press('Escape');
      await expect(research).toBeHidden();
    });
  }

  test('shift+click, drag and select-all in the research panel select no text', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const dialog = page.locator('dialog.tech-modal');
    await page.locator('.topbar .research-chip').click();
    await expect(dialog).toBeVisible();

    const selected = () => page.evaluate(() => getSelection()?.toString() ?? '');
    const title = (await dialog.locator('h2').first().boundingBox())!;
    const far = (await dialog.boundingBox())!;
    const end = { x: far.x + far.width - 40, y: far.y + far.height - 40 };

    await page.mouse.click(title.x + 5, title.y + 5);
    await page.keyboard.down('Shift');
    await page.mouse.click(end.x, end.y);
    await page.keyboard.up('Shift');
    expect(await selected()).toBe('');

    await page.mouse.move(title.x + 2, title.y + 5);
    await page.mouse.down();
    await page.mouse.move(end.x, end.y, { steps: 8 });
    await page.mouse.up();
    expect(await selected()).toBe('');

    await page.mouse.dblclick(title.x + 10, title.y + 10);
    expect(await selected()).toBe('');

    await page.keyboard.press('ControlOrMeta+a');
    expect(await selected()).toBe('');
  });
});

test.describe('benefit ledger across eras', () => {
  const eras = ['ancient', 'classical', 'medieval', 'renaissance', 'industrial', 'machine-age', 'electronic-age', 'modern', 'future'];
  const ledgerShots = process.env.TECH_CARD_SHOTS ?? 'test-results/benefit-ledger';

  for (const size of SIZES) for (const [era, name] of eras.entries()) {
    test(`${name} benefit ledger at ${size.width}x${size.height}`, async ({ page }) => {
      test.setTimeout(90_000);
      await page.setViewportSize(size);
      const f = researchFixture('India');
      const known = new Set(TECHS.filter((t) => TECH_ERA[t] < era));
      const prerequisites = (t: TechId) => (RULES.techs as unknown as Record<TechId, { prerequisites?: TechId[] }>)[t].prerequisites ?? [];
      const open = () => TECHS.filter((t) => TECH_ERA[t] === era && !known.has(t) && prerequisites(t).every((p) => known.has(p)));
      while (open().length < 2) known.add(open()[0]);
      f.players[0].techs = [...known];
      f.players[0].research = null as never;
      f.players[0].research_queue = [];
      await openGame(page, coreFixture(f), { turn: 2, savedAt: '2026-10-26T12:00:00Z', waitTurn: false });
      await page.locator('.topbar .research-chip').click();
      const dialog = page.locator('dialog.tech-modal');
      await expect(dialog.locator('.tree-node.available').first()).toBeVisible();
      await expect(dialog.locator('.benefit-ledger')).toHaveCount(1);
      const [first, second] = await dialog.locator('.tree-node.available').evaluateAll(nodes => nodes.slice(0, 2).map(node => (node as HTMLElement).dataset.tech!));
      expect(first).toBeTruthy(); expect(second).toBeTruthy();
      await dialog.locator(`.tree-node[data-tech="${first}"]`).click();
      await dialog.locator(`.tree-node[data-tech="${second}"]`).focus();
      await page.keyboard.press('Enter');
      await expect(dialog.locator('.tree-inspector')).toHaveAttribute('data-tech', second);
      await expect(dialog.locator(`.tree-node[data-tech="${second}"]`).getByTestId('tree-order-badge')).toHaveText('1');
      for (const tech of eraTechs(era)) {
        const node = dialog.locator(`.tree-node[data-tech="${tech}"]`);
        await node.scrollIntoViewIfNeeded();
        await expect(node).toBeInViewport({ ratio: .98 });
        await node.click();
        const ledger = dialog.locator('.tree-inspector .benefit-ledger');
        expect(await ledger.locator('.era-unlock').count()).toBeGreaterThan(0);
        const clipped = await ledger.locator('.era-unlock-label, .era-unlock-gain').evaluateAll((els) => els.filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.textContent));
        expect(clipped, `${tech}: full benefit labels and unit sublines`).toEqual([]);
        for (const art of await ledger.locator('img').all()) {
          await expect(art).toHaveJSProperty('complete', true);
          expect(await art.evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);
        }
        if (tech === 'Feudalism') await expect(ledger).toContainText('From Phalangite');
        if (tech === 'Guilds') await expect(ledger).toContainText('Grand Canal');
        if (tech === 'Education') await expect(ledger).toContainText('University');
        if (tech === 'StealthTechnology') {
          await expect(ledger).toContainText('Stealth Bomber'); await expect(ledger).toContainText('Stealth Fighter');
          await expect(ledger).toContainText('From Jet Fighter'); await expect(ledger).toContainText('Hangars hold 3 aircraft');
        }
      }
      await mkdir(resolve(ledgerShots), { recursive: true });
      await page.screenshot({ path: resolve(ledgerShots, `after-${name}-${size.width}x${size.height}.png`), animations: 'disabled' });
    });
  }
});

for (const size of SIZES) {
  test(`Industry shows its technology tree at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await load(page, KNOWN, true);
    const tree = page.getByTestId('tech-tree');
    const cards = tree.locator('.tree-node');
    await expect.poll(() => cards.evaluateAll((nodes) => nodes.map((el) => el.getAttribute('data-tech')).sort()))
      .toEqual([...treeTechs(true)].sort());
    const scroller = page.locator('.tree-scroll');
    expect(await scroller.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    for (const card of await cards.all()) {
      expect(await card.locator('.tn-benefits').evaluate((el) => el.scrollHeight - el.clientHeight), await card.getAttribute('data-tech') ?? '').toBeLessThanOrEqual(1);
    }
    for (const tech of ['PikeAndShot', 'ScientificMethod', 'Automobile', 'Penicillin', 'Semiconductors']) {
      const node = tree.locator(`.tree-node[data-tech="${tech}"]`);
      await node.scrollIntoViewIfNeeded();
      await node.click();
      // One benefit keeps the same picture column as several.
      const art = page.locator('.tree-inspector .benefit-ledger .era-unlock-art').first();
      expect((await art.boundingBox())?.width, tech).toBe(60);
      await shot(page, size, `industry-${tech}`);
    }
  });
}
