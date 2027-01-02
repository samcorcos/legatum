// The advisor's treaty tips walked live (#2131): Peace, an Alliance, the coalition, Gold for a partner, and the wonders a mission asks for.
// Peace and Alliance override nothing: each checked-in save is played from the seat whose AI plan really makes that
// offer, so those walks also prove the plan reaches the card. The coalition walk stages a runaway leader in the on-screen
// view. Each step's ring is on the control it names, and following the ring ends in the queued order.
import { readFileSync } from 'node:fs';
import { openSave, readSaveFile } from '../autosave';
import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import type { DealSuggestion, Order, PlayerView } from '../../src/types';
import { Game, advisor_orders, initSync } from '../../src/wasm-pkg/legatum.js';
import { test, expect } from '../fixtures';
import { active, key, withMissions } from '../missionSave';
import { openRivals } from '../rivalsDrawer';
import { SIZES, expectGameTurn, shot, type GameWindow } from './helpers';

const PLAYERS = 8;
/** Every one-time lesson (the source lists import artwork, which the test runner cannot load). */
const LESSONS = ['welcome', 'report', 'howToWin', 'researchQueue', 'garrisonLock', 'warWeariness', 'barbarianGuns', 'autoExplore', 'tileImprovements',
  'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy',
  'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints',
  'provinceFocus', 'joinProvince', 'tableView', 'foodTrade', 'foodSharing', 'alpinePasses', 'stockpiles', 'works', 'recursiveAiAgain', 'commandBar'];
/** The tips that could come before a treaty's, and the turns that must pass between two tips (ui/advisorTips.ts). */
const OTHER_TIPS = ['mission', 'missionWonder', 'missionRest', 'army', 'war', 'airDefense', 'heal', 'food', 'resource', 'surplus', 'gold', 'buy', 'upgrade',
  'garrison', 'defender', 'siege', 'peace', 'ally', 'aid'];
const TIP_GAP = 4;
interface SaveOptions { later?: number; deals?: boolean; /** The city whose mission asks for a world wonder. */ wonderIn?: number }
/** The save played from `seat`, `later` turns on with no orders from it. The flags are flipped in place, because a parsed and re-written save would round its u64 words. */
function saveFor(name: string, seat: number, { later = 0, deals = false, wonderIn }: SaveOptions) {
  const text = readSaveFile(`${name}.current.legatum.gz`);
  let n = 0;
  // Every player is listed twice, in seat order: in the game and in its setup.
  let out = text.replace(/(is_human\\?":)(?:true|false)/g, (_, key: string) => `${key}${n++ % PLAYERS === seat}`);
  expect(n, 'each player listed twice').toBe(2 * PLAYERS);
  // The saves were made with deals off, which leaves the setting out of their setup.
  if (deals) out = out.replace('\\"setup\\":{', '\\"setup\\":{\\"deals\\":true,');
  if (wonderIn !== undefined) {
    const file = JSON.parse(out) as { game: string };
    out = JSON.stringify({ ...file, game: withMissions(file.game, seat, { [key(7, 1)]: active(wonderIn, 'Alesia', 4, [0, 0]) }, 8) });
  }
  if (!later) return out;
  initSync({ module: readFileSync(fileURLToPath(new URL('../../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  const file = JSON.parse(out) as { game: string; turn: number };
  const game = Game.load(file.game);
  for (let i = 0; i < later; i++) game.end_turn(JSON.stringify({ [seat]: [] }));
  return JSON.stringify({ ...file, game: game.save(), turn: file.turn + later });
}

/** The view and the AI's plan of `seat`, now and on each of the next 8 turns.
 * The advisor remembers its plans from turn to turn, but the browser opens the save with a new one, whose plan can differ.
 * Asking for another seat first starts a new one here too (crates/wasm `ADVISOR`). */
function* turnsAhead(name: string, seat: number) {
  initSync({ module: readFileSync(fileURLToPath(new URL('../../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  const game = Game.load((JSON.parse(saveFor(name, seat, { deals: true })) as { game: string }).game);
  for (let later = 0; later <= 8; later++) {
    if (later) game.end_turn(JSON.stringify({ [seat]: [] }));
    const text = game.view(seat), view = JSON.parse(text) as PlayerView;
    advisor_orders(game.view(view.players.find((p) => p.alive && p.id !== seat)!.id));
    yield { game, later, view, plan: JSON.parse(advisor_orders(text)) as Order[] };
  }
}

/** Positions with a War the AI's plan wants to end, the clearest first. */
const WARS = {
  free: [['p895-athens-bomber-1916', 3], ['sidebar-mid-t117', 2], ['sidebar-mid-t119', 7], ['p892-fighter-t204-1432', 6]],
  priced: [['p892-fighter-t204-1432', 3], ['sidebar-mid-t119', 2], ['sidebar-mid-t119', 7], ['p892-race-panel-t203', 0], ['p892-race-panel-t203', 5]],
} as const;

/** Nothing more urgent than a tip opens the turn: no offer waits for an answer, and none of the seat's cities was hit, so none is about to fall (ui/ask/moments.ts). */
const quiet = (v: PlayerView) => !v.diplomacy.proposals.some((p) => p.to === v.team) && !v.cities.some((c) => c.owner === v.me && c.detail?.attacked_last_turn);

/** The first quiet position where the advisor's Peace tip names an empire that takes Peace as it stands (`free`) or for Gold the seat has (`priced`).
 * An AI change moves who asks and for how much, so the engine is asked, never assumed. */
function peacePosition(price: keyof typeof WARS) {
  const seen: string[] = [];
  for (const [save, seat] of WARS[price]) for (const { game, later, view, plan } of turnsAhead(save, seat)) {
    if (!quiet(view)) { seen.push(`${save} seat ${seat} turn ${view.turn}: not quiet`); continue; }
    // The tip takes the plan's first offer they would sign (ui/advisorTips.ts). One about occupied cities has its own table.
    for (const o of plan) {
      if (o.type === 'ProposeSettlement') break;
      if (o.type !== 'ProposeTreaty' || o.kind !== 'Peace' || view.diplomacy.proposals.some((p) => p.from === o.to || p.to === o.to)) continue;
      const quote = JSON.parse(game.suggest_deal_gold(seat, view.players.find((p) => p.team === o.to)!.id, 'Peace', 0)) as DealSuggestion;
      seen.push(`${save} seat ${seat} turn ${view.turn}: seat ${o.to} ${quote.acceptable ? `asks ${quote.gold} Gold` : 'refuses'}`);
      if (!quote.acceptable || (quote.gold > 0 && !quote.affordable)) continue;
      if (price === 'free' ? quote.gold === 0 : quote.gold > 0) return { save, seat, later, turn: view.turn, to: o.to, gold: quote.gold };
      break;
    }
  }
  throw new Error(`No ${price} Peace to tour. Add another position to WARS.\n${seen.join('\n')}`);
}

/** The first turn the AI's plan sends Gold to an empire at War with `leader`. */
function giftPosition(save: string, seat: number, leader: number) {
  for (const { later, view, plan } of turnsAhead(save, seat)) {
    const gift = plan.find((o) => o.type === 'GiveGold');
    const fights = gift && view.diplomacy.relations.some((r) => r.state === 'War' && ((r.a === gift.to && r.b === leader) || (r.a === leader && r.b === gift.to)));
    if (gift && fights) return { later, turn: view.turn, partner: gift.to, amount: gift.amount };
  }
  throw new Error(`The plan in ${save} sends no Gold to an empire at War with seat ${leader}. Stage another position.`);
}

/** Continue `name` as `seat`, with every lesson learned and every tip but `kind` shown too lately to come up again. */
async function open(page: Page, name: string, seat: number, turn: number, kind: string, { later = 0, deals = false, wonderIn }: SaveOptions = {}) {
  const tips = Object.fromEntries(OTHER_TIPS.filter((k) => k !== kind).map((k) => [k, turn - TIP_GAP]));
  const hints = { enabled: true, seen: LESSONS,
    practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 }, tips };
  await openSave(page, saveFor(name, seat, { later, deals, wonderIn }), { hints, waitLoaded: false });
  await expectGameTurn(page, turn, 90_000);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  // An offer that came this turn opens over the map. Decline it, and the advisor goes on to his own advice.
  const offer = page.getByRole('button', { name: /^Decline/ });
  await expect(offer.or(page.locator('[data-testid="advisor"], [data-testid="advisor-talk"]')).first()).toBeVisible();
  if (await offer.count()) await offer.click();
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

const queued = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []) as Order[]; });
const tipCard = (page: Page, key: string) => page.locator(`[data-testid="advisor"][data-advisor-id="tip:${key}"]`);
/** Every city under attack comes before any tip, one card each: put them off, as a player would. At most one for each of the seat's 8 cities, then the tip must be there. */
async function putOffAlarms(page: Page, card: Locator) {
  const urgent = page.locator('[data-testid="advisor"]').filter({ hasText: 'Answer this first' });
  const seen: (string | null)[] = [];
  while (seen.length < 8) {
    await expect(card.or(urgent).first()).toBeVisible();
    if (await card.count()) return;
    const id = await urgent.getAttribute('data-advisor-id');
    expect(id).toMatch(/^answer:siege:/);
    expect(seen, 'an alarm put off stays away').not.toContain(id);
    seen.push(id);
    await urgent.getByRole('button', { name: 'Not now' }).click();
    await expect(page.locator(`[data-testid="advisor"][data-advisor-id="${id}"]`)).toHaveCount(0);
  }
  await expect(card).toBeVisible();
}

/** The ring's centre is on `target` and nothing covers it there; then press exactly there, as a player following the ring does. */
async function followRing(page: Page, target: Locator) {
  const ring = page.getByTestId('advisor-ring');
  await expect(ring).toBeVisible();
  const centre = async () => { const r = (await ring.boundingBox())!; return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
  await expect.poll(async () => target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); }, await centre()),
    { message: 'the ring is on the control the step names, uncovered' }).toBe(true);
  const { x, y } = await centre();
  await page.mouse.click(x, y);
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
for (const size of SIZES) test.describe(`advisor treaties ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  const picture = (page: Page, name: string) => shot(page, size as unknown as Parameters<typeof shot>[1], name);

  for (const { kind, treaty, position } of [
    { kind: 'peace', treaty: 'Peace', position: () => ({ ...peacePosition('free'), deals: true }) },
    { kind: 'ally', treaty: 'Alliance', position: () => ({ save: 'sidebar-mid-t119', seat: 2, turn: 119, later: 0, to: 5, deals: false }) },
  ] as const) test(`${treaty}: from the tip to the queued offer`, async ({ page }) => {
    test.setTimeout(180_000);
    const { save, seat, turn, later, to, deals } = position();
    await open(page, save, seat, turn, kind, { later, deals });
    const card = tipCard(page, `${kind}:${to}`);
    await putOffAlarms(page, card);
    await expect(card).toBeVisible();
    await expect(card).toContainText(kind === 'peace' ? 'Make Peace with ' : 'Ally with ');
    await picture(page, `${kind}-1-tip`);
    await expect(card).toContainText(treaty === 'Peace' ? 'Make a deal, then click Offer Peace.' : `Make a deal and add ${treaty} if it isn’t already on the table.`);
    await followRing(page, page.locator(`.game .panel.vp [data-rival-team="${to}"]:visible`).first());
    // The card is hidden over Diplomacy, so the button it named must be on screen without scrolling.
    const deal = page.getByTestId('make-deal');
    await expect(deal).toBeInViewport({ ratio: 0.99 });
    await picture(page, `${kind}-2-diplomacy`);
    const b = (await deal.boundingBox())!;
    expect(await deal.evaluate((el, { x, y }) => el.contains(document.elementFromPoint(x, y)), { x: b.x + b.width / 2, y: b.y + b.height / 2 }), 'nothing covers Make a deal').toBe(true);
    await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
    const chip = page.getByTestId(`deal-kind-${treaty}`);
    // At War the table has only Peace; a treaty already in the deal stays there.
    if (treaty !== 'Peace' && await chip.getAttribute('aria-pressed') !== 'true') await chip.click();
    await picture(page, `${kind}-4-deal`);
    // The advisor never sends you to a sure refusal: they take the offer as it stands.
    await expect(page.getByText(/would accept these terms now\./)).toBeVisible();
    const offer = page.getByTestId('deal-propose');
    await expect(offer).toBeEnabled();
    await offer.click();
    await expect.poll(async () => (await queued(page)).some((o) => o.type === 'ProposeTreaty' && o.kind === treaty && o.to === to)).toBe(true);
    // The offer is out, so the tip has nothing left to ask.
    await expect(card).toHaveCount(0);
  });

  test('a Peace they want Gold for: the tip names the price, and What would it take? fills it in', async ({ page }) => {
    test.setTimeout(180_000);
    const { save, seat, later, turn, to, gold } = peacePosition('priced');
    await open(page, save, seat, turn, 'peace', { later, deals: true });
    const card = tipCard(page, `peace:${to}`);
    await putOffAlarms(page, card);
    // The price is read from the tip; the queued offer must pay it.
    const priced = /(?:For|costs) ([\d,]+) Gold/;
    await expect(card).toContainText(priced);
    const price = Number(priced.exec((await card.textContent())!)![1].replace(/,/g, ''));
    expect(price, 'the tip names the engine’s price').toBe(gold);
    await picture(page, 'priced-1-tip');
    await expect(card).toContainText('Make a deal, then click What would it take?');
    await followRing(page, page.locator(`.game .panel.vp [data-rival-team="${to}"]:visible`).first());
    const deal = page.getByTestId('make-deal');
    await expect(deal).toBeInViewport({ ratio: 0.99 });
    await picture(page, 'priced-2-diplomacy');
    await deal.click();
    await page.getByTestId('deal-suggest').click();
    await expect(page.getByText(/would accept these terms now\./)).toBeVisible();
    await picture(page, 'priced-3-deal');
    await page.getByTestId('deal-propose').click();
    await expect.poll(async () => (await queued(page)).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Peace' && o.to === to && o.gold === price)).toBe(true);
  });

  test('the coalition: from the tip to War and an Alliance offer', async ({ page }) => {
    test.setTimeout(180_000);
    await open(page, 'p892-alliance-loop-t20', 3, 20, 'ally');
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
    const c = (await card.boundingBox())!, faces = (await page.locator('.game .leader-ribbon').boundingBox())!;
    expect(c.x + c.width <= faces.x || c.y >= faces.y + faces.height, 'the card leaves the empires it names in view').toBe(true);
    await openRivals(page);
    await expectClearOf(card, page.locator('.game .leader-ribbon'), 'the card leaves the faces in view');
    await expectClearOf(card, page.locator('.game .lr-popover'), 'the card leaves the open race table in view');
    await picture(page, 'coalition-2-race');
    await followRing(page, page.locator('[data-testid="join-coalition"]:visible').first());
    await picture(page, 'coalition-3-confirm');
    const confirm = page.getByRole('button', { name: /^Declare War and offer (an Alliance|Alliances)$/ });
    await confirm.click();
    await expect.poll(async () => {
      const o = await queued(page);
      return o.some((x) => x.type === 'DeclareWar' && x.against === leader) && o.some((x) => x.type === 'ProposeTreaty' && x.kind === 'Alliance' && x.to === enemy);
    }).toBe(true);
    await expect(card).toHaveCount(0);
  });

  test('Gold for a partner at War with the race leader: from the tip to the queued gift', async ({ page }) => {
    test.setTimeout(180_000);
    // Render only: empire 7 leads the race. The partner really is at War with it, and the seat's AI plan really sends the Gold.
    const [save, seat, leader] = ['p892-race-panel-t203', 0, 7] as const;
    const { later, turn, partner, amount } = giftPosition(save, seat, leader);
    await open(page, save, seat, turn, 'aid', { later, deals: true });
    await page.evaluate((leader) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      const v: PlayerView = structuredClone(s.views![s.seat]);
      v.standings = v.standings.map((x) => ({ ...x, vp: x.team === leader ? 5 : 2 }));
      store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    }, leader);
    const card = tipCard(page, 'aid');
    await putOffAlarms(page, card);
    await expect(card).toContainText('Give Gold to ');
    await expect(card).toContainText(`then click Give Gold and send ${amount} Gold.`);
    await picture(page, 'aid-1-tip');
    await followRing(page, page.locator(`.game .panel.vp [data-rival-team="${partner}"]:visible`).first());
    // The card is hidden over Diplomacy, so the button it named must be on screen without scrolling.
    const give = page.getByTestId('give-gold-open');
    await expect(give).toBeInViewport({ ratio: 1 });
    await picture(page, 'aid-2-diplomacy');
    await give.click();
    const gift = page.getByTestId('rival-gift');
    await gift.getByRole('spinbutton').fill(String(amount));
    await picture(page, 'aid-3-gift');
    await gift.getByTestId('give-gold').click();
    await expect.poll(async () => (await queued(page)).some((o) => o.type === 'GiveGold' && o.to === partner && o.amount === amount)).toBe(true);
    await expect(card).toHaveCount(0);
  });

  test('a world wonder: the ring is round the wonders of the city whose mission asks for one', async ({ page }) => {
    test.setTimeout(180_000);
    // The Celts' mission in this city asks for a world wonder.
    const [city, building] = [11, 'GrandCanal'];
    await open(page, 'p892-race-panel-t203', 5, 203, 'none', { wonderIn: city });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="city:${city}"]`);
    await expect(card).toBeVisible();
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
      // Opened afresh, the panel shows the build the step names, below its own head.
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
      await expect(page.getByTestId('advisor-ring')).toBeVisible();
    }
    await page.setViewportSize(full);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
    await expect(card).toContainText('Start the wonder for');
    await picture(page, 'wonder-1-build');
    // The player chooses which wonder: the ring is round the list, and any of them opens its tile on the map.
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    const build = page.locator(`.city-panel .cp-great-works [data-item^="w:${building}:"] button`).first();
    await build.scrollIntoViewIfNeeded();
    await build.click();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().place?.building ?? null)).toBe(building);
    // The instruction wraps beside the buttons: "Click the ringed tile." was cut to "Click the ring".
    expect(await card.locator('.advisor-step').evaluate((el) => el.scrollWidth - el.clientWidth), 'the whole step shows').toBeLessThanOrEqual(1);
    await picture(page, 'wonder-2-tile');
  });
});

test.describe('advisor card 800x600', () => {
  test.use({ viewport: { width: 800, height: 600 } });
  test('a promotion step: the card never covers the picker it rings, though no place clears every panel', async ({ page }) => {
    await open(page, 'p892-race-panel-t203', 5, 203, 'none');
    // The Celts' Arquebusier has a promotion waiting.
    const veteran = 132;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), veteran);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="promotion:${veteran}"]`);
    await expect(card).toContainText('in the promotion picker');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expectClearOf(card, page.getByTestId('advisor-ring'), 'the card leaves the promotion picker in view');
  });
});
