// The advisor's treaty tips walked live (#2131): Peace, an Alliance, the coalition, and a world wonder's placement steps.
// Peace and Alliance override nothing: each checked-in save is played from the seat whose Hard plan really makes that
// offer, so those walks also prove the plan reaches the card. The coalition walk stages a runaway leader in the on-screen
// view. Each step's ring is on the control it names, and following the ring ends in the queued order.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import type { Order, PlayerView } from '../../src/types';
import { Game, initSync } from '../../src/wasm-pkg/legatum.js';
import { test, expect } from '../fixtures';
import { openRivals } from '../rivalsDrawer';
import { SIZES, expectGameTurn, shot, type GameWindow } from './helpers';

const PLAYERS = 8;
/** Every one-time lesson (the source lists import artwork, which the test runner cannot load). */
const LESSONS = ['welcome', 'report', 'howToWin', 'researchQueue', 'garrisonLock', 'barbarianGuns', 'cityAutomation', 'autoExplore', 'tileImprovements',
  'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy',
  'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints'];
/** The tips that could come before a treaty's, and the turns that must pass between two tips (ui/advisorTips.ts). */
const OTHER_TIPS = ['card', 'goal', 'cardRisk', 'cardSave', 'ageNear', 'army', 'war', 'airDefense', 'heal', 'food', 'resource', 'gold', 'buy', 'upgrade',
  'garrison', 'defender', 'siege', 'peace', 'ally', 'aid'];
const TIP_GAP = 4;
const WINDOWS = [...SIZES.map((s) => ({ ...s, phone: false })), { name: '390x664', width: 390, height: 664, phone: true }] as const;

/** The save played from `seat`, `later` turns on with no orders from it. The flags are flipped in place, because a parsed and re-written save would round its u64 words. */
function saveFor(name: string, seat: number, later: number, deals = false) {
  const text = gunzipSync(readFileSync(fileURLToPath(new URL(`../saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8');
  let n = 0;
  // Every player is listed twice, in seat order: in the game and in its setup.
  let out = text.replace(/(is_human\\?":)(?:true|false)/g, (_, key: string) => `${key}${n++ % PLAYERS === seat}`);
  expect(n, 'each player listed twice').toBe(2 * PLAYERS);
  // The saves were made with deals off, which leaves the setting out of their setup.
  if (deals) out = out.replace('\\"setup\\":{', '\\"setup\\":{\\"deals\\":true,');
  if (!later) return out;
  initSync({ module: readFileSync(fileURLToPath(new URL('../../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  const file = JSON.parse(out) as { game: string; turn: number };
  const game = Game.load(file.game);
  for (let i = 0; i < later; i++) game.end_turn(JSON.stringify({ [seat]: [] }));
  return JSON.stringify({ ...file, game: game.save(), turn: file.turn + later });
}

/** Continue `name` as `seat`, with every lesson learned and every tip but `kind` shown too lately to come up again. */
async function open(page: Page, phone: boolean, name: string, seat: number, turn: number, kind: string, later = 0, deals = false) {
  const tips = Object.fromEntries(OTHER_TIPS.filter((k) => k !== kind).map((k) => [k, turn - TIP_GAP]));
  const hints = { enabled: true, seen: LESSONS,
    practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 }, tips };
  await page.addInitScript(({ save, hints }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(hints));
  }, { save: saveFor(name, seat, later, deals), hints });
  await page.goto('/?client=wasm');
  const go = page.getByRole('button', { name: /^Continue/ });
  await (phone ? go.tap() : go.click());
  await expectGameTurn(page, turn, 90_000);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

const queued = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []) as Order[]; });
const tipCard = (page: Page, key: string) => page.locator(`[data-testid="advisor"][data-advisor-id="tip:${key}"]`);

/** The ring's centre is on `target` and nothing covers it there; then press exactly there, as a player following the ring does. */
async function followRing(page: Page, phone: boolean, target: Locator) {
  const ring = page.getByTestId('advisor-ring');
  await expect(ring).toBeVisible();
  const centre = async () => { const r = (await ring.boundingBox())!; return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
  await expect.poll(async () => target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); }, await centre()),
    { message: 'the ring is on the control the step names, uncovered' }).toBe(true);
  const { x, y } = await centre();
  await (phone ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
}

/** The desktop card stands clear of `what`, on screen now. */
async function expectClearOf(card: Locator, what: Locator, message: string) {
  await expect.poll(async () => {
    const c = (await card.boundingBox())!, w = (await what.boundingBox())!;
    return c.x + c.width <= w.x || c.x >= w.x + w.width || c.y + c.height <= w.y || c.y >= w.y + w.height;
  }, { message }).toBe(true);
}

/** How many places the card takes while the map is dragged slowly. */
async function placesDuringPan(page: Page, card: Locator) {
  const { width, height } = page.viewportSize()!;
  const places = new Set<string>();
  await page.mouse.move(width * 0.55, height * 0.55);
  await page.mouse.down();
  for (let i = 1; i <= 40; i++) {
    await page.mouse.move(width * 0.55 - i * 3, height * 0.55 - i * 1.5);
    await page.waitForTimeout(30);
    places.add(JSON.stringify(await card.boundingBox()));
  }
  await page.mouse.up();
  return places.size;
}

test.describe.configure({ mode: 'parallel' });
for (const size of WINDOWS) test.describe(`advisor treaties ${size.name}`, () => {
  const { phone } = size;
  test.use({ viewport: { width: size.width, height: size.height }, ...(phone ? { hasTouch: true, isMobile: true } : {}) });
  const picture = (page: Page, name: string) => shot(page, size as unknown as Parameters<typeof shot>[1], name);

  for (const { kind, treaty, save, seat, turn, later, to } of [
    { kind: 'peace', treaty: 'Peace', save: 'p892-race-panel-t203', seat: 2, turn: 203, later: 0, to: 7 },
    { kind: 'ally', treaty: 'Alliance', save: 'sidebar-mid-t117', seat: 2, turn: 119, later: 2, to: 5 },
  ] as const) test(`${treaty}: from the tip to the queued offer`, async ({ page }) => {
    test.setTimeout(180_000);
    await open(page, phone, save, seat, turn, kind, later);
    const card = tipCard(page, `${kind}:${to}`);
    // A city under attack comes before any tip: put it off, as a player would.
    const urgent = page.locator('[data-testid="advisor"]').filter({ hasText: 'Answer this first' }).getByRole('button', { name: 'Not now' });
    await expect(card.or(urgent).first()).toBeVisible();
    if (await urgent.count()) await (phone ? urgent.tap() : urgent.click());
    await expect(card).toBeVisible();
    await expect(card).toContainText(kind === 'peace' ? 'Make Peace with ' : 'Ally with ');
    await picture(page, `${kind}-1-tip`);
    const step = card.locator('.advisor-step');
    if (phone) {
      // The phone hides the card's title, so its one line names the goal.
      await expect(step).toContainText(new RegExp(`${treaty} with .+: tap the Victory race\\.`));
      await followRing(page, phone, page.locator('.m-race'));
      const row = page.getByTestId('race-page').locator(`.m-vr-row[data-rival-team="${to}"]`);
      await expect(step).toContainText(kind === 'peace' ? ' to make Peace.' : ' to ally.');
      await row.scrollIntoViewIfNeeded();
      await picture(page, `${kind}-2-race`);
      await followRing(page, phone, row);
      await expect(card).toContainText(`Tap Make a deal and pick ${treaty}.`);
      await picture(page, `${kind}-3-empire`);
      await followRing(page, phone, page.getByTestId('empire-page').getByTestId('make-deal'));
      await expect(page.getByTestId('deal-page')).toBeVisible();
    } else {
      await expect(card).toContainText(`Make a deal and pick ${treaty}.`);
      await followRing(page, phone, page.locator(`.game .panel.vp [data-rival-team="${to}"]:visible`).first());
      // The card is hidden over Diplomacy, so the button it named must be on screen without scrolling.
      const deal = page.getByTestId('make-deal');
      await expect(deal).toBeInViewport({ ratio: 1 });
      await picture(page, `${kind}-2-diplomacy`);
      const b = (await deal.boundingBox())!;
      expect(await deal.evaluate((el, { x, y }) => el.contains(document.elementFromPoint(x, y)), { x: b.x + b.width / 2, y: b.y + b.height / 2 }), 'nothing covers Make a deal').toBe(true);
      await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
    }
    const chip = page.getByTestId(`deal-kind-${treaty}`);
    await (phone ? chip.tap() : chip.click());
    await picture(page, `${kind}-4-deal`);
    // The advisor never sends you to a sure refusal: they take the offer as it stands.
    await expect(page.getByText(/would accept these terms now\./)).toBeVisible();
    const offer = page.getByTestId('deal-propose');
    await expect(offer).toBeEnabled();
    await (phone ? offer.tap() : offer.click());
    await expect.poll(async () => (await queued(page)).some((o) => o.type === 'ProposeTreaty' && o.kind === treaty && o.to === to)).toBe(true);
    // The offer is out, so the tip has nothing left to ask.
    await expect(card).toHaveCount(0);
  });

  test('a Peace they want Gold for: the tip names the price, and What would it take? fills it in', async ({ page }) => {
    test.setTimeout(180_000);
    await open(page, phone, 'p892-race-panel-t203', 0, 204, 'peace', 1, true);
    const card = tipCard(page, 'peace:6');
    const urgent = page.locator('[data-testid="advisor"]').filter({ hasText: 'Answer this first' }).getByRole('button', { name: 'Not now' });
    await expect(card.or(urgent).first()).toBeVisible();
    if (await urgent.count()) await (phone ? urgent.tap() : urgent.click());
    await expect(card).toContainText('For 125 Gold, they stop attacking and you can rebuild.');
    await picture(page, 'priced-1-tip');
    if (phone) {
      await followRing(page, phone, page.locator('.m-race'));
      const row = page.getByTestId('race-page').locator('.m-vr-row[data-rival-team="6"]');
      await row.scrollIntoViewIfNeeded();
      await followRing(page, phone, row);
      await expect(card.locator('.advisor-step')).toContainText('Tap Make a deal, pick Peace, then tap What would it take?');
      await picture(page, 'priced-2-empire');
      await followRing(page, phone, page.getByTestId('empire-page').getByTestId('make-deal'));
    } else {
      await expect(card).toContainText('Make a deal, pick Peace, then click What would it take?');
      await followRing(page, phone, page.locator('.game .panel.vp [data-rival-team="6"]:visible').first());
      const deal = page.getByTestId('make-deal');
      await expect(deal).toBeInViewport({ ratio: 1 });
      await deal.click();
    }
    const press = (at: Locator) => (phone ? at.tap() : at.click());
    await press(page.getByTestId('deal-kind-Peace'));
    await press(page.getByTestId('deal-suggest'));
    await expect(page.getByText(/would accept these terms now\./)).toBeVisible();
    await picture(page, 'priced-3-deal');
    // The phone's Offer deal ignores a double tap for 400 ms.
    await page.waitForTimeout(500);
    await press(page.getByTestId('deal-propose'));
    await expect.poll(async () => (await queued(page)).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Peace' && o.to === 6 && (o.gold ?? 0) > 0)).toBe(true);
  });

  test('the coalition: from the tip to War and an Alliance offer', async ({ page }) => {
    test.setTimeout(180_000);
    await open(page, phone, 'p892-alliance-loop-t20', 3, 20, 'ally');
    // Render only, as in coalition-strip.spec.ts: one rival runs away with the race and another is at War with it.
    const [leader, enemy] = [1, 2];
    await page.evaluate(([leader, enemy]) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      const v: PlayerView = structuredClone(s.views![s.seat]);
      v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
      v.diplomacy.met = v.standings.map((x) => x.team).filter((t) => t !== v.team);
      v.diplomacy.relations = v.diplomacy.relations.map((r) => ((r.a === leader && r.b === enemy) || (r.a === enemy && r.b === leader) ? { ...r, state: 'War' as const } : r));
      v.diplomacy.pact = { target: leader!, members: [], strength: 0, target_strength: 900, launch_percent: 100 };
      store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    }, [leader, enemy]);
    const card = tipCard(page, `ally:coalition:${leader}`);
    await expect(card).toBeVisible();
    await expect(card).toContainText('Join the coalition against ');
    await picture(page, 'coalition-1-tip');
    if (!phone) {
      const c = (await card.boundingBox())!, faces = (await page.locator('.game .leader-ribbon').boundingBox())!;
      expect(c.x + c.width <= faces.x || c.y >= faces.y + faces.height, 'the card leaves the empires it names in view').toBe(true);
    }
    if (phone) await followRing(page, phone, page.locator('.m-race'));
    else await openRivals(page);
    if (!phone) {
      await expectClearOf(card, page.locator('.game .leader-ribbon'), 'the card leaves the faces in view');
      await expectClearOf(card, page.locator('.game .lr-popover'), 'the card leaves the open race table in view');
    }
    await picture(page, 'coalition-2-race');
    await followRing(page, phone, page.locator('[data-testid="join-coalition"]:visible, [data-advisor-target="coalition"]:visible').first());
    await picture(page, 'coalition-3-confirm');
    const confirm = page.getByRole('button', { name: /^Declare War and offer (an Alliance|Alliances)$/ });
    await (phone ? confirm.tap() : confirm.click());
    await expect.poll(async () => {
      const o = await queued(page);
      return o.some((x) => x.type === 'DeclareWar' && x.against === leader) && o.some((x) => x.type === 'ProposeTreaty' && x.kind === 'Alliance' && x.to === enemy);
    }).toBe(true);
    await expect(card).toHaveCount(0);
  });

  test('a world wonder: the ring leads from the city to the marked tile and the queued build', async ({ page }) => {
    test.setTimeout(180_000);
    // The Celts' Hard plan builds a Grand Canal here.
    const [city, building] = [11, 'GrandCanal'];
    await open(page, phone, 'p892-race-panel-t203', 5, 203, 'none');
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="city:${city}"]`);
    await expect(card).toBeVisible();
    if (!phone) await expectClearOf(card, page.locator('.game .age-cards'), 'the card leaves the Age cards and their Pay button in view');
    if (!phone) {
      await expectClearOf(card, page.locator('.game .city-panel'), 'the card leaves the city panel in view');
      expect(await placesDuringPan(page, card), 'the card keeps its place while the map pans').toBeLessThanOrEqual(5);
      const full = page.viewportSize()!;
      for (const small of [{ width: 1000, height: 600 }, { width: 960, height: 700 }]) {
        await page.setViewportSize(small);
        await expect.poll(async () => {
          const c = (await card.boundingBox())!;
          return c.x >= 0 && c.x + c.width <= small.width && c.y >= 0 && c.y + c.height <= small.height;
        }, { message: 'a smaller window keeps the whole card in view' }).toBe(true);
        await expectClearOf(card, page.locator('.game .city-panel'), `the card leaves the city panel in view at ${small.width} px`);
        await expectClearOf(card, page.locator('.game .age-cards'), `the card leaves the Age cards in view at ${small.width} px`);
        // Opened afresh, the panel shows the build the step names, below its own head.
        await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
        await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
        await expect(page.getByTestId('advisor-ring')).toBeVisible();
      }
      await page.setViewportSize(full);
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
    }
    await picture(page, 'wonder-1-build');
    const ring = page.getByTestId('advisor-ring');
    /** The ring's centre: it pulses in place, so only its centre stands still. */
    const centre = async () => { const r = await ring.boundingBox(); return r && { x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) }; };
    const placing = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().place?.building ?? null);
    /** Press the ring once it has stopped moving, and say where it was. */
    const press = async () => {
      let at: Awaited<ReturnType<typeof centre>> = null;
      await expect.poll(async () => {
        at = await centre();
        await page.waitForTimeout(200);
        return at && JSON.stringify(at) === JSON.stringify(await centre());
      }, { message: 'the ring stands still' }).toBe(true);
      const { x, y } = at!;
      await (phone ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
      return { x, y };
    };
    // The build may sit behind its card or list first: the ring says what to press each time.
    for (let i = 0; i < 4 && await placing() !== building; i++) {
      const words = await card.innerText();
      const at = await press();
      await expect.poll(async () => await placing() === building || await card.innerText() !== words || JSON.stringify(await centre()) !== JSON.stringify(at),
        { message: 'the press moved the walk on' }).toBe(true);
    }
    expect(await placing()).toBe(building);
    await expect(card).toContainText(phone ? 'Tap the marked tile.' : 'Click the marked tile.');
    await picture(page, 'wonder-2-tile');
    await press();
    if (phone) {
      await expect(page.getByTestId('aim-confirm')).toBeEnabled();
      await picture(page, 'wonder-3-confirm');
      await followRing(page, phone, page.getByTestId('aim-confirm'));
    }
    await expect.poll(async () => JSON.stringify((await queued(page)).filter((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city))).toContain(building);
  });
});

test.describe('advisor card 800x600', () => {
  test.use({ viewport: { width: 800, height: 600 } });
  test('a promotion step: the card never covers the picker it rings, though no place clears every panel', async ({ page }) => {
    await open(page, false, 'p892-race-panel-t203', 5, 203, 'none');
    // The Celts' Arquebusier has a promotion waiting.
    const veteran = 132;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), veteran);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="promotion:${veteran}"]`);
    await expect(card).toContainText('in the promotion picker');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expectClearOf(card, page.getByTestId('advisor-ring'), 'the card leaves the promotion picker in view');
  });
});
