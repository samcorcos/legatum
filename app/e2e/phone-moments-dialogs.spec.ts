// The phone shell's held dialogs and the moment lane's remaining cards (docs/design/phone-native/02-spec.md, sections 6,
// 10, 11 and 12; issue 2139): the Pay plate, the free-technology page, the turn's alarms as the war and peace plate, a
// rival's point in one line, a technology's unlocks, a VP scored and a timed card as plates and a strip, and a new game's
// name plate. None of them draws the desktop dialog under the shell. Staged on the turn-203 save; shots at 390x664 and
// 320x568 go to test-results/phone-moments-dialogs/.
import type { Locator, Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { test, expect } from './fixtures';
import { seedSave, readSaveFile } from './autosave';
import { alarmsForTurn, type Alarm } from '../src/celebrate/alarms';
import { momentsForTurn, type Moment } from '../src/celebrate/moments';
import { setMapSeed } from './mapSeed';
import type { Event, PlayerView, Relation, TechId } from '../src/types';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const out = path.resolve('test-results/phone-moments-dialogs');
const late = () => readSaveFile('p892-race-panel-t203.current.legatum.gz');
/** The desktop surfaces this lane replaced: none may mount under the shell. */
const DESKTOP = 'dialog.age-pay, dialog.free-tech-picker, [data-testid="free-techs-prompt"], [data-testid="alarm-screen"], [data-testid="people-intro"], [data-testid="era-notice"], [data-testid="point-notice"], .moment-card, .vp-takeover, .era-takeover, .moment-more';

async function boot(page: Page) {
  await seedSave(page, late());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

const view = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; }) as Promise<PlayerView>;
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] ?? []; });

/** Edit the seat's view in place, as a resolved turn would hand it over. */
async function editView(page: Page, edit: string, arg: unknown = null) {
  await page.evaluate(({ edit, arg }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const views = structuredClone(s.views!);
    // eslint-disable-next-line no-new-func
    new Function('v', 'arg', edit)(views[s.seat], arg);
    s.set({ views });
  }, { edit, arg });
}

/** Hand the shell a turn report with these cards, events and alarms. */
async function stage(page: Page, { moments = [], events = [], alarms = [], reportOpen = false }: { moments?: Moment[]; events?: Event[]; alarms?: Alarm[]; reportOpen?: boolean }) {
  await page.evaluate(({ moments, events, alarms, reportOpen }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select(null);
    const n = s.views!.length, at = <T,>(x: T, empty: T) => Array.from({ length: n }, (_, i) => (i === s.seat ? x : empty));
    s.set({ report: { turn: s.views![s.seat].turn - 1, hash: '', events: at(events, []), moments: at(moments, []), alarms: at(alarms, []), lines: at([], []) }, alarmSeen: [], alarmStep: {}, reportOpen });
  }, { moments, events, alarms, reportOpen });
}

const blank = (v: PlayerView, extra: Partial<Moment>): Moment => ({
  id: `stage:${Math.random()}`, eventIndex: 0, tier: 'major', owner: v.me, faction: v.players.find((p) => p.id === v.me)!.faction,
  partner: false, at: v.cities.find((c) => c.owner === v.me)?.pos ?? null, title: '', effect: '', lore: '', details: [], deltas: [], ...extra,
});

/** Ink-filled controls that act and that a tap can reach. */
const filled = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-plate-go:not(:disabled), .m-btn.pri:not(:disabled), .m-next:not(.quiet)')].filter((el) => {
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('button') === el.closest('button');
}).length);

/** A surface's checks: no desktop dialog under it, nothing sideways, at most one filled control, sentence case, nothing under 12 px. */
async function check(page: Page, surface: Locator, size: { width: number; height: number }, name: string, { primary = true }: { primary?: boolean } = {}) {
  await expect(surface).toBeVisible();
  await expect(page.locator(DESKTOP)).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  expect(await filled(page)).toBeLessThanOrEqual(1);
  if (primary) expect(await filled(page), 'one filled primary').toBe(1);
  const off = await surface.evaluate((root) => [...root.querySelectorAll('button')].filter((b) => { const r = b.getBoundingClientRect(); return r.width && (r.left < 0 || r.right > innerWidth + 0.5); }).map((b) => b.textContent));
  expect(off, 'every control on screen').toEqual([]);
  const bad = await surface.evaluate((root) => [root, ...root.querySelectorAll<HTMLElement>('*')].filter((el) => {
    if (!el.childNodes.length || ![...el.childNodes].some((c) => c.nodeType === 3 && c.textContent!.trim())) return false;
    const cs = getComputedStyle(el);
    if (cs.visibility === 'hidden' || el.closest('.sr-only')) return false;
    return cs.textTransform === 'uppercase' || parseFloat(cs.fontSize) < 12;
  }).map((el) => el.textContent));
  expect(bad, 'sentence case, nothing under 12 px').toEqual([]);
  await mkdir(out, { recursive: true });
  // Let the map finish re-rastering under the surface, so the shot shows what a player sees.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 400)))));
  await page.screenshot({ path: path.join(out, `${name}-${size.width}x${size.height}.png`) });
}

/** Tap a control only once nothing covers its centre. */
async function tapClear(_page: Page, el: Locator) {
  await el.scrollIntoViewIfNeeded();
  const b = (await el.boundingBox())!;
  const hit = await el.evaluate((node, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (top === node || node.contains(top)); }, { x: b.x + b.width / 2, y: b.y + b.height / 2 });
  expect(hit, 'nothing covers the control').toBe(true);
  await el.tap();
}

test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2, reducedMotion: 'reduce' });

  test('the Race page pays an Age card on the phone Pay plate', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    // An Age card you have not paid, ready now: a Gold price you can afford.
    await editView(page, `
      const era = [...v.eras].sort((a, b) => b.era - a.era).find((e) => e.objectives[0] && !e.scored_by.some((x) => x.player === v.me)) ?? v.eras.at(-1);
      era.scored_by = era.scored_by.filter((x) => x.player !== v.me);
      const o = era.objectives[0];
      o.family = 'Pay'; o.price = { price: 'Gold', amount: 300 }; o.text = 'Tribute: Pay 300 Gold.'; o.name = 'Tribute';
      v.objective_progress = (v.objective_progress ?? []).filter((p) => !(p.era === era.era && p.slot === o.slot));
      v.objective_progress.push({ era: era.era, slot: o.slot, ready: true, current: Math.max(v.economy.gold, 400), target: 300 });
      for (const p of v.players) if (p.id === v.me) { p.age_payment = null; p.levy = null; p.treatise = null; p.food_tribute = null; }
    `);
    await tapClear(page, page.locator('.m-race'));
    const pay = page.getByTestId('race-age-pay');
    await expect(pay).toBeVisible();
    await tapClear(page, pay);
    const plate = page.getByTestId('pay-plate');
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await check(page, plate, size, 'pay');
    await expect(plate.getByTestId('pay-trade')).toContainText('You pay');
    await expect(plate.getByTestId('pay-trade')).toContainText('You get');
    const go = plate.getByTestId('pay-confirm');
    const box = (await go.boundingBox())!;
    expect(box.y, 'the primary is in thumb reach').toBeGreaterThan(size.height * 0.6);
    expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    expect(await plate.locator('.m-plate-body').evaluate((el) => el.scrollHeight - el.clientHeight), 'the plate fits whole').toBeLessThanOrEqual(1);
    // Not now only closes it; Pay queues the order.
    await tapClear(page, plate.getByTestId('pay-not-now'));
    await expect(plate).toHaveCount(0);
    await tapClear(page, pay);
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await tapClear(page, plate.getByTestId('pay-confirm'));
    await expect(plate).toHaveCount(0);
    await expect.poll(async () => (await orders(page)).some((o) => o.type === 'Action' && o.action.action === 'PayAgeCard')).toBe(true);
  });

  test("a Triumph's veterans are the kit's switch rows, never a native box", async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    // A Triumph ready now: retire two of three veterans with 2 promotions (ageCards.ts reads them from the progress).
    await editView(page, `
      const era = [...v.eras].sort((a, b) => b.era - a.era).find((e) => e.objectives[0] && !e.scored_by.some((x) => x.player === v.me)) ?? v.eras.at(-1);
      era.scored_by = era.scored_by.filter((x) => x.player !== v.me);
      const o = era.objectives[0];
      o.family = 'Pay'; o.price = { price: 'Veterans', units: 2, level: 2 }; o.text = 'Triumph: Retire 2 units with 2 promotions.'; o.name = 'Triumph';
      const mine = v.units.filter((u) => u.owner === v.me).slice(0, 3);
      // The save has fewer veterans of yours: copies of one stand in (their own ids), enough to choose two of three.
      // They are hurt differently, so their rows can be told apart (#2131).
      for (let i = 0; mine.length < 3; i++) { const c = { ...structuredClone(mine[0]), id: 90000 + i, hp: 60 + i * 15 }; v.units.push(c); mine.push(c); }
      v.objective_progress = (v.objective_progress ?? []).filter((p) => !(p.era === era.era && p.slot === o.slot));
      v.objective_progress.push({ era: era.era, slot: o.slot, ready: true, current: 3, target: 2, veterans: mine.map((u) => u.id) });
      for (const p of v.players) if (p.id === v.me) { p.age_payment = null; p.levy = null; p.treatise = null; p.food_tribute = null; }
    `);
    await tapClear(page, page.locator('.m-race'));
    await tapClear(page, page.getByTestId('race-age-pay'));
    const plate = page.getByTestId('pay-plate');
    const pick = plate.getByTestId('pay-veterans');
    await expect(pick).toBeVisible();
    await check(page, plate, size, 'pay-triumph', { primary: false });
    // Three veterans to choose from still leave Pay in view at 320, with nothing scrolled.
    const pay = (await plate.getByTestId('pay-confirm').boundingBox())!;
    expect(pay.y + pay.height, 'Pay in view').toBeLessThanOrEqual(size.height);
    expect(await plate.evaluate((root) => [root, ...root.querySelectorAll<HTMLElement>('*')].some((el) => el.scrollTop > 0)), 'nothing scrolled').toBe(false);
    await expect(pick.locator('input')).toHaveCount(0);
    const rows = pick.getByRole('switch');
    await expect(rows).toHaveCount(3);
    // Rows that share a name differ in their second line: where each stands and its health (#2131).
    const subs = await rows.locator('small').allTextContents();
    expect(new Set(subs).size, subs.join(' | ')).toBe(3);
    await expect(rows.nth(0)).toHaveAttribute('aria-checked', 'true');
    await expect(rows.nth(1)).toHaveAttribute('aria-checked', 'true');
    // Two chosen of two: the third waits until one is put back.
    await expect(rows.nth(2)).toBeDisabled();
    await tapClear(page, rows.nth(0));
    await expect(rows.nth(0)).toHaveAttribute('aria-checked', 'false');
    await tapClear(page, rows.nth(2));
    await expect(rows.nth(2)).toHaveAttribute('aria-checked', 'true');
    await expect(pick).toContainText('2 of 2 chosen');
  });

  test('free technologies are chosen on the phone page, announced by the medallion', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    const v = await view(page);
    const rival = v.players.find((p) => p.team !== v.team && p.alive)!;
    // Three technologies open now (the save has one): what a grant of two chooses among.
    const open = v.research.catalog.filter((o) => !v.research.known.includes(o.tech)).slice(0, 3).map((o) => o.tech);
    await editView(page, `for (const o of v.research.catalog) if (arg.open.includes(o.tech)) o.researchable = true;
      v.actions = { ...(v.actions ?? {}), free_techs: { pending: 2, from: arg.from, captured: null, choices: arg.open } }; v.diplomacy.met = v.players.map((p) => p.team);`, { from: rival.id, open });
    // No prompt wall: the research medallion's badge says Free, and its tap opens the choice.
    const badge = page.getByTestId('research-free-badge');
    await expect(badge).toHaveText('Free');
    await expect(page.locator(DESKTOP)).toHaveCount(0);
    await tapClear(page, page.locator('.m-research'));
    const ft = page.getByTestId('free-tech-page');
    await expect(ft.locator('.m-rp-nav h1')).toHaveText('Choose 2 free');
    await expect(ft.getByTestId('free-tech-banner')).toContainText('shared its learning');
    // The Research page's marks: + can be taken (✓ means known there).
    await expect(ft.locator('.m-ft-card.takeable .m-tc-mark').first()).toBeVisible();
    expect(await ft.locator('.m-ft-card .m-tc-mark svg path').first().getAttribute('d')).toBe('M12 5v14M5 12h14');
    await check(page, ft, size, 'free-tech', { primary: false });
    // Open a card: Take it free is the one filled button; Done is paper until both are chosen.
    const cards = ft.locator('.m-ft-card.takeable');
    await tapClear(page, cards.first().locator('.m-tc-hd'));
    await expect(ft.getByTestId('free-tech-take')).toHaveText('Take it free');
    await check(page, ft, size, 'free-tech-open');
    await tapClear(page, ft.getByTestId('free-tech-take'));
    await expect(ft.locator('.m-rp-q b')).toHaveText('1 of 2 chosen');
    await tapClear(page, ft.locator('.m-ft-card.takeable').first().locator('.m-tc-hd'));
    await tapClear(page, ft.getByTestId('free-tech-take'));
    await expect(ft.locator('.m-rp-q b')).toHaveText('2 of 2 chosen');
    // A full choice: the rest lose their ring and their +, and an open one says how to change it.
    await expect(ft.locator('.m-ft-card.takeable')).toHaveCount(0);
    await expect(ft.locator('.m-ft-card.spare .m-tc-mark')).toHaveCount(0);
    await check(page, ft, size, 'free-tech-done');
    await tapClear(page, ft.getByTestId('free-tech-done'));
    await expect(ft).toHaveCount(0);
    await expect.poll(async () => (await orders(page)).find((o) => o.type === 'Action' && o.action.action === 'ChooseFreeTechs')).toBeTruthy();
    await expect(badge).toHaveCount(0);
  });

  test('a war declared on you and a rival near victory are the war and peace plate', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    const v = await view(page);
    const rival = v.players.find((p) => p.team !== v.team && p.alive && (v.diplomacy.met ?? []).includes(p.team))!;
    const relation: Relation = { a: Math.min(v.team, rival.team), b: Math.max(v.team, rival.team), state: 'War', security: null, effective_turn: v.turn, guarantee_until: 0, version: 1, war_id: 1, declarers: [rival.team] };
    const events: Event[] = [{ type: 'WarDeclared', relation }, { type: 'VictoryHoldStarted', team: rival.team, vp: 10, target: 10, turns_needed: 10 } as Event];
    const alarms = alarmsForTurn(events, v, v);
    expect(alarms.map((a) => a.kind)).toEqual(['war', 'victoryHold']);
    await stage(page, { events, alarms });
    const plate = page.getByTestId('alarm-plate');
    await check(page, plate, size, 'alarm-war');
    await expect(plate.getByTestId('alarm-facts')).toContainText('War is in effect');
    await expect(plate.getByTestId('alarm-next')).toBeVisible();
    // One name per empire: the race's label, never the people's name.
    await expect(plate.locator('h1')).toHaveText(/ declares war on you$/);
    await expect(plate.locator('h1')).not.toHaveText(/^The /);
    // The plate fits whole: nothing under the dock, at 320 too.
    const fits = () => plate.locator('.m-vr-body').evaluate((el) => el.scrollHeight - el.clientHeight);
    expect(await fits(), 'the war plate fits whole').toBeLessThanOrEqual(1);
    // Continue (more alarms wait) steps to the next one: a rival's hold, with its count of turns held.
    await tapClear(page, plate.getByTestId('alarm-primary'));
    await expect(plate.getByTestId('alarm-hold')).toBeVisible();
    await expect(plate.getByTestId('alarm-facts')).toContainText(/below 10( VP)?,? (and )?the count restarts/);
    await expect(plate.getByTestId('alarm-facts')).not.toContainText('The turn the target was reached');
    await check(page, plate, size, 'alarm-hold');
    expect(await fits(), 'the hold plate fits whole').toBeLessThanOrEqual(1);
    // The × closes every alarm this turn; the turn's story and This turn follow.
    await tapClear(page, plate.getByTestId('plate-later'));
    await expect(plate).toHaveCount(0);
  });

  test('an attack on an ally says who attacked whom and where, and fits the plate whole', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    const v = await view(page);
    const held = (team: number) => v.cities.some((c) => v.players.some((p) => p.id === c.owner && p.team === team));
    const [enemy, ally] = [...new Set(v.players.filter((p) => p.team !== v.team && p.alive && (v.diplomacy.met ?? []).includes(p.team) && held(p.team)).map((p) => p.team))];
    const war = (a: number, b: number): Relation => ({ a: Math.min(a, b), b: Math.max(a, b), state: 'War', security: null, effective_turn: v.turn - 1, guarantee_until: 0, version: 1, war_id: 1, declarers: [enemy] });
    const events: Event[] = [{ type: 'WarDeclared', relation: war(enemy, ally) }, { type: 'WarJoined', team: v.team, ally, relation: war(enemy, v.team) }];
    const alarms = alarmsForTurn(events, v, v);
    expect(alarms.map((a) => a.kind)).toEqual(['allyWar']);
    await stage(page, { events, alarms });
    const plate = page.getByTestId('alarm-plate');
    await expect(plate).toContainText(/ attacked your ally /);
    await expect(plate.getByTestId('alarm-facts')).toContainText('None of your cities was attacked.');
    await expect(plate.getByTestId('alarm-facts')).toContainText(/Closest known cities: .+ tiles? apart\./);
    await check(page, plate, size, 'alarm-ally-war');
    expect(await plate.locator('.m-vr-body').evaluate((el) => el.scrollHeight - el.clientHeight), 'the ally plate fits whole').toBeLessThanOrEqual(1);
  });

  test('the two race alarms name an empire by its race label, met or not', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    const v = await view(page);
    const rival = v.players.find((p) => p.team !== v.team && p.alive && (v.diplomacy.met ?? []).includes(p.team))!.team;
    const at = (base: PlayerView, vp: number): PlayerView => ({ ...base, standings: base.standings.map((s) => (s.team === rival ? { ...s, vp, target: 10, victory_hold: null } : s)) });
    // No treaties, so it is a rival; the unmet case hides who it is.
    const met: PlayerView = { ...v, diplomacy: { ...v.diplomacy, relations: [] } };
    const hidden: PlayerView = { ...met, diplomacy: { ...met.diplomacy, met: [] } };
    const start: Event = { type: 'VictoryHoldStarted', team: rival, vp: 10, target: 10, turns_needed: 10 };
    const plate = page.getByTestId('alarm-plate');
    for (const [name, base, unmet] of [['met', met, false], ['unmet', hidden, true]] as const) {
      for (const [kind, vp, events] of [['near', 8, []], ['hold', 10, [start]]] as const) {
        const after = at(base, vp);
        await page.evaluate((after) => {
          const g = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum, st = g.getState();
          g.setState({ views: st.views!.map((x, i) => (i === st.seat ? after : x)) });
        }, after);
        await stage(page, { events: [...events], alarms: alarmsForTurn([...events], at(base, 7), after) });
        await expect(plate.locator('.m-war-kicker')).toHaveText(kind === 'near' ? 'A rival is close to victory' : 'A rival reached the VP target');
        await expect(plate.locator('h1')).toHaveText(unmet ? /^An unknown empire (is 2\sVP from victory: 8\sof\s10|has 10\sVP)$/ : /^(?!The (?!Mongols|Celts|Aztecs|Inca)).+ ((is|are) 2\sVP from victory: 8\sof\s10|(has|have) 10\sVP)$/);
        await check(page, plate, size, `alarm-${kind}-${name}`);
        // At most two lines, and none ends on a number cut off from its "VP".
        const lines = await plate.locator('h1').evaluate((h1) => {
          const text = h1.firstChild!, range = document.createRange(), out: { top: number; text: string }[] = [];
          for (let i = 0; i < text.textContent!.length; i++) {
            range.setStart(text, i); range.setEnd(text, i + 1);
            const { top } = range.getBoundingClientRect(), last = out.at(-1);
            if (last && Math.abs(last.top - top) < 4) last.text += text.textContent![i]; else out.push({ top, text: text.textContent![i]! });
          }
          return out.map((l) => l.text.trim());
        });
        expect(lines.length, lines.join(' / ')).toBeLessThanOrEqual(2);
        expect(lines[0]).not.toMatch(lines.length > 1 ? /((?<!AI)\s\d+|·|AI)$/ : /^$/);
        const body = plate.locator('.m-vr-body');
        expect(await body.evaluate((el) => el.scrollHeight - el.clientHeight), 'the plate fits whole').toBeLessThanOrEqual(1);
        // The painting, or the space that holds the "?" disc of an empire you haven't met, takes the room the few rows leave, up to its cap of 56% of the screen.
        expect(await body.evaluate((el) => {
          const box = el.getBoundingClientRect(), hero = el.querySelector('.m-war-hero')!.getBoundingClientRect(), last = [...el.children].at(-1)!.getBoundingClientRect();
          return Math.min(box.bottom - last.bottom, innerHeight * 0.56 - hero.height);
        }), 'the painting fills the room left, or is at its cap').toBeLessThanOrEqual(24);
        if (unmet) expect(await plate.locator('.m-vr-unknown').evaluate((disc) => {
          const d = disc.getBoundingClientRect(), close = document.querySelector('[data-testid="plate-later"]')!.getBoundingClientRect();
          return { size: Math.round(d.height), aboveWords: d.bottom <= disc.closest('.m-war-hero')!.querySelector('.m-ep-title')!.getBoundingClientRect().top, clearOfClose: d.left >= close.right };
        }), 'the disc is large and stands clear of the headline and the close control').toEqual({ size: 96, aboveWords: true, clearOfClose: true });
        await tapClear(page, plate.getByTestId('plate-later'));
        await expect(plate).toHaveCount(0);
      }
      // Reopened from the report once the hold has ended (#2806): what happened, and nothing about holding on.
      await page.evaluate((after) => {
        const g = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum, st = g.getState();
        g.setState({ views: st.views!.map((x, i) => (i === st.seat ? after : x)) });
      }, at(base, 8));
      await page.evaluate((team) => (window as unknown as GameWindow).legatum.getState().set({ holdReopen: { team, vp: 10, target: 10, turnsNeeded: 10 } }), rival);
      await expect(plate.locator('h1')).toHaveText(unmet ? /^An unknown empire reached 10\sVP$/ : /^(?!The ).+ reached 10\sVP$/);
      await expect(plate.locator('.m-war-kicker')).toHaveText('Hold ended');
      await expect(plate).toContainText('Their VP fell below 10.');
      await expect(plate).not.toContainText(/hold it for|turns held/);
      await check(page, plate, size, `alarm-ended-${name}`);
      await tapClear(page, plate.getByTestId('plate-later'));
      await expect(plate).toHaveCount(0);
    }
  });

  test('a city lost to a combined assault fits the plate whole, its VP said once', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    const v = await view(page);
    const city = v.cities.find((c) => c.owner === v.me)!;
    const rival = v.players.find((p) => p.team !== v.team && p.alive && v.units.filter((u) => u.owner === p.id && u.military !== false).length >= 3)!;
    const attackers = v.units.filter((u) => u.owner === rival.id && u.military !== false).slice(0, 3);
    // The formatter's own assault line ("… fell to a combined assault by …. The attackers shared its counterattack: −7 each").
    const hit = (attacker: number, damage: number) => ({ type: 'Battle', attacker, attacker_owner: rival.id, defender: { kind: 'City', city: city.id, owner: v.me }, at: city.pos,
      attacker_strength: { total: 30, parts: [] }, defender_strength: { total: 25, parts: [] }, damage_to_attacker: 7, damage_to_defender: damage,
      attacker_roll: 100, defender_roll: 100, attacker_hp_after: 93, defender_hp_after: 0, ranged: false, meeting: false }) as unknown as Event;
    const events: Event[] = [...attackers.map((u, i) => hit(u.id, 40 - i * 5)), { type: 'CityCaptured', city: city.id, from: v.me, to: rival.id },
      { type: 'GreatWorkLost', player: v.me, of: v.me, building: 'GreatLibrary', vp: 1 }];
    const alarms = alarmsForTurn(events, v, v);
    const lost = alarms.find((a) => a.kind === 'cityLost')!;
    expect(lost.line.text).toMatch(/combined assault.*The attackers shared its counterattack: /);
    await stage(page, { events, alarms: [lost] });
    const plate = page.getByTestId('alarm-plate');
    await check(page, plate, size, 'alarm-assault');
    await expect(plate.locator('h1')).toHaveText(`${city.name} has fallen`);
    await expect(plate.getByTestId('alarm-facts')).toContainText('You lose 1 VP');
    await expect(plate.getByTestId('alarm-facts')).not.toContainText('combined assault');
    expect((await plate.getByTestId('alarm-facts').innerText()).match(/retake/gi), 'retake is said once').toHaveLength(1);
    expect(await plate.locator('.m-vr-body').evaluate((el) => el.scrollHeight - el.clientHeight), 'the city-lost plate fits whole').toBeLessThanOrEqual(1);
  });

  test("a technology's unlocks, a VP scored and a timed card are drawn by the phone", async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page);
    let v = await view(page);
    const unknown = v.research.catalog.find((o) => !v.research.known.includes(o.tech))!.tech as TechId;
    const tech: Event[] = [{ type: 'TechResearched', player: v.me, tech: unknown }];
    const [unlock] = momentsForTurn(tech, v.me, null, v).filter((m) => m.unlock);
    await stage(page, { moments: [unlock!], events: tech });
    let plate = page.getByTestId('unlock-plate');
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await check(page, plate, size, 'unlock');
    expect(await plate.boundingBox()).toEqual({ x: 0, y: 0, width: size.width, height: size.height });
    await expect(plate.getByTestId('unlock-rows').locator('li')).not.toHaveCount(0);
    expect(await plate.locator('.m-plate-body').evaluate((el) => el.scrollHeight - el.clientHeight), 'the plate fits whole').toBeLessThanOrEqual(1);
    await tapClear(page, plate.getByTestId('unlock-go'));
    await expect(plate).toHaveCount(0);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false, selection: null }));

    v = await view(page);
    const mine = v.standings.find((s) => s.team === v.team)!;
    await stage(page, { moments: [blank(v, { title: 'Tribute', vp: { name: 'Tribute', how: 'You paid 300 Gold.', keep: 'Kept for good. Nobody can take it.', amount: 1, total: mine.vp + 1, target: mine.target,
      teammate: null, track: [], ours: [v.me], next: { eyebrow: 'Faction goal', worth: '1 VP', title: 'The Reserve', rule: 'Hold 2000 Gold.', status: 'You have 900 of 2000 Gold', ready: false }, also: null, hold: null } })] });
    plate = page.getByTestId('vp-plate');
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await check(page, plate, size, 'vp');
    // The whole screen: no global stylesheet's class (the old race panel's .vp) reshapes the plate.
    expect(await plate.boundingBox()).toEqual({ x: 0, y: 0, width: size.width, height: size.height });
    await expect(plate.getByTestId('vp-count')).toContainText(`${mine.vp + 1} of ${mine.target}`);
    await tapClear(page, plate.getByTestId('vp-continue'));
    await expect(plate).toHaveCount(0);

    v = await view(page);
    const city = v.cities.find((c) => c.owner === v.me)!;
    // A treaty's real words first (moments.ts treatyCard: the race's label, the Alliance's effect), and four more cards:
    // two play after it (the first a one-line camp cleared) and two wait behind its "2 more".
    const rival = v.players.find((p) => p.team !== v.team && p.alive)!;
    await stage(page, { moments: [
      blank(v, { tier: 'notable', title: `Alliance with ${rival.faction} · ${rival.name}`, effect: 'You defend each other, share sight and cross each other’s borders.', at: city.pos,
        treaty: { kind: 'Alliance', ours: { id: v.me, faction: v.players.find((p) => p.id === v.me)!.faction }, theirs: { id: rival.id, faction: rival.faction }, upkeep: 12 } }),
      blank(v, { tier: 'notable', title: 'A camp cleared', effect: '+25 Gold', at: city.pos, eventIndex: 1 }),
      ...[2, 3, 4].map((n) => blank(v, { tier: 'notable', title: `${city.name} grows`, effect: `Population ${11 + n}`, emblem: 'growth', at: city.pos, eventIndex: n })),
    ] });
    const strip = page.getByTestId('moment-strip');
    await expect(strip.locator('small')).toContainText('Upkeep −12 Gold a turn');
    await check(page, strip, size, 'strip', { primary: false });
    // One of the shell's notices (shell/Notices.tsx, the one column MobileShell places above the bottom surface), not a
    // second placement; its words wrap rather than cut; a tap takes it to the place.
    await expect(page.locator('[data-testid="phone-notices"] [data-testid="moment-strip"]')).toBeVisible();
    const box = (await strip.boundingBox())!;
    const foot = (await page.locator('.m-turn').boundingBox())!;
    expect(box.y + box.height, 'above the command cluster').toBeLessThanOrEqual(foot.y);
    expect(box.y, 'in the lower part of the map, by the thumb').toBeGreaterThan(size.height * 0.4);
    // The strip grows rather than cut a name or a number: two lines of title, up to three of words at 320.
    expect(box.height, 'three lines of words and two of title at most').toBeLessThanOrEqual(size.width >= 390 ? 104 : 120);
    const cut = () => strip.evaluate((root) => [...root.querySelectorAll<HTMLElement>('.m-ms-text b, .m-ms-text small')]
      .filter((el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight + 1).map((el) => el.textContent));
    expect(await cut(), 'no word of the strip is cut').toEqual([]);
    // It grows to three lines of words at most (two of title): a longer line is a rule for the report, not the strip.
    expect(await strip.evaluate((root) => ['b', 'small'].map((t) => getComputedStyle(root.querySelector(`.m-ms-text ${t}`)!).webkitLineClamp))).toEqual(['2', '3']);
    // The cards behind it are a quiet link on its title row (never a row of its own), 12 px with a 44 px target.
    const link = strip.getByTestId('moment-more');
    await expect(link).toHaveText('2 more');
    const onTitleRow = () => strip.evaluate((root) => {
      const a = root.querySelector('[data-testid="moment-more"]')!.getBoundingClientRect();
      const t = root.querySelector('.m-ms-text b')!.getBoundingClientRect();
      return a.top >= t.top - 4 && a.top < t.top + 22;
    });
    const target = () => link.evaluate((el) => { const a = getComputedStyle(el, '::after'); return el.getBoundingClientRect().height - parseFloat(a.top) - parseFloat(a.bottom); });
    // Under this long title the count wraps onto its own row: its target grows downward only, so a tap anywhere on the
    // title, its left edge included, still shows the place and never opens the report.
    if (await link.getAttribute('data-wrapped') !== null) {
      const hits = await strip.evaluate((root) => {
        const t = root.querySelector('.m-ms-text b')!.getBoundingClientRect();
        return [t.top + 2, t.top + t.height / 2, t.bottom - 1].map((y) => document.elementFromPoint(t.left + 3, y)?.classList.contains('m-ms-go'));
      });
      expect(hits, 'the title is the strip\'s tap, not the count\'s').toEqual([true, true, true]);
    } else expect(await target(), 'a 44 px target').toBeGreaterThanOrEqual(44);
    if (size.width >= 390) expect(await link.getAttribute('data-wrapped'), 'the long Alliance title pushes the count onto its own row at 390').not.toBeNull();
    // × puts it away; the next card, one line of words, stays a 56 px strip with its count, even at 320.
    await tapClear(page, strip.locator('.m-note-x'));
    await expect(strip).toContainText('A camp cleared');
    await expect(link).toHaveText('2 more');
    expect(await onTitleRow(), 'the count on the title row').toBe(true);
    await expect(link).not.toHaveAttribute('data-wrapped');
    expect(await target(), 'a 44 px target').toBeGreaterThanOrEqual(44);
    expect((await strip.boundingBox())!.height, 'a one-line card and its count').toBeLessThanOrEqual(56);
    expect(await cut()).toEqual([]);
    // The strip is one tap (its go button lies under the words); tap it on its picture, clear of the count's link.
    const art = (await strip.locator('.m-ms-art').boundingBox())!;
    const point = { x: art.x + art.width / 2, y: art.y + art.height / 2 };
    expect(await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.classList.contains('m-ms-go'), point), 'the picture is the strip\'s tap').toBe(true);
    await page.touchscreen.tap(point.x, point.y);
    await expect(strip).not.toContainText('A camp cleared');
  });

  test('with the turn report due, a tap on a strip shows its place; left alone, the report follows the last strip', async ({ page }) => {
    test.setTimeout(120_000);
    await boot(page);
    const v = await view(page);
    const mine = v.cities.filter((c) => c.owner === v.me);
    const far = mine[mine.length - 1];
    const moments = [0, 1].map((n) => blank(v, { tier: 'notable', title: `Story ${n}`, effect: 'Population 12', emblem: 'growth', at: far.pos, eventIndex: n }));
    const strip = page.getByTestId('moment-strip');
    const sheet = page.locator('.m-sheet');
    await stage(page, { moments, reportOpen: true });
    await expect(strip).toContainText('Story 0');
    const box = (await strip.boundingBox())!;
    // A real tap: the press itself must not open the sheet under the finger (#2535).
    await page.touchscreen.tap(box.x + 28, box.y + box.height / 2);
    await expect(strip).toContainText('Story 1');
    await expect.poll(() => page.evaluate((hex) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(hex), map = document.querySelector('[data-game-map]')!, b = map.getBoundingClientRect();
      const top = document.elementFromPoint(p.x + b.left, p.y + b.top);
      return !!top && (top === map || map.contains(top) || top.contains(map));
    }, far.pos), 'the place is on the map with nothing over it').toBe(true);
    await page.screenshot({ path: path.join(out, `strip-place-${size.width}.png`) });
    await expect(strip).toHaveCount(0);
    await expect(sheet, 'the report stays away').toHaveCount(0);
    // Untouched, the strips play out over the map and the report then opens.
    await stage(page, { moments, reportOpen: true });
    await expect(strip).toContainText('Story 1');
    await expect(sheet).toHaveCount(0);
    await expect(sheet).toBeVisible();
    await expect(strip).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    // The filled button does its own job on the first tap: it opens its decision, not the report.
    await stage(page, { moments, reportOpen: true });
    await expect(strip).toContainText('Story 0');
    const foot = (await page.locator('.m-next').boundingBox())!;
    await page.touchscreen.tap(foot.x + foot.width / 2, foot.y + foot.height / 2);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection?.kind)).toBe('city');
    await expect(sheet).toHaveCount(0);
    // The turn medallion opens the report that is due.
    await stage(page, { moments, reportOpen: true });
    await expect(strip).toContainText('Story 0');
    const coin = (await page.locator('.m-turn').boundingBox())!;
    await page.touchscreen.tap(coin.x + coin.width / 2, coin.y + coin.height / 2);
    await expect(sheet).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().reportOpen)).toBe(true);
    await page.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    // A tap on the map ends the strips and keeps the map: the report stays away.
    await stage(page, { moments, reportOpen: true });
    await expect(strip).toContainText('Story 0');
    // An empty tile: a unit or a city would be selected, which puts the report away by itself.
    const spot = await page.evaluate(() => {
      const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat]!;
      const map = document.querySelector('[data-game-map]')!, b = map.getBoundingClientRect();
      const held = [...v.units, ...v.cities].map((x) => w.legatumMap.toScreen(x.pos));
      for (let y = 150; y < innerHeight - 180; y += 12) for (let x = 70; x < innerWidth - 70; x += 12) {
        const top = document.elementFromPoint(x, y);
        if ((top === map || map.contains(top)) && held.every((h) => Math.hypot(h.x + b.left - x, h.y + b.top - y) > 70)) return { x, y };
      }
      return null;
    });
    expect(spot, 'an empty tile on screen').not.toBeNull();
    await page.touchscreen.tap(spot!.x, spot!.y);
    await expect(strip).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().reportOpen)).toBe(false);
    await expect(sheet).toHaveCount(0);
    // Asked for from the loss notice, the report opens at once: the strips still to play end.
    const lost = blank(v, { tier: 'major', title: 'Lost a Scout', losses: [{ text: 'Scout', at: far.pos }], eventIndex: 9 });
    await stage(page, { moments: [...moments, lost] });
    await expect(strip).toContainText('Story 0');
    // This save has a city under attack: the chip that says so and the supplies stay clear of the notice.
    const notice = page.getByTestId('losses-toast');
    await expect(page.getByTestId('mobile-alarm')).toBeVisible();
    const covered = await notice.evaluate((el) => {
      const b = el.getBoundingClientRect();
      return [...document.querySelectorAll('.m-alarm, .m-rail > *, .m-tools > *, .m-next, .m-turn, [data-testid="moment-strip"]')].filter((o) => {
        const r = o.getBoundingClientRect();
        return r.width && r.left < b.right && r.right > b.left && r.top < b.bottom && r.bottom > b.top;
      }).map((o) => o.className);
    });
    expect(covered, 'nothing overlaps the loss notice').toEqual([]);
    await expect(notice, 'one of the shell\'s floating parts, which the map keeps clear of').toHaveClass(/\bm-fl\b/);
    await page.screenshot({ path: path.join(out, `loss-notice-${size.width}.png`) });
    // It stays until closed, so a full page hides it, and the map brings it back.
    for (const [open, shut, full] of [[{ vpExpanded: true }, { vpExpanded: false }, '.m-rpage'], [{ techOpen: true }, { techOpen: false }, '.m-rp']] as const) {
      await page.evaluate((s) => (window as unknown as GameWindow).legatum.getState().set(s), open);
      await expect(page.locator(full).first()).toBeVisible();
      await expect(notice, `hidden over ${full}`).toBeHidden();
      await page.evaluate((s) => (window as unknown as GameWindow).legatum.getState().set(s), shut);
      await expect(page.locator(full)).toHaveCount(0);
      await expect(notice).toBeVisible();
    }
    await tapClear(page, notice.locator('.losses-toast-title'));
    await expect(sheet).toBeVisible({ timeout: 2_000 });
    await expect(strip).toHaveCount(0);
  });

  test("a rival's point is one line that opens the race", async ({ page }) => {
    test.setTimeout(120_000);
    await boot(page);
    const v = await view(page);
    const rival = v.players.find((p) => p.team !== v.team && p.alive && (v.diplomacy.met ?? []).includes(p.team))!;
    const events: Event[] = [{ type: 'GreatWorkCompleted', player: rival.id, of: rival.id, building: 'GreatLibrary', vp: 1, again: false }];
    await stage(page, { events });
    const line = page.getByTestId('rival-point');
    // Focus stops the line's 9 s clock, so the measuring below cannot outlast it under load; a tap still opens the race.
    await line.locator('.m-rival-go').focus();
    await check(page, line, size, 'rival-point', { primary: false });
    // The race's label, the count whole: two lines rather than a cut.
    await expect(line).toContainText(new RegExp(`A point for (the\\s)?${rival.faction}\\s·`));
    expect((await line.boundingBox())!.height, 'two lines at most').toBeLessThanOrEqual(52);
    await expect(page.locator('[data-testid="phone-notices"] [data-testid="rival-point"]'), 'a line in the notices column').toBeVisible();
    expect(await line.locator('.m-rival-text').evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight + 1), 'the line is whole').toBe(true);
    await tapClear(page, line.locator('.m-rival-go'));
    await expect(line).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().vpExpanded)).toBe(true);
  });
});

test.describe('a new game', () => {
  test.use({ viewport: SIZES[0], hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  test('opens on the map with a two-second name plate, never the introduction wall', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => {
      localStorage.setItem('legatum.intro.v1', 'on');
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    const plate = page.getByTestId('name-plate');
    await expect(plate).toBeVisible();
    await expect(page.locator('[data-testid="people-intro"]')).toHaveCount(0);
    await mkdir(out, { recursive: true });
    await page.screenshot({ path: path.join(out, 'name-plate-390x664.png') });
    await expect(plate).toHaveCount(0, { timeout: 4000 });
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().introSeats.length)).toBe(0);
  });
});
