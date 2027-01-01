import { mkdirSync } from 'node:fs';
import path from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame, openSave, readSaveFile } from './autosave';
import { endPlanning } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { fromOffset, ring, tileIndex, hexEq, toOffset } from '../src/hex';
import { spawnUnit } from '../src/test/fixtureEngine';
import { refreshVision } from '../src/test/fixtureEngine';

// Aircraft are understandable (user, 2026-10-17, Fighter at T204: "it's not clear to me that anything happened
// after that... the only action is 'rebase'"). A Fighter on guard says so (the city card, This Turn, the map's
// rings); an aircraft with a target in reach asks for a decision in the Return queue and its picker is on the
// map; a finished aircraft states its job. At the user's laptop window and a desktop one.
type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: {
    air: { center: Hex; rings: [number, string][]; pick: string | null; candidates: Hex[] } | null; toScreen(hex: Hex): { x: number; y: number };
    airOrders: { lines: { from: Hex; to: Hex; air: string }[]; wings: Record<string, string> };
  };
};

const SIZES = [{ name: '1000x600', width: 1000, height: 600 }, { name: '1440x900', width: 1440, height: 900 }] as const;
const SHOTS = path.resolve('test-results/air-wing');
const PLANES = [{ id: 900, kind: 'Bomber' }, { id: 901, kind: 'Fighter' }] as const;

/** Waypost Seven with a Bomber and a Fighter in the hangar and two enemy Spearmen three tiles out (the siege fixture's approach). */
async function start(page: Page, opts: { enemies?: boolean; planes?: readonly { id: number; kind: string }[]; producing?: 'Fighter' | 'Bomber'; forest?: boolean; noCities?: boolean; rebaseDestination?: boolean; hp?: number; techs?: string[]; gold?: number; rivalPlane?: string } = {}) {
  const { enemies = true, planes = PLANES, producing, forest = false, rebaseDestination = false, hp = 100 } = opts;
  const setup = siegeFixture({ approach: true });
  if (!enemies) setup.fixture.units = setup.fixture.units.filter((u) => u.owner === 0);
  // A Bomber reaches 8 tiles, so the enemy city is a target too: nothing in reach means no enemy cities either (the game would end if this were played on).
  if (!enemies && opts.noCities) {
    const kept = new Set(setup.fixture.cities.filter((c) => c.owner === 0).map((c) => c.id));
    // A save whose tile points at a removed city is invalid, so clear those tiles too.
    setup.fixture.tileCity = setup.fixture.tileCity.map((id) => (id >= 0 && !kept.has(id) ? -1 : id));
    setup.fixture.cities = setup.fixture.cities.filter((c) => kept.has(c.id)); setup.fixture.knownCities = {};
  }
  if (forest) {
    // Forest on the two rings between the city and the Spearmen three tiles out: a ground shooter has no line, and the
    // city cannot see over it, so a Scout of yours stands beside the first Spearman to give the strike its sight.
    const f = setup.fixture;
    const home = f.cities.find((c) => c.id === setup.own)!.pos;
    for (const r of [1, 2]) for (const h of ring(home, r)) f.terrain[tileIndex(h, f.width, f.height)] = 'Forest';
    const front = f.units.find((u) => u.owner !== 0)!;
    const beside = ring(front.pos, 1).find((h) => !hexEq(h, home) && f.terrain[tileIndex(h, f.width, f.height)] === 'Plains' && !f.units.some((u) => hexEq(u.pos, h)));
    spawnUnit(f, 0, 'Scout', beside ?? fromOffset(10, 9), false);
    refreshVision(f);
  }
  setup.fixture.players[0].techs.push(...(opts.techs ?? []) as typeof setup.fixture.players[0]['techs']);
  if (opts.gold !== undefined) setup.fixture.players[0].gold = opts.gold;
  const own = setup.fixture.cities.find((c) => c.id === setup.own)!;
  const destination = rebaseDestination ? (() => {
    const [col, row] = toOffset(own.pos);
    const target = { ...own, id: setup.fixture.nextCityId++, name: 'Emain Macha', pos: fromOffset(col + 2, row) };
    setup.fixture.cities.push(target);
    return target;
  })() : null;
  if (producing) {
    own.producing = { kind: 'Unit', unit: producing };
    own.prod = 400;
    setup.fixture.players[0].techs.push('Flight', 'AirPower');
    setup.fixture.players[0].stock = { Oil: 10 };
  }
  const aircraft = JSON.stringify([...planes.map((p) => ({ id: p.id, kind: p.kind, city: setup.own, hp })), ...(destination ? [{ id: 902, kind: 'Bomber', city: destination.id, hp: 100 }] : []),
    ...(opts.rivalPlane ? [{ id: 901, kind: opts.rivalPlane, city: setup.walled, hp: 100 }] : [])]);
  // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text.
  // Saves are validated: aircraft ids may not exceed the next unit id.
  const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":902');
  const game = save.replace(/^\{/, planes.length ? `{"aircraft":${aircraft},` : '{');
  await openGame(page, game, { turn: 2 });
  return { ...setup, destination: destination?.id };
}

const store = <T,>(page: Page, fn: (s: ReturnType<typeof useGame.getState>) => T) =>
  page.evaluate((src) => (new Function('s', `return (${src})(s)`) as (s: unknown) => unknown)((window as unknown as GameWindow).legatum.getState()), fn.toString()) as Promise<T>;

async function shot(page: Page, size: string, name: string, park = true) {
  mkdirSync(path.join(SHOTS, size), { recursive: true });
  if (park) await page.mouse.move(1, 330);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(350);
  await page.screenshot({ path: path.join(SHOTS, size, `${name}.png`), animations: 'disabled' });
}

const openCity = (page: Page, id: number) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);
const plane = (page: Page, id: number) => page.locator(`[data-plane="${id}"]`);

/**
 * The rival's Peace offer, refused as a player does: an incoming offer opens full-screen peace talks once, and
 * afterwards the call to action ("Answer offer") brings it back. Return cycles the whole decision list, so it
 * may reach a unit first. True when an offer was refused.
 */
async function refuseOffer(page: Page) {
  const talks = page.getByTestId('peace-talks');
  if (!await talks.isVisible()) {
    const cta = page.locator('.seatbar .cta').first();
    if (!(await cta.innerText()).includes('Answer offer')) return false;
    await cta.click();
  }
  const refuse = talks.getByTestId('answer-decline');
  await refuse.click();
  await expect(talks).toHaveCount(0);
  await page.keyboard.press('Escape');
  return true;
}
/** What the map keeps of the air wing's answers once the card has moved on: the order lines and each wing's badge. */
const airMarks = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatumMap.airOrders);
/** An order moves the selection on after 120 ms (as a land unit's does): wait until it has left this aircraft. */
const movedOn = (page: Page, id: number) => expect.poll(() => store(page, (s) => (s.selection?.kind === 'air' && 'id' in s.selection ? s.selection.id : null))).not.toBe(id);
const openPlane = (page: Page, id: number) => page.evaluate((planeId) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: planeId }, true), id);
const noSideways = (page: Page, selector: string) => page.locator(selector).first().evaluate((el) => el.scrollWidth <= el.clientWidth + 1);

for (const size of SIZES) {
  test.describe(size.name, () => {
    test.use({ viewport: { width: size.width, height: size.height } });

    test('Air lens toggles friendly coverage and overlap', async ({ page }) => {
      await start(page, { planes: [{ id: 900, kind: 'Biplane' }, PLANES[1]] });
      const lenses = page.locator('.map-lenses');
      const choose = async (name: string) => {
        const toggle = lenses.locator('.lens-toggle');
        if (await toggle.isVisible()) await toggle.click();
        await lenses.getByRole('radio', { name, exact: true }).click();
      };
      await expect(lenses).toBeVisible();
      await choose('Air');
      await expect(lenses).toHaveAttribute('data-lens', 'air');
      await expect(lenses.locator('.lens-legend')).toContainText('Deeper blue');
      await shot(page, size.name, 'air-lens');
      await page.mouse.move(size.width / 2, size.height / 2);
      await page.mouse.wheel(0, 360);
      await shot(page, size.name, 'air-lens-zoomed-out');
      await choose('Default');
      await expect(lenses).toHaveAttribute('data-lens', 'default');
      await expect(lenses.locator('.lens-legend')).toHaveCount(0);
      await shot(page, size.name, 'air-lens-off');
    });

    test('the city keeps a compact hangar; selecting a plane opens the left unit card and its map art', async ({ page }) => {
      const setup = await start(page);
      await openCity(page, setup.own);
      await expect(page.getByTestId('city-hangar')).toHaveAttribute('aria-label', 'City hangar: 2 of 2 slots used');
      await expect(page.getByTestId('hangar-slot')).toHaveCount(2);
      await expect(page.getByTestId('air-wing')).toHaveCount(0);
      await page.getByRole('button', { name: /Bomber, 100 health/ }).click();
      await expect(page.getByTestId('air-wing')).toBeVisible();
      await expect(page.getByTestId('air-wing')).toHaveAttribute('data-selected-plane', '900');
      await expect(page.getByTestId('air-wing').locator('.up-kind')).toHaveText('Bomber');
      await shot(page, size.name, 'bomber-unit-card-and-map-art');
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('Escape');
      await expect(page.getByTestId('air-wing')).toHaveCount(0);
    });

    test('idle aircraft with nothing to strike are in the Return queue like any unit, each with a card', async ({ page }) => {
      const setup = await start(page, { enemies: false, noCities: true });
      // The hangar's two aircraft ask for orders (and so does the Scout): the dock counts them.
      await expect(page.locator('.seatbar .cta .cta-label')).toHaveText(/units? needs? orders/);
      await expect(page.getByTestId('air-watch')).toHaveCount(0);
      await shot(page, size.name, 'queue-idle-aircraft');
      // The rival Byzantium AI opens with a Peace offer (it can no longer buy peace), and a decision to respond comes first: answer it through the panel, as a player does.
      await page.keyboard.press('Escape');
      for (let i = 0; i < 8 && (await store(page, (s) => s.selection?.kind)) !== 'air'; i++) {
        if (!await refuseOffer(page)) await page.keyboard.press('Enter');
        await page.waitForTimeout(150);
      }
      // The Bomber's city opens with its card; there is nothing to pick, so no picker.
      expect(await store(page, (s) => [s.selection?.kind, s.air.plane, s.air.what])).toEqual(['air', 900, null]);
      const bomber = plane(page, 900);
      await expect(bomber).toContainText('no targets within 8 tiles');
      await expect(bomber).toContainText('No enemy unit or city is visible within 8 tiles of Waypost Seven');
      await expect(bomber.getByRole('button', { name: /^(Recon|Wait for target|Air superiority|Skip this turn|Rebase)/ })).toHaveText(['Recon…A', 'Wait for targetF', 'Skip this turnSpace', 'Rebase…R']);
      await expect(bomber.getByRole('button', { name: /Rebase/ })).toBeDisabled();
      await shot(page, size.name, 'queue-idle-bomber');
      await bomber.locator('button[aria-keyshortcuts="Space"]').click();
      // Skip answers it, and the queue moves on by itself to the Fighter in the same hangar; the wing's badge keeps the answer.
      await expect.poll(() => store(page, (s) => s.selection?.id)).toBe(901);
      await expect.poll(async () => (await airMarks(page)).wings[setup.own]).toBe('skip');
      const fighter = plane(page, 901);
      await expect(fighter).toHaveAttribute('data-air-state', 'guard');
      await expect(fighter).toContainText('Needs orders · on guard over 5 tiles around Waypost Seven');
      await expect(fighter.getByRole('button', { name: /^(Recon|Wait for target|Air superiority|Skip this turn|Rebase)/ })).toHaveText(['Recon…A', 'Air superiorityF', 'Skip this turnSpace', 'Rebase…R']);
      await expect(fighter.getByRole('button', { name: /Rebase/ })).toBeDisabled();
      // The map rings what they cover: the Bomber's 8, the Fighter's 5 (it guards as far as it strikes), widest first, each labelled.
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatumMap.air?.rings)).toEqual([[8, 'Bomber strikes 8 tiles'], [5, 'Fighter Air Superiority and strikes within 5 tiles']]);
      await fighter.getByRole('button', { name: 'Air superiority' }).click();
      await expect(page.getByTestId('air-watch')).toContainText('Fighter · Air superiority');
      await expect(page.getByTestId('air-watch')).toContainText('Waypost Seven');
      await expect(page.getByTestId('air-watch')).toContainText('covers 5 tiles');
      await movedOn(page, 901);
      await expect.poll(async () => (await airMarks(page)).wings[setup.own]).toBe('guard');
      // Reopened, its card keeps the answer.
      await openPlane(page, 901);
      await expect(fighter.locator('.up-status')).toHaveText('Air superiority: covers 5 tiles around Waypost Seven');
      await fighter.scrollIntoViewIfNeeded();
      expect(await noSideways(page, '[data-testid="air-wing"]')).toBe(true);
      await shot(page, size.name, 'city-air-wing-guard');
      // Both answered: ending the turn no longer asks about the air wing.
      expect(await store(page, (s) => s.airHeld[s.views![s.seat].me].planes)).toEqual([900]);
    });

    test('a damaged Bomber heals in its hangar: Heal (H) rests it until full, and the card shows the recovery', async ({ page }) => {
      // The rival city stays in reach (removing it would end the game): healing sits out the target.
      const setup = await start(page, { enemies: false, hp: 25 });
      await openPlane(page, 900);
      const bomber = plane(page, 900);
      await expect(bomber.getByTestId('air-heal-hint')).toHaveText('Heals 20 health a turn while it rests in its hangar (no strike, scout or rebase).');
      await expect(bomber.getByRole('button', { name: /^Heal/ })).toBeVisible();
      if (size.height === 600) {
        // Skip sits as close under Heal as the other rows do.
        const heal = (await bomber.getByRole('button', { name: /^Heal/ }).boundingBox())!, skip = (await bomber.getByRole('button', { name: 'Skip this turn' }).boundingBox())!;
        expect(skip.y - heal.y - heal.height).toBeGreaterThan(0);
        expect(skip.y - heal.y - heal.height).toBeLessThanOrEqual(4);
      }
      await shot(page, size.name, 'heal-damaged-bomber');
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('h');
      // Heal answers it and the queue moves on; the wing's badge keeps the answer, and the card says it when reopened.
      await movedOn(page, 900);
      await expect.poll(async () => (await airMarks(page)).wings[setup.own]).toBe('heal');
      await openPlane(page, 900);
      await expect(bomber.locator('.up-status')).toHaveText('Healing: full in 4 turns');
      await expect(bomber.getByRole('button', { name: /^Heal/ })).toHaveClass(/active/);
      await expect(bomber).toContainText('Heals 20 health a turn. Asks for orders again at full health.');
      await shot(page, size.name, 'heal-bomber-healing');
      // The Fighter is damaged too; it stands down to heal as well.
      await openPlane(page, 901);
      await plane(page, 901).getByRole('button', { name: /^Heal/ }).click();
      await movedOn(page, 901);
      await openPlane(page, 901);
      await expect(plane(page, 901).locator('.up-status')).toHaveText('Healing in the hangar: full in 4 turns');
      await shot(page, size.name, 'heal-fighter-healing');
      // A rival Peace offer may stand in the way of ending the turn.
      await page.keyboard.press('Escape');
      await refuseOffer(page);
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 25_000 });
      expect(await store(page, (s) => s.views![s.seat].aircraft?.map((p) => [p.id, p.hp]))).toEqual([[900, 45], [901, 45]]);
      // Still healing next turn: answered, so it does not ask for orders.
      await openPlane(page, 900);
      await expect(plane(page, 900).locator('.up-status')).toHaveText('Healing: full in 3 turns');
      await expect(plane(page, 900).locator('.hp-bar').locator('..')).toContainText('45');
      await shot(page, size.name, 'heal-bomber-next-turn');
    });

    test('disband queues from the Air Wing and Shift+X, and frees the slot after resolution', async ({ page }) => {
      const setup = await start(page, { enemies: false });
      await openPlane(page, 900);
      const bomber = plane(page, 900);
      const disband = bomber.getByRole('button', { name: /^Disband/ });
      await expect(disband).toBeVisible();
      await shot(page, size.name, 'disband-available');
      await disband.click();
      const orders = () => store(page, (s) => s.orders[s.seat].filter((o) => o.type === 'DisbandUnit'));
      await expect.poll(orders).toEqual([{ type: 'DisbandUnit', unit: 900 }]);
      await expect(bomber).toContainText('Disbands at turn end');
      await shot(page, size.name, 'disband-queued');
      await bomber.getByRole('button', { name: /^Cancel order/ }).click();
      await expect.poll(orders).toEqual([]);
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('Shift+X');
      await expect.poll(orders).toEqual([{ type: 'DisbandUnit', unit: 900 }]);
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 25_000 });
      await openCity(page, setup.own);
      await expect(page.getByTestId('city-hangar')).toHaveAttribute('aria-label', 'City hangar: 1 of 2 slots used');
      await expect(page.getByTestId('hangar-slot-empty')).toHaveCount(1);
      expect(await store(page, (s) => s.views![s.seat].aircraft?.filter((p) => p.id === 900))).toEqual([]);
    });

    test('aircraft shortcuts open available pickers and explain a full hangar', async ({ page }) => {
      const setup = await start(page, { rebaseDestination: true });
      await openCity(page, setup.own);
      await expect(page.getByRole('button', { name: /Bomber, 100 health/ })).toBeVisible();
      await openPlane(page, 900);
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('s');
      expect(await store(page, (s) => s.air)).toMatchObject({ plane: 900, what: 'strike' });
      await page.evaluate((to) => {
        const store = (window as unknown as GameWindow).legatum;
        store.setState({ air: { plane: null, what: null, hover: null } });
        store.getState().editOrders((orders) => [...orders, { type: 'Rebase', plane: 900, to: to! }, { type: 'Rebase', plane: 901, to: to! }], 'commit');
      }, setup.destination);
      expect(await store(page, (s) => s.errors[s.seat].map((error) => error.message))).toEqual(["Emain Macha's hangar is full (2 aircraft)"]);
      await openPlane(page, 901);
      await expect(plane(page, 901)).not.toContainText('Rebasing this turn');
      await expect(plane(page, 901).locator('.up-status-why')).toHaveText("Emain Macha's hangar is full (2 aircraft)");
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('r');
      expect(await store(page, (s) => s.air.what)).toBeNull();
      await expect(plane(page, 901).getByRole('button', { name: /Rebase/ })).toBeDisabled();
      await expect(plane(page, 901)).toContainText('Rebase unavailable: every other city hangar is full.');
      await shot(page, size.name, 'rebase-capacity');
      // On a Fighter F is Air Superiority, a standing patrol (`asleep`), not a one-turn hold.
      await page.keyboard.press('f');
      expect(await store(page, (s) => s.airHeld[s.views![s.seat].me])).toMatchObject({ planes: [], asleep: [901] });
      // Answering moves the selection on to the next decision after 120 ms: let it settle, then reopen 901.
      await page.waitForTimeout(250);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ airHeld: {} }));
      await openPlane(page, 901);
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('Space');
      expect(await store(page, (s) => s.airHeld[s.views![s.seat].me].planes)).toEqual([901]);
    });

    test('an aircraft strikes over a forest: no line of sight is needed', async ({ page }) => {
      await start(page, { forest: true, planes: [PLANES[0]] });
      const blocked = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat];
        return v.units.filter((u) => u.owner !== v.me && u.military).length;
      });
      expect(blocked).toBeGreaterThan(0);
      // The rival Byzantium AI opens with a Peace offer (it can no longer buy peace), and a decision to respond comes first: answer it through the panel, as a player does.
      await page.keyboard.press('Escape');
      for (let i = 0; i < 8 && (await store(page, (s) => s.air.plane)) === null; i++) {
        if (!await refuseOffer(page)) await page.keyboard.press('Enter');
        await page.waitForTimeout(150);
      }
      const bomber = plane(page, 900);
      await expect(bomber).toContainText(/\d+ targets? within 8 tiles/);
      // Return opened the strike picker with the targets listed; nothing blocks the Bomber's shot.
      await expect(bomber.getByRole('button', { name: /^Strike/ })).toHaveAttribute('aria-expanded', 'true');
      const row = bomber.locator('.air-target').first();
      await expect(row).toContainText(/Destroys it|Drops it to 0 health|−\d+ Walls|−\d+ (city )?health/);
      await shot(page, size.name, 'forest-picker');
      await row.click();
      // The card moves on; the map keeps the strike: a line from the base to a reticle on the target.
      await expect.poll(async () => (await airMarks(page)).lines.map((l) => l.air)).toEqual(['strike']);
      // The order validates (core checks it again, without line of sight, and resolution is covered by the core tests).
      expect(await store(page, (s) => s.errors[s.seat].length)).toBe(0);
    });

    test('an aircraft with a target in reach is in the Return queue: its picker opens on the map, hover shows the forecast, a click orders it', async ({ page }) => {
      const setup = await start(page);
      // The fixture's own units ask first; Return cycles on until it reaches the aircraft, and the call to action names them.
      await expect(page.locator('.seatbar .cta .cta-label')).toHaveText(/units? needs? orders/);
      // The rival Byzantium AI opens with a Peace offer (it can no longer buy peace), and a decision to respond comes first: answer it through the panel, as a player does.
      await page.keyboard.press('Escape');
      for (let i = 0; i < 8 && (await store(page, (s) => s.air.plane)) === null; i++) {
        if (!await refuseOffer(page)) await page.keyboard.press('Enter');
        await page.waitForTimeout(150);
      }
      expect(await store(page, (s) => [s.selection?.kind, s.air.plane, s.air.what])).toEqual(['air', 900, 'strike']);
      // Ending the turn asks about it, by name.
      await page.keyboard.press('Shift+Enter');
      const asking = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
      await expect(asking).toContainText('Bomber in Waypost Seven: 3 targets within 8 tiles, strike or hold');
      await expect(asking).toContainText('Fighter in Waypost Seven: 2 targets within 5 tiles, strike or establish air superiority');
      await shot(page, size.name, 'end-turn-asks');
      await page.keyboard.press('Escape');
      await expect(asking).toBeHidden();
      const bomber = plane(page, 900);
      await expect(bomber).toContainText('3 targets within 8 tiles');
      await expect(bomber.getByRole('button', { name: /^Strike/ })).toHaveClass(/primary/);
      // The targets are ringed on the map and listed with their forecasts.
      await expect.poll(async () => (await page.evaluate(() => (window as unknown as GameWindow).legatumMap.air))?.candidates.length).toBe(3);
      await expect(bomber.locator('.air-target').first()).toContainText(/Destroys it|Drops it to 0 health|−\d+ Walls|−\d+ (city )?health/);
      await shot(page, size.name, 'picker-open');
      // Hovering a ringed target on the map shows the same forecast card a ground unit's shot does.
      // The expanded aircraft card can cover the first candidate at 1440x900; hover a target actually exposed on the canvas.
      const target = await page.evaluate(() => {
        const map = (window as unknown as GameWindow).legatumMap;
        const box = document.querySelector<HTMLCanvasElement>('[data-game-map]')!.getBoundingClientRect();
        return map.air!.candidates.find((h) => {
          const p = map.toScreen(h);
          return document.elementFromPoint(p.x + box.left, p.y + box.top)?.matches('canvas[data-game-map]');
        });
      });
      expect(target).toBeDefined();
      const at = async () => page.evaluate((h) => {
        const p = (window as unknown as GameWindow).legatumMap.toScreen(h), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
      }, target!);
      await expect.poll(async () => {
        const p = await at();
        await page.mouse.move(p.x + 4, p.y + 4); await page.mouse.move(p.x, p.y, { steps: 3 });
        return page.locator('.forecast').first().isVisible();
      }, { intervals: [300, 500, 1000, 1000] }).toBe(true);
      await shot(page, size.name, 'picker-map-forecast', false);
      const p = await at();
      await page.mouse.click(p.x, p.y);
      await expect.poll(() => store(page, (s) => s.orders[s.seat].map((o) => (o.type === 'AirStrike' ? `${o.type}:${o.plane}` : o.type)))).toEqual(['AirStrike:900']);
      expect(await store(page, (s) => s.errors[s.seat].length)).toBe(0);
      // The strike answers the Bomber and the queue moves on by itself to the Fighter in the same hangar, opened as
      // Return opens it (strike picker up). The map keeps the Bomber's order: a strike line and the wing's badge.
      await expect.poll(() => store(page, (s) => [s.selection?.kind, s.air.plane, s.air.what])).toEqual(['air', 901, 'strike']);
      const marks = await airMarks(page);
      expect(marks.lines).toEqual([{ from: setup.fixture.cities.find((c) => c.id === setup.own)!.pos, to: target!, air: 'strike' }]);
      expect(marks.wings[setup.own]).toBe('ranged');
      await shot(page, size.name, 'bomber-struck-moved-on');
      const fighter = plane(page, 901);
      await expect(fighter).toContainText(/2 targets within 5 tiles/);
      await expect(fighter).toContainText('establish air superiority');
      await shot(page, size.name, 'fighter-ready');
      await fighter.getByRole('button', { name: 'Air superiority' }).click();
      await expect(page.getByTestId('air-watch')).toContainText('Fighter · Air superiority');
      await movedOn(page, 901);
      await openPlane(page, 901);
      await expect(fighter).toContainText('Air superiority: covers 5 tiles around Waypost Seven');
      // Nothing left to decide about the air wing: ending the turn no longer names it.
      await page.keyboard.press('Shift+Enter');
      await expect(asking).not.toContainText('strike or');
      await page.keyboard.press('Escape');
      expect(await noSideways(page, '[data-testid="air-wing"]')).toBe(true);
      await shot(page, size.name, 'decided');
    });

    test('a Fighter with only an at-Peace rival in reach keeps Strike as its primary and says why; a held Fighter keeps its answer lit', async ({ page }) => {
      await start(page, { planes: [PLANES[1]] });
      // The card reads the view, so making the rival's team a Peace relation in the stored view is enough for the card (the engine's view is unchanged).
      await page.evaluate(() => {
        const g = (window as unknown as GameWindow).legatum;
        const s = g.getState();
        const view = structuredClone(s.views![s.seat]);
        const enemy = view.players.find((p) => p.id !== view.me)!;
        view.diplomacy = { ...view.diplomacy, legacy: false, relations: [{ a: view.team, b: enemy.team, state: 'Peace' }],
          actions: [{ order: { type: 'DeclareWar', against: enemy.team, breach: false }, effective_turn: view.turn, cost: 0, betrayal: false }] } as unknown as typeof view.diplomacy;
        g.setState({ views: s.views!.map((v, i) => (i === s.seat ? view : v)) });
      });
      await openPlane(page, 901);
      const fighter = plane(page, 901);
      await expect(fighter).toHaveAttribute('data-air-state', 'guard');
      await expect(fighter.getByRole('button', { name: /^Strike/ })).toHaveClass(/primary/);
      // gate-allow: the card still says this; airWing.ts now builds it from parts (peaceWord).
      await expect(fighter).toContainText('within reach: declare War to strike');
      await expect(fighter).not.toContainText('Nothing to strike');
      await shot(page, size.name, 'fighter-peace-target');
      // Under a Peace guarantee nothing in the list can be struck: Air superiority stays filled with it open, as tall as Skip beside it.
      const guarantee = (reason: string | null) => page.evaluate((reason) => {
        const g = (window as unknown as GameWindow).legatum;
        const s = g.getState();
        const view = structuredClone(s.views![s.seat]);
        view.diplomacy!.actions.forEach((a) => { a.blocked_reason = reason; });
        view.diplomacy!.relations.forEach((r) => { r.guarantee_until = reason ? view.turn + 6 : 0; });
        g.setState({ views: s.views!.map((v, i) => (i === s.seat ? view : v)) });
      }, reason);
      await guarantee('Peace is guaranteed');
      // Turn 2, guaranteed for the next six turns.
      await expect(fighter).toContainText("within reach, but at Peace: you can't declare War before turn 8.");
      await shot(page, size.name, 'fighter-peace-guarantee');
      await fighter.getByRole('button', { name: /^Strike/ }).click();
      await expect(fighter.locator('.air-target').first()).toContainText('No War before turn 8');
      await expect(fighter.locator('.act.primary')).toHaveText(/^Air superiority/);
      const heights = await fighter.locator('.act-pair .act').evaluateAll((els) => els.map((el) => el.getBoundingClientRect().height));
      expect(Math.max(...heights) - Math.min(...heights)).toBeLessThan(0.6);
      await shot(page, size.name, 'fighter-peace-guarantee-list');
      await fighter.getByRole('button', { name: /^Strike/ }).click();
      await guarantee(null);
      await fighter.getByRole('button', { name: 'Skip this turn' }).click();
      await movedOn(page, 901);
      await openPlane(page, 901);
      await expect(fighter.getByRole('button', { name: 'Air superiority' })).toHaveAttribute('aria-pressed', 'true');
      await shot(page, size.name, 'fighter-held');
    });

    for (const { name, opts, strikeShows } of [
      { name: 'a Bomber with long rows', strikeShows: true,
        opts: { planes: [{ id: 900, kind: 'Bomber' }], techs: ['Flight', 'AirPower', 'JetEngines'], rivalPlane: 'JetFighter' } },
      { name: 'a damaged Biplane with two upgrades it cannot pay for', strikeShows: size.height > 600,
        opts: { planes: [{ id: 900, kind: 'Biplane' }], techs: ['Flight', 'AirPower'], gold: 0, hp: 50 } },
    ]) test(`opening Strike shows the first target, and the Strike button when both fit: ${name} (#5238)`, async ({ page }) => {
      await start(page, opts);
      await openPlane(page, 900);
      const card = plane(page, 900), strike = card.getByRole('button', { name: /^Strike/ }), rows = card.locator('.air-target');
      if (await rows.count() === 0) await strike.click();
      await expect(rows.first()).toBeVisible();
      await shot(page, size.name, `strike-list-${opts.planes[0]!.kind}`);
      const [body, first, button] = await Promise.all([card.locator('.unit-panel-body'), rows.first(), strike].map(async (l) => (await l.boundingBox())!));
      const shown = (b: typeof body) => b!.y >= body!.y - 1 && b!.y + b!.height <= body!.y + body!.height + 1;
      expect(shown(first!), 'the first target is in view').toBe(true);
      expect(shown(button!), 'the Strike button is in view').toBe(strikeShows);
      if (opts.rivalPlane) await expect(rows.first()).toContainText(/Jet Fighter seen at .+ on turn 2 could intercept if still on guard/);
      else await expect(card.locator('.improve-row, .unit-improve .act-reason').first()).toBeAttached();
    });

    test('a Fighter that strikes says it will not intercept this turn', async ({ page }) => {
      const setup = await start(page, { planes: [PLANES[1]] });
      await openPlane(page, 901);
      const fighter = plane(page, 901);
      await fighter.getByRole('button', { name: /^Strike/ }).click();
      await fighter.locator('.air-target').first().click();
      // The card moves on; the map keeps the strike, and the hangar slot still says what it costs.
      await movedOn(page, 901);
      await expect.poll(async () => (await airMarks(page)).lines.map((l) => l.air)).toEqual(['strike']);
      await openCity(page, setup.own);
      await expect(page.getByTestId('hangar-slot')).toHaveAttribute('aria-label', /Striking this turn, so it will not intercept/);
      await expect(page.getByTestId('air-watch')).toHaveCount(0);
      expect(await store(page, (s) => s.errors[s.seat].length)).toBe(0);
      await shot(page, size.name, 'fighter-strikes');
    });

    test('a finished Fighter announces its job, and the report keeps it', async ({ page }) => {
      await start(page, { enemies: false, planes: [], producing: 'Fighter' });
      await endPlanning(page);
      // A first Fighter has a held introduction before the timed aircraft-ready card.
      const intro = page.getByRole('dialog', { name: 'Introducing the Fighter' });
      await intro.getByRole('button', { name: /^Continue/ }).click();
      const card = page.locator('.moment-card', { hasText: 'Fighter ready' });
      await expect(card).toContainText('Aircraft ready · Waypost Seven', { timeout: 25_000 });
      const guardRole = 'On air superiority duty it intercepts enemy air strikes within 5 tiles of its city';
      const strikeRole = 'Order it to strike enemies within 5 tiles instead';
      await expect(card).toContainText(guardRole);
      await expect(card).toContainText(strikeRole);
      await expect(card.locator('img.moment-wonder-art')).toBeVisible();
      // The title is short ("Fighter ready"); the city rides in the kicker. The body may scroll, but the buttons stay
      // pinned and on screen at every window size (8.9.4 review: the 1000x600 card hid them).
      await expect(card.locator('h2')).toHaveText('Fighter ready');
      const area = (await card.boundingBox())!;
      for (const name of ['Show on map']) {
        const box = (await card.getByRole('button', { name }).boundingBox())!;
        expect(box.y + box.height, `${name} is inside the card`).toBeLessThanOrEqual(area.y + area.height + 0.5);
        expect(box.y + box.height, `${name} is on screen`).toBeLessThanOrEqual(size.height);
      }
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
      await shot(page, size.name, 'ready-card');
      // The new Fighter is a unit in the Return queue: its card offers Air superiority, and answering it lists it on guard.
      await expect(page.getByTestId('air-watch')).toHaveCount(0);
      // The rival Byzantium AI opens with a Peace offer (it can no longer buy peace), and a decision to respond comes first: answer it through the panel, as a player does.
      await page.keyboard.press('Escape');
      for (let i = 0; i < 8 && (await store(page, (s) => s.air.plane)) === null; i++) {
        if (!await refuseOffer(page)) await page.keyboard.press('Enter');
        await page.waitForTimeout(150);
      }
      const fighterId = await store(page, (s) => s.views![s.seat].aircraft?.[0]?.id ?? null);
      expect(fighterId).not.toBeNull();
      expect(await store(page, (s) => s.air.plane)).toBe(fighterId);
      await plane(page, fighterId!).getByRole('button', { name: 'Air superiority' }).click();
      await expect(page.getByTestId('air-watch')).toContainText('Fighter · Air superiority');
      await page.getByRole('button', { name: /^Turn report/ }).click();
      const report = page.getByRole('complementary', { name: 'Turn report' });
      await report.getByRole('button', { name: /Waypost Seven completed Fighter/ }).click();
      await expect(report.getByText(guardRole)).toBeVisible();
      await expect(report.getByText(strikeRole)).toBeVisible();
    });
  });
}

// Rules-25 copy of the user's 8.9.2 turn-207 position. Retired factions and buildings were
// adapted to current kinds; the Fighter and Lucerne, map, units, and diplomacy are retained.
const SAVE = readSaveFile('p892-fighter-t204-1432.current.legatum.gz');
test.describe('the 8.9.2 save', () => {
  for (const size of SIZES) {
    test(`the Fighter in the evidence save states its job at ${size.name}`, async ({ page }) => {
      test.setTimeout(120_000);
      await page.setViewportSize({ width: size.width, height: size.height });
      const text = SAVE;
      await openSave(page, text, { timeout: 60_000 });
      await expect(page.getByTestId('turn-number')).toHaveText('207');
      const planeCity = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].aircraft?.[0]?.city ?? null; });
      expect(planeCity).not.toBeNull();
      await openCity(page, planeCity!);
      await page.getByRole('button', { name: /Fighter, \d+ health/ }).first().click();
      const card = page.locator('[data-plane]').first();
      await expect(card).toHaveAttribute('data-air-state', /^(ready|guard)$/);
      const state = await card.getAttribute('data-air-state');
      if (state === 'guard') {
        // Nothing to strike: it says it is on guard, and ending the turn asks about it like any idle unit.
        await expect(card).toContainText(/on guard over 5 tiles around/);
        await page.keyboard.press('Shift+Enter');
        await expect(page.getByRole('dialog', { name: 'Choose a mission before ending your turn' })).toContainText(/Fighter in Lucerne: needs orders/);
        await page.keyboard.press('Escape');
        await card.getByRole('button', { name: 'Air superiority' }).click();
        await expect(page.getByTestId('air-watch')).toContainText('Fighter · Air superiority');
      } else {
        // Enemies in reach: it asks, in the Return queue and when ending the turn.
        await expect(card).toContainText(/\d+ targets? within 5 tiles/);
        await page.keyboard.press('Shift+Enter');
        await expect(page.getByRole('dialog', { name: 'Choose a mission before ending your turn' })).toContainText(/Fighter in Lucerne: \d+ targets? within 5 tiles, strike or establish air superiority/);
        await page.keyboard.press('Escape');
      }
      await card.scrollIntoViewIfNeeded();
      await shot(page, size.name, 'evidence-save-city');
    });
  }
});

// Rules-25 copy of the user's 8.9.5 position (Athens, a bought Bomber and a Forest between it
// and its target). The old AI memory and retired buildings are omitted; diplomacy is retained.
const SAVE_BOMBER = readSaveFile('p895-athens-bomber-1916.current.legatum.gz');
test.describe('the 8.9.5 Bomber save', () => {
  for (const size of SIZES) {
    test(`the idle Bomber is in the Return queue and can strike past a Forest at ${size.name}`, async ({ page }) => {
      test.setTimeout(180_000);
      await page.setViewportSize({ width: size.width, height: size.height });
      const text = SAVE_BOMBER;
      await openSave(page, text, { timeout: 60_000 });
      // Return reaches the Bomber like any unit that needs orders.
      for (let i = 0; i < 40 && (await store(page, (s) => s.air.plane)) === null; i++) { await page.keyboard.press('Enter'); await page.waitForTimeout(150); }
      const bomberId = await store(page, (s) => s.views![s.seat].aircraft?.find((a) => a.kind === 'Bomber')?.id ?? null);
      expect(bomberId).not.toBeNull();
      expect(await store(page, (s) => s.air.plane)).toBe(bomberId);
      const card = plane(page, bomberId!);
      await expect(card).toBeVisible();
      await expect(card.getByRole('button', { name: 'Skip this turn' })).toBeVisible();
      await expect(card.locator('button[aria-keyshortcuts="Space"]')).toHaveText('Skip this turnSpace');
      await shot(page, size.name, 'evidence-bomber-card');
      // A strike on anything it can see in reach validates with no line-of-sight error, whatever stands between.
      const verdicts = await page.evaluate((id) => {
        const g = (window as unknown as GameWindow).legatum.getState();
        const v = g.views![g.seat];
        const home = v.cities.find((c) => c.id === v.aircraft!.find((a) => a.id === id)!.city)!;
        const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
        const targets = [...v.cities.filter((c) => c.owner !== v.me && c.visible).map((c) => c.pos), ...v.units.filter((u) => u.owner !== v.me && u.military).map((u) => u.pos)]
          .filter((h) => dist(h, home.pos) >= 1 && dist(h, home.pos) <= 5);
        return targets.map((at) => g.client!.validate(v.me, [{ type: 'AirStrike', plane: id, target: at }]).map((e) => e.message));
      }, bomberId!);
      for (const errors of verdicts) expect(errors.filter((m) => /line of sight/i.test(m))).toEqual([]);
    });
  }
});
