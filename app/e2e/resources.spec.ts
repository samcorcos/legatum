// From the Classical era, strategic supply has an era resource: the era's supply chip with its breakdown, and the
// Classical and Medieval units that use 1 Iron (one line under the unit the city can build, with the core's reason, when no Iron is supplied), in the real WASM engine.
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';
import { mkdirSync } from 'node:fs';
import { endPlanning } from './turnActions';
import { skipPeopleIntro } from './fixtures';

const SHOTS = process.env.LEGATUM_SHOTS_DIR;

/**
 * Advance the founded capital without production, then edit the engine save losslessly (u64 bitset words stay exact) so the
 * capital owns an Iron deposit (or, with `deposit: false`, none, though Iron is revealed) and every Ancient technology
 * is known, so the empire is in the Classical era and Iron is its era resource (its chip is always in the top bar).
 * With `coal`, it also owns two Coal deposits and knows every technology up to the Renaissance plus
 * Industrialization (which reveals Coal), so it is in the Industrial era and Coal is its era resource.
 */
async function ironScenario(page: Page, { coal = false, deposit = true, ironUnits = false, gold }: { coal?: boolean; deposit?: boolean; ironUnits?: boolean; gold?: number } = {}) {
  // Screenshots should show the resource UI without the advisor or the people's introduction.
  await page.addInitScript(skipPeopleIntro);
  await page.addInitScript(() => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  if (await page.locator('.moment-card, [data-celebrate-delta]').count()) await page.keyboard.press('Escape');
  const city = await page.evaluate(async ({ coal, deposit, ironUnits, gold }) => {
    const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
    const { eraTechs } = await import('/src/data.ts' as string) as typeof import('../src/data');
    const s = useGame.getState();
    const raw = s.client!.save();
    // Quote big integers before parsing so nothing loses precision, then unquote them.
    const state = JSON.parse(raw.replace(/([:,[]\s*)(-?\d{16,})(?=\s*[,\]}])/g, '$1"__n$2"'));
    delete state.archive;
    // These Iron checks exercise saved games from before Industry became the default.
    // Industry makes Phalangites and Pikemen free. Keep the Coal case on the new rules.
    if (!coal) state.setup.rule_experiments.industry = false;
    const me = state.players[0];
    if (gold !== undefined) {
      me.gold = gold;
      me.researching = 'Mathematics';
      me.research_queue = ['Mathematics'];
    }
    // The era is the first with an unknown technology: every Ancient one known is the Classical era, every one up to the Renaissance the Industrial.
    const known = [0].concat(coal ? [1, 2, 3] : []).flatMap((era) => eraTechs(era));
    me.techs = [...new Set([...me.techs, ...known, 'IronWorking', 'BronzeWorking', 'Masonry', 'Feudalism', ...(coal ? ['Industrialization'] : [])])];
    const capital = Object.values(state.cities as Record<string, { id: number; owner: number; pos: { q: number; r: number } }>).find((c) => c.owner === 0)!;
    const w = state.map.width;
    const centre = capital.pos.r * w + capital.pos.q + Math.floor(capital.pos.r / 2);
    const owned = state.map.tiles.map((t: { city: number | null }, i: number) => (t.city === capital.id && i !== centre ? i : -1)).filter((i: number) => i >= 0);
    if (deposit) state.map.tiles[owned[0]].resource = 'Iron';
    if (coal) for (const i of owned.slice(1, 3)) state.map.tiles[i].resource = 'Coal';
    // Every unit the empire starts with that can fight becomes a Phalangite, which uses 1 Iron while it exists.
    if (ironUnits) for (const u of Object.values(state.units as Record<string, { owner: number; kind: string }>)) if (u.owner === 0 && !['Settler', 'Scout'].includes(u.kind)) u.kind = 'Phalangite';
    const game = JSON.stringify(state).replace(/"__n(-?\d+)"/g, '$1');
    await s.loadSave({ format: 'legatum-save', version: 1, client: 'wasm', savedAt: '', turn: state.turn, names: ['Player 1'], game });
    return capital.id;
  }, { coal, deposit, ironUnits, gold });
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  return city;
}

async function shot(page: Page, name: string) {
  if (!SHOTS) return;
  // Let entrance animations (tooltips, sheets) finish before capturing.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity));
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const sizes = [
  { name: '1000', width: 1000, height: 600, touch: false },
  { name: '1440', width: 1440, height: 900, touch: false },
];
for (const size of sizes) for (const look of ['atlas'] as const) test.describe(`${look} ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: size.touch, isMobile: size.touch });
  test('two Coal deposits supply 4 Coal, and the chip and tooltip show every line of the sum', async ({ page }) => {
    test.setTimeout(90_000);
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await ironScenario(page, { coal: true });
    const chip = page.locator('.supply-stat.supply-coal');
    await expect(chip).toBeVisible();
    await expect(page.getByTestId('supply-Coal')).toHaveText('4/4');
    const bar = await page.locator('.topbar').boundingBox();
    expect(bar!.width).toBeLessThanOrEqual(size.width);
    expect(await page.locator('.topbar').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    await chip.hover();
    await expect(page.locator('.tip-summary').filter({ hasText: 'Coal:' })).toContainText('Coal: 0 of 4 at work, 4 to spare');
    if (SHOTS) {
      await page.waitForTimeout(400);
      mkdirSync(SHOTS, { recursive: true });
      await page.screenshot({ path: `${SHOTS}/supply-hover-${size.name}.png` });
    }
    await chip.click();
    const tip = page.locator('.supply-tip');
    await expect(tip).toBeVisible();
    await expect(tip).toContainText('0 of 4 Coal at work');
    await expect(tip).toContainText(/Coal(?: with a Mine)?, (?:\d+ tiles? [NESW]+ of |in your land)/);
    await expect(tip).toContainText('Spare');
    await expect(tip).not.toContainText(/stockpile|stored|a turn/i);
    await shot(page, `supply-click-${size.name}`);
    expect(errors).toEqual([]);
  });

  // gate-allow: a test title
  test('Iron supply chip and the units that use Iron', async ({ page }) => {
    test.setTimeout(90_000);
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const city = await ironScenario(page);

    // Top bar: the Iron chip shows what the buildings and units want over what the deposit supplies; the tooltip names the deposit.
    const chip = page.locator('.supply-stat.supply-iron');
    await expect(chip).toBeVisible();
    await expect(page.getByTestId('supply-Iron')).toHaveText('2/2');
    const bar = await page.locator('.topbar').boundingBox();
    expect(bar!.width).toBeLessThanOrEqual(size.width);
    const overflow = await page.locator('.topbar').evaluate((el) => el.scrollWidth - el.clientWidth);
    expect(overflow).toBeLessThanOrEqual(0);
    await chip.click();
    const tip = page.locator('.supply-tip');
    await expect(tip).toBeVisible();
    await expect(tip).toContainText('0 of 2 Iron at work');
    await expect(tip).toContainText(/Iron(?: with a Mine)?, (?:\d+ tiles? [NESW]+ of |in your land)/);
    await shot(page, `topbar-chip-${look}-${size.name}`);
    await page.keyboard.press('Escape');

    // The production picker offers the Iron units with "Uses 1 Iron": a spare Iron is supplied, so none is blocked.
    await page.evaluate(async (id) => {
      const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
      useGame.getState().select({ kind: 'city', id }, true);
    }, city);
    const ironUnits = page.locator('.production-choice').filter({ hasText: 'Uses 1 Iron' });
    expect(await ironUnits.count()).toBeGreaterThan(0);
    for (const card of await ironUnits.all()) await expect(card.getByRole('button', { name: /^Build / })).toBeEnabled();
    await expect(ironUnits.first().locator('.prod-supply-need')).toContainText('Uses 1 Iron');
    await ironUnits.first().scrollIntoViewIfNeeded();
    await shot(page, `pikeman-uses-iron-${look}-${size.name}`);

    expect(errors).toEqual([]);
  });

  test('the Iron chip lists where the Iron goes, unit by kind, and Show selects each unit on the map', async ({ page }) => {
    test.setTimeout(90_000);
    await ironScenario(page, { ironUnits: true });
    const chip = page.locator('.supply-stat.supply-iron');
    await chip.hover();
    await expect(page.locator('.tip-summary').filter({ hasText: 'Iron:' })).toContainText(/Iron: \d+ of \d+ at work, \d+ to spare\. Click to see what uses it\./);
    await page.mouse.move(5, size.height / 2);
    await chip.click();
    const tip = page.locator('.supply-tip');
    await expect(tip.locator('.supply-used .bd-title')).toHaveText('Where your Iron goes');
    const row = tip.locator('.supply-user').filter({ hasText: /^Phalangites?\d/ });
    await expect(row).toHaveCount(1);
    await expect(tip).toContainText(/Enough for (?:one|\d+) more|Bring another Iron deposit/);
    // A row with a Show on map link is as tall as a deposit's row, which has none.
    const deposit = tip.locator('.bd-row').filter({ hasText: /^Iron\b/ }).first();
    expect((await row.boundingBox())!.height).toBe((await deposit.boundingBox())!.height);
    await shot(page, `supply-where-${size.name}`);
    await row.getByRole('button', { name: /^Show .* on the map$/ }).click();
    await expect.poll(() => page.evaluate(async () => {
      const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
      return useGame.getState().selection?.kind;
    })).toBe('unit');
  });

  test('with no Iron supplied each Iron unit sits one line under the unit the city can build, saying it needs Iron', async ({ page }) => {
    test.setTimeout(90_000);
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const city = await ironScenario(page, { deposit: false });
    await expect(page.getByTestId('supply-Iron')).toHaveText('0/0');
    await page.evaluate(async (id) => {
      const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
      useGame.getState().select({ kind: 'city', id }, true);
    }, city);
    const reason = 'Needs 1 Iron: you have none yet. Bring an Iron deposit inside your borders.';
    // A unit line leads with the newest unit the city can start; the newer one short of Iron is one quiet line beneath it
    // ("Pikeman needs Iron"), never a full card of its own, and the city never shows it as buildable.
    const better = page.locator('.city-panel .unit-better').filter({ hasText: /needs Iron/ });
    expect(await better.count()).toBeGreaterThan(0);
    for (const line of await better.all()) {
      const item = (await line.getAttribute('data-better'))!;
      await expect(page.locator(`.city-panel .production-choice[data-item="${item}"]`)).toHaveCount(0);
      await expect(line.locator('xpath=preceding-sibling::*[1]')).toHaveClass(/production-choice/);
      await expect(line.locator('xpath=preceding-sibling::*[1]')).not.toHaveClass(/supply-blocked/);
      // Nothing is queued in this city, so there is nothing for it to wait behind: Queue is off.
      await expect(line.getByRole('button', { name: /^Queue / })).toBeDisabled();
    }
    const first = better.first();
    await first.scrollIntoViewIfNeeded();
    // The core's reason is one hover away.
    await first.locator('.upgrade-detail').hover();
    await expect(page.locator('.tip-bubble:visible').first()).toContainText(reason);
    await page.mouse.move(2, 2);
    // "Iron" opens the Iron supply, which says why there is none.
    await first.getByRole('button', { name: 'Open Iron supply' }).click();
    await expect(page.locator('.supply-tip')).toBeVisible();
    await expect(page.locator('.supply-tip')).toContainText('No Iron deposit inside your borders yet');
    await page.keyboard.press('Escape');
    await shot(page, `blocked-pikeman-${look}-${size.name}`);
    expect(errors).toEqual([]);
  });

  test('top-bar Iron chip counts down immediately as builds and buys are queued this turn (#3347)', async ({ page }) => {
    test.setTimeout(90_000);
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const city = await ironScenario(page, { gold: 600 });
    await expect(page.getByTestId('supply-Iron')).toHaveText('2/2');
    await page.evaluate(async (id) => {
      const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
      useGame.getState().select({ kind: 'city', id }, true);
    }, city);
    await expect(page.locator('.city-panel')).toBeVisible();
    const firstIronUnit = page.locator('.city-panel .production-choice').filter({ hasText: 'Uses 1 Iron' }).first();
    await expect(firstIronUnit).toBeVisible();
    // Queue 1 Iron build -> top bar drops from 2/2 to 1/2 immediately.
    await firstIronUnit.getByRole('button', { name: /^Build / }).click();
    await expect(page.getByTestId('supply-Iron')).toHaveText('1/2');
    await shot(page, `supply-queued-1-${size.name}`);
    // Re-select the city and queue a Buy on an Iron unit -> top bar drops from 1/2 to 0/2 immediately.
    await page.evaluate(async (id) => {
      const { useGame } = await import('/src/store.ts' as string) as typeof import('../src/store');
      useGame.getState().select({ kind: 'city', id }, true);
    }, city);
    const buyIronUnit = page.locator('.city-panel .production-choice').filter({ hasText: 'Uses 1 Iron' }).first();
    await buyIronUnit.getByRole('button', { name: /^Buy / }).click();
    await expect(page.getByTestId('supply-Iron')).toHaveText('0/2');
    // Top bar stays within viewport with no horizontal overflow.
    expect(await page.locator('.topbar').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    // Open the Iron chip breakdown: both queued orders and 0 spare are listed.
    const chip = page.locator('.supply-stat.supply-iron');
    await chip.click();
    const tip = page.locator('.supply-tip');
    await expect(tip).toBeVisible();
    await expect(tip).toContainText('Queued:');
    await expect(tip).toContainText('Buying');
    await expect(tip.locator('.bd-total').first()).toContainText('Spare');
    await expect(tip.locator('.bd-total').first()).toContainText('0');
    await shot(page, `supply-queued-0-tip-${size.name}`);
    expect(errors).toEqual([]);
  });
});
