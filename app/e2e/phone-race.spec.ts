// The phone shell's Victory race, Score ledger, Quick deals and an empire's page (docs/design/phone-native/02-spec.md,
// section 11; issue 2083). The race pill opens a full-screen page, never the desktop sheet: a ranked row per team with
// VP pips and its number, unmet rivals folded into one "?" row, a three-way control for the ledger (one empire per
// screen, swiped) and Quick deals. A rival's row opens its page: figures, what it would agree to with a price from your
// side, Declare War last below a rule, Make a deal in the dock. Nothing scrolls sideways; one filled action at most.
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openSave, readSaveFile, seedGame } from './autosave';
import { setMapSeed } from './mapSeed';
import { connectForTrade } from '../src/test/fixtureEngine';
import { coreFixture } from '../src/test/coreFixture';
import { diplomacyState } from '../src/test/diplomacyFixture';
import type { PeaceProposal } from '../src/types';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const SHOTS = process.env.LEGATUM_SHOTS;
const save = () => readSaveFile('p892-race-panel-t203.current.legatum.gz');
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });

/** Every lesson the advisor knows, seen: `except` stays to be taught. */
const LESSONS = ['welcome', 'report', 'howToWin', 'researchQueue', 'garrisonLock', 'warWeariness', 'barbarianGuns', 'cityAutomation', 'autoExplore', 'tileImprovements',
  'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy',
  'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints',
  'provinceSeat', 'tableView', 'foodTrade', 'foodSharing', 'alpinePasses'];

async function openLate(page: Page, hints: { except: string } | null = null) {
  await openSave(page, save(), { phone: true, waitTurn: 203, hints: hints ? { enabled: true, seen: LESSONS.filter((l) => l !== hints.except) } : false });
  await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

const STAGED = 12;
/** A small two-empire game with deals on (the reviewer's staging): you have 120 Gold, Switzerland 300. */
function staged(edit: (s: ReturnType<typeof diplomacyState>) => void = () => {}) {
  const s = diplomacyState(STAGED, { met: true });
  s.setup.deals = true;
  connectForTrade(s);
  s.players[0].gold = 120;
  s.players[1].gold = 300;
  edit(s);
  return coreFixture(s);
}

async function openStaged(page: Page, game: string) {
  await seedGame(page, game, { turn: STAGED });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => turn(page), { timeout: 90_000 }).toBe(STAGED);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** At War with everyone since turn 8 (Switzerland declared). */
const atWar = (s: ReturnType<typeof diplomacyState>) => {
  const d = s.diplomacy!;
  d.relations = d.relations.map((r) => ({ ...r, state: 'War' as const, war_id: 1, declarers: [1], effective_turn: STAGED - 4, guarantee_until: 0, version: 1 }));
  d.next_war_id = 2;
};

/** The advisor's ring sits on `target`: its centre inside the target, and the target is what a tap there hits. */
async function ringedOn(page: Page, target: Locator) {
  const ring = page.getByTestId('advisor-ring');
  await expect(ring).toBeVisible();
  await expect.poll(async () => {
    const r = (await ring.boundingBox())!, t = (await target.boundingBox())!;
    const x = r.x + r.width / 2, y = r.y + r.height / 2;
    return x >= t.x - 1 && x <= t.x + t.width + 1 && y >= t.y - 1 && y <= t.y + t.height + 1;
  }, { message: 'the ring centres on the target' }).toBe(true);
  const box = (await target.boundingBox())!;
  const hit = await target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); },
    { x: box.x + box.width / 2, y: box.y + box.height / 2 });
  expect(hit, 'nothing covers the ringed control').toBe(true);
}

/** Inside the row (never cut by it): a relation badge, a button. */
async function inside(child: Locator, parent: Locator) {
  const c = (await child.boundingBox())!, p = (await parent.boundingBox())!;
  expect(c.x + c.width, 'right edge inside').toBeLessThanOrEqual(p.x + p.width + 0.5);
  expect(c.x, 'left edge inside').toBeGreaterThanOrEqual(p.x - 0.5);
}

/** Tap a control only once it is the thing under its own centre (nothing covers it). */
async function tapTop(page: Page, target: Locator) {
  await target.scrollIntoViewIfNeeded();
  const box = (await target.boundingBox())!;
  const x = box.x + box.width / 2, y = box.y + box.height / 2;
  const hit = await target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); }, { x, y });
  expect(hit, 'nothing covers the control').toBe(true);
  await page.touchscreen.tap(x, y);
}

/** Ink-filled controls that act. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();
/** Nothing on the page is wider than the screen. */
const sideways = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-rpage, .m-vr-body')].some((el) => el.scrollWidth > el.clientWidth + 1)
  || document.documentElement.scrollWidth > innerWidth + 1);
/** Nothing readable under 12 px. */
const tiny = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-rpage *')].filter((el) => {
  if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim())) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && parseFloat(getComputedStyle(el).fontSize) < 12;
}).map((el) => el.textContent));
const shot = async (page: Page, name: string) => {
  if (!SHOTS) return;
  // A page or sheet still sliding in would be pictured half faded.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getComputedTiming().endTime === Infinity));
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
};

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Victory race at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('the race pill opens the race page; the ledger swipes; Quick deals prices; a rival row opens its page and back returns', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'race');
    // The phone page, never the desktop sheet or diplomacy dialog.
    await expect(page.locator('.game .panel.vp')).toHaveCount(0);
    await expect(page.getByTestId('diplomacy-takeover')).toHaveCount(0);
    const rows = race.locator('.m-vr-team');
    expect(await rows.count()).toBeGreaterThanOrEqual(3);
    await expect(race.locator('.m-vr-team.mine')).toHaveCount(1);
    // Every row carries its VP as a number and (unless holding) as pips.
    for (let i = 0; i < await rows.count(); i++) await expect(rows.nth(i).locator('.m-vr-vp')).toHaveText(/^\d+$/);
    // A relation badge wraps under a long name rather than being cut ("Switzerland · AI 2" at 320 px).
    for (const row of await race.locator('.m-vr-row:has(.m-vr-rel)').all()) await inside(row.locator('.m-vr-rel'), row);
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `race-${size.width}`);

    // Score ledger: yours first, then a swipe to the next empire.
    await tapTop(page, page.getByTestId('race-tab-ledger'));
    const head = page.getByTestId('ledger-head');
    await expect(head).toContainText('You');
    expect(await page.locator('[data-testid^="ledger-line-"]').count()).toBeGreaterThanOrEqual(2);
    expect(await sideways(page)).toBe(false);
    await shot(page, `ledger-${size.width}`);
    // Eight portraits stand on one row at every size (this save has met all but one empire: meet it for the picture).
    const met = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), before = s.views!;
      s.set({ views: before.map((v) => ({ ...v, diplomacy: { ...v.diplomacy, met: v.standings.map((t) => t.team) } })) });
      return before.map((v) => v.diplomacy.met);
    });
    await expect(race.locator('.m-vr-strip button')).toHaveCount(8);
    await shot(page, `ledger8-${size.width}`);
    const picks = await race.locator('.m-vr-strip button').evaluateAll((bs) => bs.map((b) => { const r = b.getBoundingClientRect(); return { mid: Math.round(r.top + r.height / 2), left: r.left, right: r.right }; }));
    expect(new Set(picks.map((p) => p.mid)).size, 'one row').toBe(1);
    expect(Math.min(...picks.map((p) => p.left))).toBeGreaterThanOrEqual(0);
    expect(Math.max(...picks.map((p) => p.right))).toBeLessThanOrEqual(size.width);
    await page.evaluate((met) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ views: s.views!.map((v, i) => ({ ...v, diplomacy: { ...v.diplomacy, met: met[i] } })) }); }, met);
    const ledger = page.getByTestId('race-ledger');
    const box = (await ledger.boundingBox())!;
    await page.mouse.move(box.x + box.width - 20, box.y + 60);
    await page.mouse.down();
    await page.mouse.move(box.x + 20, box.y + 66, { steps: 6 });
    await page.mouse.up();
    await expect(head).not.toContainText('You');
    await shot(page, `ledger2-${size.width}`);

    // This save predates deals: no Quick deals (the turn-1 game has them).
    await expect(page.getByTestId('race-tab-deals')).toHaveCount(0);

    // A rival's row opens its page over the race.
    await tapTop(page, page.getByTestId('race-tab-race'));
    // An ally: its page has Give Gold, leaving the Alliance, and Declare War on your ally last.
    const rival = race.locator('button.m-vr-row[data-rival-team]:has(.m-vr-rel.alliance)').first();
    const team = await rival.getAttribute('data-rival-team');
    await tapTop(page, rival);
    const empire = page.getByTestId('empire-page');
    await expect(empire).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().diplomacyTeam)).toBe(Number(team));
    await expect(empire.locator('h1')).not.toBeEmpty();
    await expect(empire.locator('.m-ep-figs li')).not.toHaveCount(0);
    await expect(page.getByTestId('make-deal')).toBeVisible();
    if (await page.getByTestId('make-deal').isDisabled()) await expect(page.getByTestId('make-deal-why')).toBeVisible();
    // Declare War is last on the page, below a rule; nothing comes after it but where the empire is.
    const war = page.getByTestId('empire-war');
    await expect(war).toBeVisible();
    expect(await war.evaluate((el) => el.nextElementSibling?.getAttribute('data-testid'))).toBe('empire-where');
    await expect(page.getByTestId('empire-ending')).toContainText('Leave the Alliance');
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `empire-${size.width}`);
    await expect(page.getByTestId('empire-bar')).toBeHidden();
    await empire.locator('.m-vr-body').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    // Where the page scrolls far enough to take the title under Back, the bar beside it has the name.
    if (size.width === 320) {
      await expect(page.getByTestId('empire-bar')).toBeVisible();
      // It takes the taps on it, never what it hides.
      expect(await page.evaluate(() => !!document.elementFromPoint(160, 30)?.closest('[data-testid="empire-bar"]'))).toBe(true);
    }
    await shot(page, `empire-end-${size.width}`);

    // Give Gold opens in place with its forecast; queued, it is a line with its own Cancel.
    // (This save predates deals, so an ally cannot be given Gold here: the dock says why Make a deal is off instead.)
    const give = page.getByTestId('give-gold-open');
    if (await give.count()) {
      await tapTop(page, give);
      await expect(page.getByTestId('gift-forecast')).toContainText('You keep');
      await shot(page, `gift-${size.width}`);
      await tapTop(page, page.getByTestId('give-gold'));
      await expect(page.getByTestId('gift-queued')).toBeVisible();
      await tapTop(page, page.getByTestId('gift-queued').getByRole('button', { name: 'Cancel' }));
      await expect(page.getByTestId('gift-queued')).toHaveCount(0);
    }

    // Back returns to the race; the race's back returns to the map.
    await tapTop(page, page.getByTestId('empire-back'));
    await expect(empire).toHaveCount(0);
    await expect(race).toBeVisible();
    await tapTop(page, race.locator('.m-vr-back'));
    await expect(race).toHaveCount(0);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
  });

  test('an enemy at War: its page offers Peace; the deal table is a phone page with the live answer above Offer deal', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await tapTop(page, race.locator('button.m-vr-row[data-rival-team]:has(.m-vr-rel.war)').first());
    const empire = page.getByTestId('empire-page');
    await expect(empire).toBeVisible();
    await expect(page.getByTestId('empire-war')).toHaveCount(0);
    // Peace is under "would agree to" with its price, or folded into "Would refuse"; Make a deal opens on it either way.
    if (!(await page.getByTestId('empire-deal-Peace').isVisible())) await tapTop(page, page.getByTestId('empire-refuse-fold'));
    await tapTop(page, page.getByTestId('empire-deal-Peace'));
    const deal = page.getByTestId('deal-page');
    await expect(deal).toBeVisible();
    // The phone page, never the desktop plate.
    await expect(page.locator('dialog.peace-talks')).toHaveCount(0);
    await expect(deal.getByTestId('deal-kind-Peace')).toHaveAttribute('aria-pressed', 'true');
    await expect(deal.getByTestId('deal-propose')).toBeVisible();
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `deal-${size.width}`);
    await tapTop(page, deal.locator('.m-vr-back'));
    await expect(deal).toHaveCount(0);
    await expect(empire).toBeVisible();
  });

  test('on turn 1 every rival is unmet: one folded "?" row, no faces, no empire pages', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    await expect(page.getByTestId('race-unmet-fold')).toBeVisible();
    await expect(page.getByTestId('race-unmet-fold').locator('.m-vr-unknown')).toBeVisible();
    await expect(race.locator('[data-rival-team]')).toHaveCount(0);
    // Only your own face is shown.
    await expect(race.locator('.m-vr-race img.m-vr-portrait')).toHaveCount(1);
    expect(await sideways(page)).toBe(false);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `race-t1-${size.width}`);
    await tapTop(page, page.getByTestId('race-tab-ledger'));
    await expect(page.getByTestId('ledger-unmet')).toBeVisible();
    await expect(page.locator('[data-testid^="ledger-pick-"]')).toHaveCount(0);
    await shot(page, `ledger-t1-${size.width}`);
    // Quick deals: nobody met, nobody to deal with.
    await tapTop(page, page.getByTestId('race-tab-deals'));
    await expect(page.getByTestId('race-deals')).toBeVisible();
    await expect(page.locator('[data-testid^="deal-row-"]')).toHaveCount(0);
    await shot(page, `deals-t1-${size.width}`);
  });
  // Two empires of one people are told apart by their players' names.
  test('a 40-character empire name keeps to two lines, below the top of the screen', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    const team = await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const enemy = v.diplomacy.relations.find((r) => r.state === 'War' && (r.a === v.team || r.b === v.team))!;
      const team = enemy.a === v.team ? enemy.b : enemy.a;
      const rival = v.players.find((p) => p.team === team)!, twin = v.players.find((p) => p.team !== team && p.id !== v.me)!;
      rival.name = 'The Grand Commander of the Northern Seas';
      twin.faction = rival.faction;
      st.setState({ views });
      return team;
    });
    await tapTop(page, page.locator('.m-race'));
    await tapTop(page, page.getByTestId('race-page').locator(`button.m-vr-row[data-rival-team="${team}"]`));
    const title = page.getByTestId('empire-page').locator('.m-ep-title h1');
    await expect(title).toContainText('Grand Commander');
    const box = (await title.boundingBox())!, line = await title.evaluate((el) => parseFloat(getComputedStyle(el).lineHeight));
    expect(box.y, 'the title starts on the screen').toBeGreaterThanOrEqual(0);
    expect(box.height, 'the title is at most two lines').toBeLessThanOrEqual(line * 2 + 1);
    await shot(page, `long-name-${size.width}`);
  });

  test('deals on: badges and dock buttons fit, refusals fold, Give Gold is the filled action while open, the deal table says why', async ({ page }) => {
    test.setTimeout(240_000);
    await openStaged(page, staged());
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    for (const row of await race.locator('.m-vr-row:has(.m-vr-rel)').all()) await inside(row.locator('.m-vr-rel'), row);
    await tapTop(page, page.getByTestId('race-tab-deals'));
    await expect(page.getByTestId('race-deals')).toBeVisible();
    expect(await sideways(page)).toBe(false);
    await shot(page, `deals-on-${size.width}`);
    await tapTop(page, page.getByTestId('race-tab-race'));
    await tapTop(page, race.locator('button.m-vr-row[data-rival-team]').first());
    const empire = page.getByTestId('empire-page');
    await expect(empire).toBeVisible();
    await page.waitForTimeout(1500);
    // "would agree to" lists only what they would agree to; refusals fold into one line.
    for (const row of await empire.locator('[data-testid="empire-agree"] .m-row').all()) await expect(row).not.toHaveClass(/m-ep-no/);
    if (await page.getByTestId('empire-refuse-fold').count()) await expect(page.getByTestId('empire-refuse-fold')).toContainText(/^Would refuse: /);
    await expect(empire.getByText('under Empires')).toHaveCount(0);
    await shot(page, `empire-deals-${size.width}`);
    // The back control stays in view however far the page scrolls.
    await empire.locator('.m-vr-body').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await tapTop(page, page.getByTestId('empire-back'));
    await expect(empire).toHaveCount(0);
    await tapTop(page, race.locator('button.m-vr-row[data-rival-team]').first());
    // Give Gold open: its Give button is the one filled action; Make a deal steps back.
    const open = page.getByTestId('give-gold-open');
    expect((await open.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await tapTop(page, open);
    await expect(page.getByTestId('give-gold')).toHaveClass(/\bpri\b/);
    await expect(page.getByTestId('make-deal')).not.toHaveClass(/\bpri\b/);
    expect(await filled(page)).toBe(1);
    await expect(page.getByTestId('gift-forecast')).toContainText('You keep 70 Gold. Switzerland will have 350 Gold.');
    await shot(page, `gift-open-${size.width}`);
    await tapTop(page, open);
    // The deal table: no Peace chip at Peace; no dock button is cut, whatever the labels.
    await tapTop(page, page.getByTestId('make-deal'));
    const deal = page.getByTestId('deal-page');
    await expect(deal).toBeVisible();
    await expect(deal.getByRole('button', { name: 'Close the deal' })).toBeVisible();
    await expect(deal.getByTestId('deal-kind-Peace')).toHaveCount(0);
    await tapTop(page, deal.getByTestId('deal-kind-Alliance'));
    await page.waitForTimeout(2000);
    const uncut = () => deal.locator('.m-vr-dock-row .m-btn').evaluateAll((bs) => bs.every((b) => b.scrollWidth <= b.clientWidth + 1 && b.getBoundingClientRect().right <= innerWidth));
    expect(await uncut()).toBe(true);
    // Their price above your free Gold: said in red, and What would it take? isn't shown.
    if (await deal.locator('[data-verdict="short"]').count()) {
      await expect(deal.locator('[data-verdict="short"]')).toContainText(/want [\d,]+ Gold from you; you have 120\./);
      await expect(deal.getByTestId('deal-suggest')).toHaveCount(0);
      await expect(deal.getByTestId('deal-propose')).not.toHaveClass(/\bpri\b/);
    }
    if (await deal.getByTestId('deal-propose').isDisabled()) await expect(deal.locator('[data-verdict="yes"]')).toHaveCount(0);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `deal-alliance-${size.width}`);
    await tapTop(page, deal.getByTestId('deal-you-give-add-gold'));
    expect(await uncut()).toBe(true);
    await shot(page, `deal-gold-${size.width}`);
    await tapTop(page, deal.getByTestId('deal-they-give-add-food'));
    await expect(deal.getByTestId('deal-they-give')).toContainText('Food a turn, 30 turns');
    expect(await sideways(page)).toBe(false);
    await shot(page, `deal-food-${size.width}`);
    await tapTop(page, deal.locator('.m-vr-back'));
    // Declare War: the plate says where you stand.
    await tapTop(page, page.getByTestId('empire-declare-war'));
    const plate = page.getByTestId('war-plate');
    await expect(plate.locator('.m-war-kicker')).toHaveText(/^At Peace since turn \d+$/);
    expect(await uncut().catch(() => true)).toBe(true);
    await shot(page, `war-plate-${size.width}`);
    await tapTop(page, page.getByTestId('war-keep'));
    await expect(plate).toHaveCount(0);
  });

  test('What would it take? tapped twice fills in their price and queues nothing; Offer deal then has focus and queues it', async ({ page }) => {
    test.setTimeout(160_000);
    await openStaged(page, staged());
    await page.evaluate(() => { const { client } = (window as unknown as GameWindow).legatum.getState();
      Object.assign(client!, { suggestDealGold: () => ({ acceptable: true, gold: 60, affordable: true }) }); });
    await tapTop(page, page.locator('.m-race'));
    await tapTop(page, page.getByTestId('race-page').locator('button.m-vr-row[data-rival-team]').first());
    await tapTop(page, page.getByTestId('make-deal'));
    const deal = page.getByTestId('deal-page'), offer = deal.getByTestId('deal-propose');
    const offers = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => o.type === 'ProposeTreaty').length; });
    await tapTop(page, deal.getByTestId('deal-kind-OpenBorders'));
    // One row, and tapped twice in the same place.
    const b = (await deal.getByTestId('deal-suggest').boundingBox())!, o = (await offer.boundingBox())!;
    expect(o.y).toBe(b.y);
    await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    await page.waitForTimeout(150);
    await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    await expect(deal.locator('[data-verdict="yes"]')).toBeVisible();
    await expect(offer).toBeFocused();
    expect(await offers()).toBe(0);
    // A held Return doesn't offer it either.
    await tapTop(page, deal.locator('.m-dl-remove'));
    await deal.getByTestId('deal-suggest').focus();
    await page.keyboard.down('Enter');
    await expect(offer).toBeFocused();
    await page.waitForTimeout(500);
    await page.keyboard.down('Enter');
    expect(await offers()).toBe(0);
    await page.keyboard.up('Enter');
    await expect(deal).toBeVisible();
    await shot(page, `deal-taken-${size.width}`);
    // More than they ask: a quiet Use their price sits on Offer deal's row, both on one line, and takes the Gold back down.
    await tapTop(page, deal.getByLabel('10 more'));
    const theirs = deal.getByTestId('deal-use-price');
    const t = (await theirs.boundingBox())!, f = (await offer.boundingBox())!;
    expect(t.y).toBe(f.y);
    expect(t.height).toBe(f.height);
    expect(t.x).toBeGreaterThanOrEqual(0);
    expect(f.x + f.width).toBeLessThanOrEqual(size.width);
    expect(await theirs.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await shot(page, `deal-use-price-${size.width}`);
    await tapTop(page, theirs);
    await expect(theirs).toHaveCount(0);
    await expect(deal.getByTestId('deal-amount')).toHaveText('60');
    expect(await offers()).toBe(0);
    await page.waitForTimeout(450);
    await tapTop(page, offer);
    await expect(deal).toHaveCount(0);
    expect(await offers()).toBe(1);
  });

  test('an incoming offer: the sheet wraps, with Decline, Counter-offer and Accept; answered quietly, its row becomes the queued answer with Cancel', async ({ page }) => {
    test.setTimeout(200_000);
    await openStaged(page, staged((s) => {
      s.diplomacy!.next_proposal_id = 2;
      s.diplomacy!.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'OpenBorders', created_turn: STAGED, respond_by: STAGED + 1, relation_version: 0 }];
    }));
    await tapTop(page, page.locator('.m-race'));
    await tapTop(page, page.getByTestId('race-page').locator('button.m-vr-row[data-rival-team]').first());
    const empire = page.getByTestId('empire-page');
    await expect(page.getByTestId('empire-offer')).toBeVisible();
    // The offer on the page says what to do; nothing names a desktop place, and the dock adds no second reason.
    await expect(empire.getByText('under Empires')).toHaveCount(0);
    await expect(page.getByTestId('make-deal-why')).toHaveCount(0);
    expect(await filled(page)).toBe(1);
    await tapTop(page, page.getByTestId('empire-answer'));
    const sheet = page.getByTestId('offer-sheet');
    await expect(sheet).toBeVisible();
    expect(await sheet.locator('.m-offer-when').first().evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await expect(sheet.locator('.m-offer-foot button')).toHaveText(['Decline', 'Counter-offer', 'Accept']);
    for (const b of await sheet.locator('.m-offer-foot button').all()) expect(await b.evaluate((el) => el.scrollWidth <= el.clientWidth + 1 && el.getBoundingClientRect().height < 60)).toBe(true);
    await shot(page, `offer-${size.width}`);
    // Counter-offer: the deal page on their terms, nothing to send until a term changes, and back to the sheet.
    await tapTop(page, page.getByTestId('offer-counter'));
    const deal = page.getByTestId('deal-page');
    await expect(deal.getByTestId('deal-theirs')).toHaveText('The Swiss offer: Open Borders.');
    await expect(page.getByTestId('deal-propose')).toBeDisabled();
    await shot(page, `counter-start-${size.width}`);
    await tapTop(page, page.getByTestId('deal-they-give-add-gold'));
    await expect(page.getByTestId('deal-propose')).toBeEnabled();
    expect(await sideways(page)).toBe(false);
    // They refuse: the way back is the one filled button, and it returns to their offer untouched.
    await expect(deal.locator('.m-btn.pri:not(:disabled)')).toHaveText(['Back to their offer']);
    await shot(page, `counter-${size.width}`);
    await tapTop(page, page.getByTestId('deal-back-to-offer'));
    await expect(sheet.getByTestId('offer-counter-note')).toHaveText('Sending a counter-offer ends their offer.');
    await tapTop(page, page.getByTestId('offer-counter'));
    await tapTop(page, page.getByTestId('deal-they-give-add-gold'));
    await tapTop(page, page.getByTestId('deal-propose'));
    await expect(deal).toHaveCount(0);
    await expect(page.getByTestId('empire-queued-offer')).toContainText('Open Borders counter-offer: sent when you end the turn');
    await expect(page.getByTestId('empire-offer')).toHaveCount(0);
    await shot(page, `counter-queued-${size.width}`);
    await tapTop(page, page.getByTestId('empire-queued-offer').getByRole('button', { name: 'Cancel' }));
    await tapTop(page, page.getByTestId('empire-answer'));
    await tapTop(page, page.getByTestId('offer-accept'));
    await expect(sheet).toHaveCount(0);
    const line = page.getByTestId('empire-answered');
    await expect(line).toContainText('Accept Open Borders: when you end the turn');
    await expect(page.getByRole('button', { name: 'Undo' })).toHaveCount(0);
    await shot(page, `offer-accepted-${size.width}`);
    await tapTop(page, line.getByRole('button', { name: 'Cancel' }));
    await expect(page.getByTestId('empire-offer')).toBeVisible();
  });

  test('peace talks open once as the war-and-peace plate, never the desktop plate; Decide later leaves the offer on the page', async ({ page }) => {
    test.setTimeout(200_000);
    await openStaged(page, staged((s) => {
      atWar(s);
      s.diplomacy!.next_proposal_id = 2;
      const offer: PeaceProposal = { id: 1, from: 1, to: 0, proposer: 1, kind: 'Peace', created_turn: STAGED, respond_by: STAGED + 1, relation_version: 1, gold: -40, consents: [1] };
      s.diplomacy!.proposals = [offer];
    }));
    const plate = page.getByTestId('peace-plate');
    await expect(plate).toBeVisible({ timeout: 20_000 });
    await expect(page.locator('dialog.peace-talks')).toHaveCount(0);
    await expect(plate.locator('h1')).toHaveText(/Peace/);
    await expect(plate.locator('.m-war-kicker')).toHaveText(`At War since turn ${STAGED - 4}`);
    expect(await sideways(page)).toBe(false);
    // One filled answer on the plate, which covers the map's controls under it.
    await expect(plate.locator('.m-btn.pri:not(:disabled)')).toHaveCount(1);
    expect(await page.evaluate(() => !!document.elementFromPoint(innerWidth / 2, innerHeight / 2)?.closest('[data-testid="peace-plate"]'))).toBe(true);
    await shot(page, `peace-talks-${size.width}`);
    // Counter-offer keeps what the Peace means in view, and back returns to the plate.
    await tapTop(page, page.getByTestId('peace-counter'));
    await expect(page.getByTestId('deal-peace-scope')).toBeAttached();
    await expect(page.getByRole('group', { name: 'Agreement' })).toHaveCount(0);
    await shot(page, `peace-counter-start-${size.width}`);
    await page.getByRole('button', { name: 'Back to their offer' }).first().tap();
    await expect(plate).toBeVisible();
    // Decide later: the plate goes; its offer waits on the empire's page.
    await tapTop(page, page.getByTestId('plate-later'));
    await expect(plate).toHaveCount(0);
    await tapTop(page, page.locator('.m-race'));
    await tapTop(page, page.getByTestId('race-page').locator('button.m-vr-row[data-rival-team]').first());
    await expect(page.getByTestId('empire-offer')).toContainText('offers Peace');
    // Their offer is the page's one filled action: Make a deal is quiet, and the dock adds no second reason.
    await expect(page.getByTestId('make-deal')).not.toHaveClass(/pri/);
    await expect(page.getByTestId('make-deal-why')).toHaveCount(0);
  });

  test('at War the deal table gives the reason once and the Peace terms in two lines', async ({ page }) => {
    test.setTimeout(160_000);
    await openStaged(page, staged(atWar));
    await tapTop(page, page.locator('.m-race'));
    await tapTop(page, page.getByTestId('race-page').locator('button.m-vr-row[data-rival-team]').first());
    await tapTop(page, page.getByTestId('make-deal'));
    const deal = page.getByTestId('deal-page');
    await expect(deal).toBeVisible();
    await expect(deal.getByTestId('deal-kind-Peace')).toHaveAttribute('aria-pressed', 'true');
    await expect(deal.getByTestId('deal-kinds-why')).toHaveText('At War: make Peace first.');
    await expect(deal.getByTestId('deal-peace-scope')).toHaveText(/^Ends only your war with the Swiss\./);
    expect(await sideways(page)).toBe(false);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `deal-at-war-${size.width}`);
  });

  test('the advisor teaches Diplomacy live: the ring on the race pill, then on the empire\'s row, nothing covering either', async ({ page }) => {
    test.setTimeout(200_000);
    await openLate(page, { except: 'diplomacy' });
    const card = page.getByTestId('advisor');
    // Earlier cards (a city under attack, a tip) step aside first.
    for (let i = 0; i < 4 && !(await card.textContent())?.includes('Talk to'); i++) {
      await card.getByRole('button', { name: /^(Not now|Got it)$/ }).tap();
      await page.waitForTimeout(1200);
    }
    await expect(card).toContainText('Talk to');
    await expect(card).toContainText('Tap the Victory race, then');
    await ringedOn(page, page.locator('.m-race'));
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    // On the page: "Tap <empire>." and the ring on that row; the page's foot clears the card.
    await expect(card).toContainText(/Tap [^,]+\.Got it/);
    const row = race.locator('.m-vr-row[data-rival-team]').filter({ has: page.locator('.m-vr-name', { hasText: ((await card.textContent())!.match(/Talk to (?:the )?(.+?)Open Diplomacy/) ?? [])[1] ?? '' }) }).first();
    await row.scrollIntoViewIfNeeded();
    await ringedOn(page, row);
    expect(await race.locator('.m-vr-body').evaluate((el) => getComputedStyle(el).paddingBottom)).toBe('132px');
    await shot(page, `advisor-race-${size.width}`);
    await tapTop(page, row);
    await expect(page.getByTestId('empire-page')).toBeVisible();
  });
});
