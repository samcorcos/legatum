// Situational advisor tips (ui/advisorTips.ts, PR 162): Spend your Gold, Buy the Iron tile (both steps, then placement),
// Found a city near the Iron, Build up your army, the early-war forecast and the one-time Barbarian guns card. A tip with a ring is dismissed by Not now; one without, by Got it.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { SIZES, shot, type GameWindow } from './helpers';
import type { PlayerView } from '../../src/types';
import { stockRow } from '../../src/test/stockFixture';
import { setMapSeed } from '../mapSeed';

const KNOWN = { enabled: true, seen: ['welcome', 'report', 'howToWin'], practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 } };

async function start(page: Page, known = KNOWN) {
  await page.addInitScript((k) => { if (!sessionStorage.getItem('seeded')) { localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(k)); sessionStorage.setItem('seeded', '1'); } }, known);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  const stage = page.locator('dialog[data-testid="faction-stage"][open]');
  await stage.locator('[role=option][data-faction="Athens"]').click();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Edit the seat's view in place (turn, Gold, stockpiles...) the way advisorTips.test.ts does. */
async function edit(page: Page, kind: 'gold' | 'buy' | 'found' | 'army') {
  return page.evaluate(({ kind, iron }) => {
    const g = (window as unknown as GameWindow).legatum;
    const s = g.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    v.turn = 30;
    v.economy = { ...v.economy, gold: kind === 'gold' ? 400 : 120 };
    v.stockpiles = [];
    const city = v.cities.find((c) => c.owner === v.me)!;
    const rival = v.players.find((p) => p.id !== v.me && p.team !== v.team)!;
    const w = v.width;
    const at = (i: number) => { const r = Math.floor(i / w), q = i % w; return { q: q - Math.floor(r / 2), r }; };
    const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
    if (kind === 'buy' || kind === 'found') {
      const buy = city.detail?.buyable_tiles ?? [];
      let idx = -1;
      if (kind === 'buy' && buy[0]) idx = v.tiles.findIndex((_, i) => { const p = at(i); return p.q === buy[0].tile.q && p.r === buy[0].tile.r; });
      if (idx < 0) idx = v.tiles.findIndex((t, i) => t.explored && t.owner === null && dist(at(i), city.pos) === 4);
      v.tiles[idx] = { ...v.tiles[idx], resource: 'Iron' };
      v.stockpiles = [iron];
      if (kind === 'found') city.detail = { ...city.detail!, buyable_tiles: [] };
    }
    if (kind === 'army') {
      v.diplomacy.met = [rival.team]; // The strength of an empire you have not met is unknown.
      v.players = v.players.map((p) => p.id === v.me ? { ...p, army: 12 } : p.id === rival.id ? { ...p, army: 40 } : p);
      const near = v.tiles.findIndex((_, i) => dist(at(i), city.pos) === 5);
      v.cities.push({ ...city, id: 7001, owner: rival.id, name: 'Sardis', pos: at(near), detail: null });
    }
    g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    s.select(null);
    return { city: city.id, name: city.name };
  // gate-allow: the staged row's hint; the app shows the core's own
  }, { kind, iron: stockRow('Iron', 0, { hint: 'Bring an Iron deposit inside your borders.', revealed_by: 'Mining' }) });
}

const park = (page: Page, h: number) => page.mouse.move(5, h / 2);

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`advisor tips ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('spend your Gold, then Not now', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    await edit(page, 'gold');
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:gold"]');
    await expect(card).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '01-gold-tip');
    await card.getByRole('button', { name: 'Not now' }).hover();
    await shot(page, size, '02-gold-tip-hover-not-now');
    await card.getByRole('button', { name: 'Not now' }).click();
    await expect(card).toHaveCount(0);
    await park(page, size.height);
    await shot(page, size, '03-gold-tip-dismissed');
  });

  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true });
    test('a tip steps aside for the card of a tapped tile', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '2d'));
      await start(page);
      await edit(page, 'gold');
      const tip = page.locator('[data-testid="advisor"][data-advisor-id="tip:gold"]'), card = page.locator('.map-touch-card');
      await expect(tip).toBeVisible();
      await tip.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
      const first = (await tip.boundingBox())!;
      // Explored tiles in the open, in both halves of the window: the card opens at the top for one and at the bottom for the other.
      const spots = await page.evaluate(() => {
        const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat]!, canvas = document.querySelector('canvas.map-canvas')!, map = canvas.getBoundingClientRect();
        const open = v.tiles.flatMap((t, i) => {
          const r = Math.floor(i / v.width), h = { q: i % v.width - (r - (r & 1)) / 2, r }, p = w.legatumMap.toScreen(h), x = map.left + p.x, y = map.top + p.y;
          const taken = [...v.units, ...v.cities].some((o) => o.pos.q === h.q && o.pos.r === h.r);
          return t.explored && !taken && document.elementFromPoint(x, y) === canvas ? [{ x, y }] : [];
        });
        return [open.find((p) => p.y < innerHeight / 2 - 20), open.find((p) => p.y > innerHeight / 2 + 20)];
      });
      let hidden = 0;
      for (const [i, at] of spots.entries()) {
        expect(at).toBeTruthy();
        await page.touchscreen.tap(at!.x, at!.y);
        await expect(card).toBeVisible();
        await shot(page, size, `04-gold-tip-tapped-tile-${i ? 'low' : 'high'}`);
        if (await tip.isVisible()) {
          const a = (await tip.boundingBox())!, b = (await card.boundingBox())!;
          expect(a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y, JSON.stringify([a, b])).toBe(false);
        } else hidden++;
        await page.keyboard.press('Escape');
        await expect(card).toHaveCount(0);
        // It comes back where it was.
        await expect(tip).toBeVisible();
        expect(await tip.boundingBox()).toEqual(first);
      }
      // The small window has no room for both.
      if (size.width === 1000) expect(hidden).toBeGreaterThan(0);
    });
  });

  test('only important tips: he waits, smaller, and still speaks up', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const card = page.getByTestId('advisor'), figure = page.getByTestId('advisor-figure');
    await expect(card).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '20-fewer-before');
    await card.getByRole('button', { name: 'Only important tips' }).click();
    await expect(card).toHaveCount(0);
    await park(page, size.height);
    await expect.poll(async () => (await figure.boundingBox())?.width).toBeLessThan(100);
    await shot(page, size, '21-fewer-waiting');
    await figure.hover();
    await shot(page, size, '22-fewer-hover');
    await edit(page, 'gold');
    await expect(card).toHaveAttribute('data-advisor-id', 'tip:gold');
    await park(page, size.height);
    await shot(page, size, '23-fewer-speaks');
    await card.getByRole('button', { name: 'Show all tips' }).click();
    await card.getByRole('button', { name: 'Not now' }).click();
    await expect(card).not.toHaveAttribute('data-advisor-id', /^tip:/);
  });

  test('buy the Iron tile: both steps and placement', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const { city } = await edit(page, 'buy');
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:resource:Iron"]');
    await expect(card).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '04-buy-tile-step1-city');
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), city);
    await expect(page.locator('.city-panel')).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '05-buy-tile-step2-button');
    const btn = page.locator('.city-panel button', { hasText: /^Buy a tile/ }).first();
    await btn.click();
    // Placement keeps the tip, on its last step: the ring is on the Iron tile itself.
    await expect(card).toBeVisible();
    await expect(card).toContainText('the Iron tile');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '06-buy-tile-placement');
  });

  test('found a city near the Iron', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    await edit(page, 'found');
    await expect(page.locator('[data-testid="advisor"][data-advisor-id="tip:resource:Iron"]')).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '07-found-city-iron');
  });

  test('build up your army', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    await edit(page, 'army');
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:army"]');
    await expect(card).toBeVisible();
    await expect(card.getByRole('button', { name: 'Got it' })).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '08-army-tip');
  });

  test('early war: an empire declares War on you, with the forecast and one defence', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const name = await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState();
      const v: PlayerView = structuredClone(s.views![s.seat]);
      v.turn = 20;
      const city = v.cities.find((c) => c.owner === v.me)!;
      const rival = v.players.find((p) => p.id !== v.me && p.team !== v.team)!;
      const relation = { ...v.diplomacy.relations[0], a: v.team, b: rival.team, state: 'War' as const, declarers: [rival.team], effective_turn: 19 };
      v.diplomacy.relations = [relation, ...v.diplomacy.relations.slice(1).filter((r) => ![r.a, r.b].includes(rival.team) || ![r.a, r.b].includes(v.team))];
      const w = v.width;
      const at = (i: number) => { const r = Math.floor(i / w), q = i % w; return { q: q - Math.floor(r / 2), r }; };
      const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
      const mineUnit = v.units.find((u) => u.owner === v.me && u.military)!;
      // Two Spearmen and an Archer four or five tiles out, westmost first, so they stay clear of the sidebar.
      const spots = v.tiles.map((_, i) => at(i)).filter((p, i) => v.tiles[i].explored && dist(p, city.pos) >= 4 && dist(p, city.pos) <= 5)
        .sort((a, b) => (a.q + a.r / 2) - (b.q + b.r / 2));
      (['Spearman', 'Spearman', 'Archer'] as const).forEach((kind, i) => v.units.push({ ...mineUnit, id: 90_000 + i, owner: rival.id, kind, pos: spots[i] ?? spots[0], goto: null, path: undefined }));
      // A garrison and a Settler in the city: clicks on it select them before the city opens.
      v.units = v.units.filter((u) => !(u.owner === v.me && u.pos.q === city.pos.q && u.pos.r === city.pos.r));
      v.units.push({ ...mineUnit, id: 90_010, kind: 'Spearman', pos: city.pos, goto: null, path: undefined },
        { ...mineUnit, id: 90_011, kind: 'Settler', military: false, pos: city.pos, goto: null, path: undefined });
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)),
        report: { turn: 19, hash: 'tour', lines: s.views!.map(() => []), events: s.views!.map((_, i) => (i === s.seat ? [{ type: 'WarDeclared' as const, relation }] : [])) } });
      s.select(null);
      return city.name;
    });
    const card = page.locator('[data-testid="advisor"][data-advisor-id^="tip:war:declared:"]');
    // He steps forward to say it, and leaves the keys to the game. His everyday card follows.
    const audience = page.getByTestId('advisor-talk');
    await expect(audience).toContainText(`If they all attack, ${name}`);
    await expect(page.locator('.advisor-figure.audience')).toBeVisible();
    await expect(audience.getByRole('combobox')).not.toBeFocused();
    await park(page, size.height);
    await page.waitForTimeout(900);
    await shot(page, size, '10-war-audience');
    await page.keyboard.press('Escape');
    await expect(audience).toBeHidden();
    await expect(card).toBeVisible();
    // He has just said why: the card only has the step.
    await expect(card).not.toContainText(`${name} holds`);
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await park(page, size.height);
    await shot(page, size, '11-early-war');
    // Step 2, by real clicks on the ring: the first selects the garrison, whose unit card's Open city link the step
    // then rings; clicking it opens the city.
    const clickRing = async () => {
      const box = (await page.getByTestId('advisor-ring').boundingBox())!;
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    };
    const cityTile = (await page.getByTestId('advisor-ring').boundingBox())!;
    await clickRing();
    await expect(card).toContainText('Click Open city.');
    // The ring sits on the unit card's Open city link (the next click on the ring opens the city).
    await expect.poll(async () => {
      const [ring, link] = await Promise.all([page.getByTestId('advisor-ring').boundingBox(), page.locator('[data-testid="unit-open-city"] button').boundingBox()]);
      return !!ring && !!link && ring.x <= link.x + 1 && ring.y <= link.y + 1 && ring.x + ring.width >= link.x + link.width - 1 && ring.y + ring.height >= link.y + link.height - 1;
    }).toBe(true);
    // The card keeps clear of the selected tile (the city and the unit just clicked; the ring sat on it in step 1).
    await park(page, size.height);
    await expect.poll(async () => {
      const b = (await card.boundingBox())!;
      return cityTile.x + cityTile.width <= b.x || cityTile.x >= b.x + b.width || cityTile.y + cityTile.height <= b.y || cityTile.y >= b.y + b.height;
    }).toBe(true);
    await shot(page, size, '11b-early-war-cycle');
    await clickRing();
    await expect(card).toContainText('Step 2 of 2');
    await expect(card).toContainText(/Build /);
    await park(page, size.height);
    await shot(page, size, '12-early-war-build');
    // The ringed Build is accepted as the city's production order.
    await clickRing();
    await expect.poll(() => page.evaluate((cityName) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const city = s.views![s.seat].cities.find((c) => c.name === cityName)!;
      return (s.orders[s.seat] ?? []).some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id);
    }, name)).toBe(true);
  });

  test('how to win: the target, the hold, the last turn and what scores before missions open', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page, { ...KNOWN, seen: ['welcome', 'report'] });
    await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState();
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? { ...x, turn: 3 } : x)) });
      s.select(null);
    });
    const card = page.locator('[data-testid="advisor"][data-advisor-id="howToWin"]');
    await expect(card).toBeVisible();
    await expect(card).toContainText('Fight a rival and get 10 victory points (VP). Once you have done both, keep the VP for 10 turns to win.');
    await expect(card).toContainText('Rival capitals score VP now. Missions open in the Classical Age.');
    const ring = page.getByTestId('advisor-ring');
    const missions = page.getByTestId('sidebar-missions');
    await expect(ring).toBeVisible();
    await expect(missions).toBeVisible();
    const outline = (await ring.boundingBox())!, target = (await missions.boundingBox())!;
    expect(outline.x).toBeLessThanOrEqual(target.x);
    expect(outline.y).toBeLessThanOrEqual(target.y);
    expect(outline.x + outline.width).toBeGreaterThanOrEqual(target.x + target.width);
    expect(outline.y + outline.height).toBeGreaterThanOrEqual(target.y + target.height);
    await park(page, size.height);
    await shot(page, size, '09-how-to-win');
    await card.getByRole('button', { name: 'Got it' }).click();
    await expect(card).toHaveCount(0);
  });

  test('barbarian guns fire over hills: once, near a camp after half the empires know Indirect Fire', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const camp = await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState();
      const v: PlayerView = structuredClone(s.views![s.seat]);
      v.turn = 150;
      const unit = v.units.find((u) => u.owner === v.me && u.military)!;
      const w = v.width;
      const at = (i: number) => { const r = Math.floor(i / w), q = i % w; return { q: q - Math.floor(r / 2), r }; };
      const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
      // West of the unit, so the camp stays on the map beside the sidebar at 1000x600.
      const west = (p: { q: number; r: number }) => p.q + p.r / 2 < unit.pos.q + unit.pos.r / 2 - 2;
      const pos = at(v.tiles.findIndex((t, i) => t.explored && t.owner === null && dist(at(i), unit.pos) >= 3 && dist(at(i), unit.pos) <= 5 && west(at(i))));
      v.barbarian_camps = [{ pos, visible: true }];
      // The Industry tree displays the Steel technology as Indirect Fire.
      v.research.catalog = v.research.catalog.map((t) => (t.tech === 'Steel' ? { ...t, known_by: v.players.length } : t));
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
      s.select(null);
      return pos;
    });
    const card = page.locator('[data-testid="advisor"][data-advisor-id="barbarianGuns"]');
    await expect(card).toBeVisible();
    await expect(card).toContainText('Half the empires know Indirect Fire, so barbarian guns now fire over hills and forests.');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    expect(camp).toBeTruthy();
    await park(page, size.height);
    await shot(page, size, '10-barbarian-guns');
    // Got it is the filled button here: under the mouse, Show me stays the outlined one.
    const showMe = card.getByTestId('advisor-show'), fill = () => showMe.evaluate((el) => getComputedStyle(el).backgroundColor), outlined = await fill();
    await showMe.hover();
    await page.waitForTimeout(400);
    expect(await fill()).toBe(outlined);
    await card.getByRole('button', { name: 'Got it' }).click();
    await expect(card).toHaveCount(0);
  });
});
