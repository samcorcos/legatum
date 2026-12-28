// The last placeholder drawings on the map, replaced with painted art (legatum-ui, 2026-11-01: "no line drawings of objects on
// the map"): barbarians are painted raiders at normal zoom and class roundels at far zoom, a city's air wing wears the unit
// icon, and Walls under construction show their painted footings. At the user's laptop window and a desktop one.
import { test, expect } from './fixtures';
import { seedGame } from './autosave';
import { endPlanning } from './turnActions';
import { wallsFixture } from '../src/test/wallsFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { coreFixture } from '../src/test/coreFixture';
import { fromOffset, hexToPixel } from '../src/hex';
import { HEX_SIZE } from '../src/map/grid';
import { spawnUnit, refreshVision } from '../src/test/fixtureEngine';
import { SIZES, loadFixture, shot, type GameWindow } from './tour/helpers';
import type { Page } from '@playwright/test';
import type { Hex, UnitKind } from '../src/types';

interface UnitAnimStats {
  sheetsLoaded: number;
  decodedBytes: number;
  loadedSheets: string[];
  drawnCycles: { idle: number; move: number; attack: number };
  drawnBySlug?: Record<string, { idle: number; move: number; attack: number }>;
  contactFrameDrawn: boolean;
  contactFrameSlugs?: string[];
}

type MapWindow = GameWindow & {
  legatumMap: { camera: { x: number; y: number; zoom: number }; redraw(): void; centerOn?(hex: Hex, zoom?: number): void };
  __legatumUnitAnimStats?: () => UnitAnimStats;
};

/** Every kind a barbarian camp fields (crates/core/src/rules/barbarians.rs), around the own city at (3, 5). */
const RAIDERS: [UnitKind, number, number][] = [['Spearman', 5, 4], ['Pikeman', 5, 5], ['Musketman', 5, 6], ['Archer', 6, 4], ['Crossbowman', 6, 5], ['Scout', 6, 6]];

async function open(page: Page, opts: { raiders?: boolean; planes?: boolean; walls?: number } = {}) {
  const setup = wallsFixture(), f = setup.fixture;
  const own = f.cities.find((c) => c.id === setup.own)!;
  if (opts.walls !== undefined) {
    own.buildings = [];
    own.producing = { kind: 'Building', building: 'Walls' } as typeof own.producing;
    own.prod = opts.walls; own.productionQueue = [];
  }
  if (opts.raiders) {
    for (const [kind, col, row] of RAIDERS) spawnUnit(f, 255, kind, fromOffset(col, row), false);
    spawnUnit(f, 0, 'Scout', fromOffset(4, 5), false);
    refreshVision(f);
  }
  let game = coreFixture(f);
  if (opts.planes) {
    // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text (as air-wing.spec.ts does).
    game = game.replace(/"next_unit_id":\d+/, '"next_unit_id":902')
      .replace(/^\{/, `{"aircraft":${JSON.stringify([{ id: 900, kind: 'Bomber', city: setup.own, hp: 100 }, { id: 901, kind: 'Fighter', city: setup.own, hp: 100 }])},`);
  }
  await loadFixture(page, game, 2);
  return { setup, own };
}

async function frame(page: Page, at: { q: number; r: number }, zoom: number) {
  const p = hexToPixel(at, HEX_SIZE);
  await page.evaluate(({ x, y, zoom }) => {
    const w = window as unknown as MapWindow;
    w.legatum.getState().select(null);
    Object.assign(w.legatumMap.camera, { x, y, zoom });
    w.legatumMap.redraw();
  }, { x: p.x, y: p.y, zoom });
  await page.mouse.move(2, 2);
}

for (const size of SIZES) test.describe(`painted map pieces ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('barbarians are painted raiders, class roundels zoomed out', async ({ page }) => {
    test.setTimeout(120_000);
    await open(page, { raiders: true });
    const seen = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.units.filter((u) => u.owner === 255).map((u) => u.kind).sort();
    });
    expect(seen).toEqual(RAIDERS.map(([k]) => k).sort());
    await frame(page, fromOffset(5, 5), 2.2);
    await shot(page, size, 'barbarians-near');
    await frame(page, fromOffset(5, 5), 0.5);
    await shot(page, size, 'barbarians-far');
  });

  test('a city air wing wears the unit icon', async ({ page }) => {
    test.setTimeout(120_000);
    const { own } = await open(page, { planes: true });
    await frame(page, own.pos, 2.2);
    await shot(page, size, 'air-wing-badge');
  });

  // Walls under construction show the era's footings for the whole build (Sam, 2026-11-22: the later stages looked finished).
  for (const stored of [10, 75] as const) test(`walls footings at ${stored}%`, async ({ page }) => {
    test.setTimeout(120_000);
    const { own } = await open(page, { walls: stored });
    await frame(page, own.pos, 2.6);
    await shot(page, size, `walls-footings-${stored}`);
  });
});

test('animated unit sprites: painterly idle, off/reduced-motion fallbacks, live move/attack playback, and ranged Keshig/Field Cannon', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  const openScene = async (
    fixture: ReturnType<typeof coreFixture>,
    query: string,
    reducedMotion: 'no-preference' | 'reduce',
    expectedMinSheets: number,
  ) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion });
    const page = await context.newPage();
    await page.emulateMedia({ reducedMotion });
    await page.route('https://cinematics.playlegatum.com/**', (route) => route.abort('failed'));
    await seedGame(page, fixture, { turn: 15, names: ['Sam'] });
    await page.goto(`${serverURL}/?client=wasm${query}`);
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText(/\d+/);
    if (expectedMinSheets > 0) {
      await page.waitForFunction(
        (min) => ((window as unknown as MapWindow).__legatumUnitAnimStats?.().sheetsLoaded ?? 0) >= min,
        expectedMinSheets,
        { timeout: 10_000 },
      );
    } else {
      await page.waitForTimeout(250);
    }
    return { context, page };
  };
  const readStats = (page: Page) => page.evaluate(async () => {
    await new Promise<void>((resolve) => {
      let n = 0;
      const tick = () => (++n >= 20 ? resolve() : requestAnimationFrame(tick));
      requestAnimationFrame(tick);
    });
    return (window as unknown as MapWindow).__legatumUnitAnimStats?.() ?? {
      sheetsLoaded: 0, decodedBytes: 0, loadedSheets: [], drawnCycles: { idle: 0, move: 0, attack: 0 }, contactFrameDrawn: false,
    };
  });

  const makeSpearman = (stageOrders: boolean) => {
    const { fixture: s } = siegeFixture();
    const c = s.cities[0]?.pos ?? { q: 6, r: 6 };
    const mover = spawnUnit(s, 0, 'Spearman', { q: c.q, r: c.r + 2 }, false);
    const attacker = spawnUnit(s, 0, 'Spearman', { q: c.q + 1, r: c.r }, false);
    spawnUnit(s, 1, 'Spearman', { q: c.q + 1, r: c.r - 1 }, false);
    if (stageOrders) {
      mover.goto = { q: c.q, r: c.r + 3 };
      attacker.goto = { q: c.q + 1, r: c.r - 1 };
    }
    refreshVision(s);
    return coreFixture(s);
  };

  // Explicit opt-out (?sprites=off) and prefers-reduced-motion load zero animated sheets.
  for (const [query, reducedMotion] of [['&sprites=off', 'no-preference'], ['&sprites=painterly&spritesIdle=1', 'reduce']] as const) {
    const { context, page } = await openScene(makeSpearman(false), query, reducedMotion, 0);
    try {
      const stats = await readStats(page);
      expect(stats.sheetsLoaded).toBe(0);
      expect(stats.decodedBytes).toBe(0);
      expect(stats.drawnCycles).toEqual({ idle: 0, move: 0, attack: 0 });
    } finally { await context.close(); }
  }

  // Default painterly mode draws idle sheets.
  {
    const { context, page } = await openScene(makeSpearman(false), '', 'no-preference', 1);
    try {
      const stats = await readStats(page);
      expect(stats.sheetsLoaded).toBeGreaterThanOrEqual(1);
      expect(stats.drawnCycles.idle).toBeGreaterThan(0);
    } finally { await context.close(); }
  }

  // Live move + attack playback with idle off loads move/attack sheets (never idle) and draws the contact frame.
  {
    const { context, page } = await openScene(makeSpearman(true), '&sprites=painterly&spritesIdle=0', 'no-preference', 0);
    try {
      expect((await readStats(page)).sheetsLoaded).toBe(0);
      await endPlanning(page);
      await page.waitForFunction(() => {
        const st = (window as unknown as MapWindow).__legatumUnitAnimStats?.();
        return !!st
          && st.loadedSheets.includes('painterly|spearman-move-sheet.webp')
          && st.loadedSheets.includes('painterly|spearman-attack-sheet.webp')
          && st.drawnCycles.move > 0
          && st.drawnCycles.attack > 0
          && st.contactFrameDrawn;
      }, null, { timeout: 10_000 });
      const stats = await readStats(page);
      expect(stats.loadedSheets).not.toContain('painterly|spearman-idle-sheet.webp');
      expect(stats.contactFrameDrawn).toBe(true);
    } finally { await context.close(); }
  }

  // Ranged attacks + moves for both Keshig and Field Cannon load attack/move sheets, draw attacks, and reach contact frames.
  {
    const { fixture: s } = siegeFixture();
    s.players[0].faction = 'Mongols';
    const c = s.cities[0]?.pos ?? { q: 6, r: 6 };
    const kShooter = spawnUnit(s, 0, 'Cataphract', { q: c.q + 1, r: c.r }, false);
    const kMover = spawnUnit(s, 0, 'Cataphract', { q: c.q, r: c.r + 1 }, false);
    const fcShooter = spawnUnit(s, 0, 'FieldCannon', { q: c.q - 1, r: c.r + 1 }, false);
    const fcMover = spawnUnit(s, 0, 'FieldCannon', { q: c.q + 1, r: c.r + 1 }, false);
    const targetEast = { q: c.q + 3, r: c.r };
    const targetSouth = { q: c.q - 1, r: c.r + 3 };
    spawnUnit(s, 1, 'Spearman', targetEast, false);
    spawnUnit(s, 1, 'Spearman', targetSouth, false);
    kMover.goto = { q: c.q, r: c.r + 2 };
    fcMover.goto = { q: c.q + 2, r: c.r + 1 };
    refreshVision(s);
    const { context, page } = await openScene(coreFixture(s), '&sprites=painterly&spritesIdle=0', 'no-preference', 0);
    try {
      await page.evaluate(({ kId, fcId, tEast, tSouth, focusHex }) => {
        const w = window as unknown as MapWindow;
        w.legatumMap?.centerOn?.(focusHex);
        w.legatum.getState().editOrders((o) => [
          ...o,
          { type: 'RangedAttack', unit: kId, target: tEast },
          { type: 'RangedAttack', unit: fcId, target: tSouth },
        ]);
      }, { kId: kShooter.id, fcId: fcShooter.id, tEast: targetEast, tSouth: targetSouth, focusHex: c });
      await endPlanning(page);
      await page.waitForFunction(() => {
        const st = (window as unknown as MapWindow).__legatumUnitAnimStats?.();
        return !!st
          && st.loadedSheets.includes('painterly|keshig-move-sheet.webp')
          && st.loadedSheets.includes('painterly|keshig-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|field-cannon-move-sheet.webp')
          && st.loadedSheets.includes('painterly|field-cannon-attack-sheet.webp')
          && (st.drawnBySlug?.['keshig']?.move ?? 0) > 0
          && (st.drawnBySlug?.['keshig']?.attack ?? 0) > 0
          && (st.drawnBySlug?.['field-cannon']?.move ?? 0) > 0
          && (st.drawnBySlug?.['field-cannon']?.attack ?? 0) > 0
          && (st.contactFrameSlugs?.includes('keshig') ?? false)
          && (st.contactFrameSlugs?.includes('field-cannon') ?? false);
      }, null, { timeout: 15_000 });
      const stats = await readStats(page);
      expect(stats.loadedSheets).toContain('painterly|keshig-move-sheet.webp');
      expect(stats.loadedSheets).toContain('painterly|keshig-attack-sheet.webp');
      expect(stats.loadedSheets).toContain('painterly|field-cannon-move-sheet.webp');
      expect(stats.loadedSheets).toContain('painterly|field-cannon-attack-sheet.webp');
      expect(stats.drawnBySlug?.['keshig']?.move ?? 0).toBeGreaterThan(0);
      expect(stats.drawnBySlug?.['keshig']?.attack ?? 0).toBeGreaterThan(0);
      expect(stats.drawnBySlug?.['field-cannon']?.move ?? 0).toBeGreaterThan(0);
      expect(stats.drawnBySlug?.['field-cannon']?.attack ?? 0).toBeGreaterThan(0);
      expect(stats.contactFrameSlugs).toContain('keshig');
      expect(stats.contactFrameSlugs).toContain('field-cannon');
    } finally { await context.close(); }
  }

  // Melee-only Keshig charge completes playback without loading or drawing its ranged-only bow sheet.
  {
    const { fixture: s } = siegeFixture();
    s.players[0].faction = 'Mongols';
    const c = s.cities[0]?.pos ?? { q: 6, r: 6 };
    const kMelee = spawnUnit(s, 0, 'Cataphract', { q: c.q + 1, r: c.r }, false);
    spawnUnit(s, 1, 'Spearman', { q: c.q + 2, r: c.r }, false);
    kMelee.goto = { q: c.q + 2, r: c.r };
    refreshVision(s);
    const { context, page } = await openScene(coreFixture(s), '&sprites=painterly&spritesIdle=0', 'no-preference', 0);
    try {
      const turnBefore = await page.evaluate((focusHex) => {
        const w = window as unknown as MapWindow;
        w.legatumMap?.centerOn?.(focusHex);
        const g = w.legatum.getState();
        return g.views![g.seat].turn;
      }, c);
      await endPlanning(page);
      await page.waitForFunction(({ unitId, prevTurn }) => {
        const g = (window as unknown as MapWindow).legatum.getState();
        const turn = g.views?.[g.seat]?.turn ?? prevTurn;
        const anim = g.anim;
        const plan = anim?.plan;
        if (turn <= prevTurn || !anim || anim.hold || !plan) return false;
        const hasCharge = plan.clashes.some((cl) => cl.attacker === unitId);
        if (!hasCharge) return false;
        const elapsed = (anim.offset ?? 0) + Math.max(0, (performance.now() - anim.start) * Math.max(0.25, anim.rate ?? 1));
        return elapsed >= plan.total;
      }, { unitId: kMelee.id, prevTurn: turnBefore }, { timeout: 15_000 });
      const stats = await readStats(page);
      expect(stats.loadedSheets).not.toContain('painterly|keshig-attack-sheet.webp');
      expect(stats.drawnBySlug?.['keshig']?.attack ?? 0).toBe(0);
      expect(stats.contactFrameSlugs ?? []).not.toContain('keshig');
    } finally { await context.close(); }
  }
});
