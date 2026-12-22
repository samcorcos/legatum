// The phone shell's moment plates and end of the game (docs/design/phone-native/02-spec.md, sections 12 and 15;
// issue 2084): painting, kicker, title, at most three lines, one filled button in thumb reach, never a desktop
// takeover. Each moment is staged as the turn's report on the turn-203 save; the end plates load the recorded
// end states of real games. Shots at 390x664 and 320x568 go to test-results/phone-moments/.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { test, expect } from './fixtures';
import { meetingsForTurn, momentsForTurn, type Moment } from '../src/celebrate/moments';
import { namingMoments } from '../src/celebrate/naming';
import { postGameSave, type PostGameFixture } from '../src/test/postGameFixture';
import type { Event, PlayerView } from '../src/types';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const out = path.resolve('test-results/phone-moments');
const late = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

async function boot(page: Page, autosave: string, hints: { enabled: boolean; seen: string[] }) {
  await page.addInitScript(({ autosave, hints }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', autosave);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(hints));
  }, { autosave, hints });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

const view = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; }) as Promise<PlayerView>;

/** Hand the shell a turn report whose story is these cards, as a resolved turn does. */
async function stage(page: Page, moments: Moment[], events: Event[] = []) {
  await page.evaluate(({ moments, events }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select(null);
    const n = s.views!.length, at = <T,>(x: T, empty: T) => Array.from({ length: n }, (_, i) => (i === s.seat ? x : empty));
    s.set({ report: { turn: s.views![s.seat].turn - 1, hash: '', events: at(events, []), moments: at(moments, []), alarms: at([], []), lines: at([], []) }, alarmSeen: [], reportOpen: false });
  }, { moments, events });
}

const blank = (v: PlayerView, extra: Partial<Moment>): Moment => ({
  id: `stage:${Math.random()}`, eventIndex: 0, tier: 'major', owner: v.me, faction: v.players.find((p) => p.id === v.me)!.faction,
  partner: false, at: v.cities.find((c) => c.owner === v.me)?.pos ?? null, title: '', effect: '', lore: '', details: [], deltas: [], ...extra,
});

/** Ink-filled controls that act and that a tap can reach (the shell's own stay mounted under a full-screen plate). */
const filled = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-plate-go, .m-btn.pri:not(:disabled), .m-next:not(.quiet)')].filter((el) => {
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('button') === el.closest('button');
}).length);

/** The plate's checks: no desktop takeover, nothing sideways, one filled button uncovered in the lower third, the words whole. */
async function checkPlate(page: Page, testId: string, size: { width: number; height: number }, name: string) {
  const plate = page.getByTestId(testId);
  await expect(plate).toBeVisible();
  await expect(plate).toHaveAttribute('data-ready', 'true');
  await expect(page.locator('.era-takeover, .moment-card, .unit-intro, .naming, dialog.gameover')).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  expect(await filled(page)).toBe(1);
  const go = plate.locator('.m-plate-go');
  const box = (await go.boundingBox())!;
  expect(box.y, 'the primary is in thumb reach').toBeGreaterThan(size.height * 0.6);
  expect(box.y + box.height).toBeLessThanOrEqual(size.height);
  expect(box.height).toBeGreaterThanOrEqual(44);
  const hit = await page.evaluate(({ x, y }) => !!document.elementFromPoint(x, y)?.closest('.m-plate-go'), { x: box.x + box.width / 2, y: box.y + box.height / 2 });
  expect(hit, 'nothing covers the primary').toBe(true);
  // Every control is on screen: a row that widens its column can run off the edge without any sideways scroll.
  const off = await plate.evaluate((root) => [...root.querySelectorAll('button')].filter((b) => { const r = b.getBoundingClientRect(); return r.width && (r.left < 0 || r.right > innerWidth); }).map((b) => b.textContent));
  expect(off, 'every control on screen').toEqual([]);
  // The body fits: no part of it is pushed off the top or scrolls.
  const body = plate.locator('.m-plate-body');
  expect(await body.evaluate((el) => el.scrollHeight - el.clientHeight), 'the plate fits whole').toBeLessThanOrEqual(1);
  // Sentence case, nothing under 12 px.
  const bad = await plate.evaluate((root) => [...root.querySelectorAll<HTMLElement>('*')].filter((el) => {
    if (!el.childNodes.length || ![...el.childNodes].some((c) => c.nodeType === 3 && c.textContent!.trim())) return false;
    const cs = getComputedStyle(el);
    return cs.textTransform === 'uppercase' || parseFloat(cs.fontSize) < 12;
  }).map((el) => el.textContent));
  expect(bad).toEqual([]);
  await mkdir(out, { recursive: true });
  await page.screenshot({ path: path.join(out, `${name}-${size.width}x${size.height}.png`) });
  return plate;
}

/** A dense phone draws a plate's painting from the 1920 px file: it covers a box taller than wide (`PAINTING_SIZES`). */
async function sharpPainting(plate: ReturnType<Page['getByTestId']>, size: { width: number }) {
  if (size.width !== 390) return;
  expect(await plate.locator('img.m-plate-paint').evaluate((img: HTMLImageElement) => img.currentSrc)).toMatch(/-1920[^/]*$/);
}

test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2, reducedMotion: 'reduce' });

  test('wonders, the era, first contact, a first unit and a name are plates', async ({ page }) => {
    test.setTimeout(180_000);
    await boot(page, late(), { enabled: false, seen: [] });
    let v = await view(page);
    const city = v.cities.find((c) => c.owner === v.me)!;

    // A world wonder: its history in three lines, Read more opens the rest in place, Continue stays primary.
    const wonderEvents: Event[] = [
      { type: 'ProductionCompleted', city: city.id, owner: v.me, item: { kind: 'Wonder', building: 'GreatLibrary', tile: city.pos } } as Event,
      { type: 'GreatWorkCompleted', player: v.me, of: v.me, building: 'GreatLibrary', vp: 1, again: false },
    ];
    await stage(page, momentsForTurn(wonderEvents, v.me, null, v), wonderEvents);
    let plate = await checkPlate(page, 'reveal-plate', size, 'wonder');
    await sharpPainting(plate, size);
    await expect(plate.locator('.m-plate-kick')).toContainText(city.name);
    await expect(plate.locator('.m-plate-kick')).toContainText('VP');
    await plate.getByTestId('wonder-read-more').tap();
    await expect(plate.locator('.m-plate-src a')).toHaveCount(1);
    await expect(plate.getByTestId('reveal-continue')).toBeInViewport({ ratio: 1 });
    await plate.getByTestId('reveal-continue').tap();
    await expect(plate).toHaveCount(0);

    // A natural wonder another empire already claimed: a tap on its painting closes it, and goes no further.
    v = await view(page);
    await stage(page, [blank(v, { tier: 'major', kicker: 'Natural wonder discovered', title: 'Mount Fuji', naturalWonder: 'MountFuji', noReward: true,
      effect: 'Another empire found it first.', details: ['Cities beside it get +2 Science. It scores no VP.'], art: '/wonders/mount-fuji-a-512.png' })]);
    plate = await checkPlate(page, 'reveal-plate', size, 'natural-wonder');
    const turn = v.turn, orders = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).length; });
    await page.touchscreen.tap(size.width / 2, 40);
    await expect(plate).toHaveCount(0);
    expect((await view(page)).turn).toBe(turn);
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).length; })).toBe(orders);

    // The era-up: what it brings in one line, how far the next era is.
    v = await view(page);
    // EraEntered is 1-based: the Industrial era.
    const eraEvents: Event[] = [{ type: 'EraEntered', player: v.me, era: 6, first: true }];
    await stage(page, momentsForTurn(eraEvents, v.me, null, v).filter((m) => m.eraUp), eraEvents);
    plate = await checkPlate(page, 'era-plate', size, 'era');
    await plate.getByTestId('era-continue').tap();
    await expect(plate).toHaveCount(0);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));

    // First contact with an empire already met in this save: their portrait, greeting, a strength, a weakness, where.
    v = await view(page);
    const other = v.players.find((p) => p.team !== v.team && p.alive)!;
    const [meeting] = meetingsForTurn({ ...v, diplomacy: { ...v.diplomacy, met: (v.diplomacy.met ?? []).filter((t) => t !== other.team) } }, v, v.me);
    await stage(page, [meeting!]);
    plate = await checkPlate(page, 'meeting-plate', size, 'first-contact');
    await expect(plate.getByTestId('meeting-greeting')).toBeVisible();
    await plate.getByTestId('meeting-continue').tap();
    await expect(plate).toHaveCount(0);

    // A first unit of its kind.
    v = await view(page);
    const faction = v.players.find((p) => p.id === v.me)!.faction;
    await stage(page, [blank(v, { title: 'Rifleman', unitIntro: { id: 'rifleman', kind: 'Rifleman', faction } })]);
    plate = await checkPlate(page, 'unit-intro', size, 'unit-intro');
    await sharpPainting(plate, size);
    await plate.getByTestId('unit-intro-continue').tap();
    await expect(plate).toHaveCount(0);

    // An aircraft has the longest rules: its last sentence is never cut.
    for (const [id, kind] of [['bomber', 'Bomber'], ['stealth-bomber', 'StealthBomber'], ['biplane', 'Biplane']] as const) {
      await stage(page, [blank(v, { title: kind, unitIntro: { id, kind, faction } })]);
      plate = await checkPlate(page, 'unit-intro', size, `unit-intro-${id}`);
      const lines = plate.locator('.m-plate-lines');
      await expect(lines).toContainText("Stays in a city's hangar.");
      expect(await lines.evaluate((el) => el.scrollHeight - el.clientHeight), `${kind}: every line shows`).toBeLessThanOrEqual(1);
      await plate.getByTestId('unit-intro-continue').tap();
      await expect(plate).toHaveCount(0);
    }

    // A veteran's name: Rename edits it in place, Continue selects it on the map.
    v = await view(page);
    const unit = v.units.find((u) => u.owner === v.me && u.military)!;
    const named: Event[] = [{ type: 'UnitNamed', unit: unit.id, owner: v.me, unit_kind: unit.kind, name: 'The Iron of Lucerne', deed: 'Destroyed', place: 'Lucerne', at: unit.pos }];
    await stage(page, namingMoments(named, v), named);
    plate = await checkPlate(page, 'naming-ceremony', size, 'naming');
    await sharpPainting(plate, size);
    await plate.getByTestId('naming-rename').tap();
    await expect(plate.getByTestId('naming-rename-input')).toBeFocused();
    await expect(filled(page)).resolves.toBe(1);
    await plate.getByTestId('naming-rename-save').tap();
    await plate.getByTestId('naming-continue').tap();
    await expect(plate).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toEqual({ kind: 'unit', id: unit.id });
  });

  test('a new Age is a score check that fits whole, with How to win while the advisor is new', async ({ page }) => {
    test.setTimeout(120_000);
    await boot(page, late(), { enabled: true, seen: ['welcome', 'report', 'howToWin'] });
    const v = await view(page);
    const events: Event[] = [{ type: 'AgeBegan', era: v.eras?.at(-1)?.era ?? 6, first: v.me }];
    const [check] = momentsForTurn(events, v.me, null, v).filter((m) => m.scoreCheck);
    // The fullest it gets: a rival holding its target and an older card whose price rose, with the advisor's note.
    // A possible state: Sparta holds 10 VP, so it leads and you stand second.
    const mine = check!.scoreCheck!.track.find((t) => t.pieces.some((p) => p.isMine))?.vp ?? 0;
    check!.scoreCheck!.standing = `You: ${mine} VP, 2nd of 8.`;
    check!.scoreCheck!.leader = 'Leader: Sparta, 10 VP.';
    check!.scoreCheck!.hold = 'Sparta holds 10 VP: it wins in 6 turns unless someone breaks the hold.';
    check!.scoreCheck!.board.unpaid = [{ era: 3, age: 'Medieval Age', name: 'Tribute', vp: 1, rule: 'Pay 760 Gold.', price: '760 Gold', was: '600 Gold', status: 'You have 468 of 760 Gold', ready: false, later: null }];
    await stage(page, [check!], events);
    const plate = await checkPlate(page, 'score-check', size, 'age');
    await expect(plate.getByTestId('age-risen')).toContainText('600 Gold');
    await expect(plate.getByTestId('score-coach')).toBeVisible();
    await expect(plate.locator('.m-vp-box')).not.toHaveCount(0);
    await expect(plate.getByTestId('age-new-card')).toBeVisible();
    await plate.locator('.m-plate-go').tap();
    await expect(plate).toHaveCount(0);
  });

  for (const f of ['swiss-win', 'rival-win'] as PostGameFixture[]) test(`the end of the game: ${f}`, async ({ page }) => {
    test.setTimeout(120_000);
    const { game, turn } = postGameSave(f);
    await boot(page, JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Player 1'], savedAt: new Date().toISOString(), game }), { enabled: false, seen: [] });
    // Stage the end the words describe: the recorded games were scored under older rules, so the winner is given
    // the target it held, in the standings and over its last ten turns of history.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((v) => {
        const won = v.standings.find((t) => t.team === v.winner)!;
        const lead = won.members[0]!;
        const empires = v.history!.empires.map((e, id) => id !== lead ? e : { ...e, vp: e.vp.map((x, i) => (i >= e.vp.length - 10 ? x + won.target - won.vp : x)) });
        return { ...v, standings: v.standings.map((t) => (t === won ? { ...t, vp: t.target } : t)), history: { ...v.history!, empires } };
      }) });
    });
    const plate = await checkPlate(page, 'end-plate', size, f === 'swiss-win' ? 'victory' : 'defeat');
    await expect(plate.locator('.m-podium li.first b')).toHaveText('10');
    if (f === 'rival-win') await expect(plate.getByTestId('end-finish')).not.toContainText('tied for 1st');
    await expect(plate.locator('h1')).toHaveText(f === 'swiss-win' ? 'Victory' : /wins?$/);
    await expect(plate.getByTestId('end-reason')).toBeVisible();
    await expect(plate.getByTestId('end-podium').locator('li')).toHaveCount(3);
    // The winner stands first, even on a tie with you.
    await expect(plate.locator('.m-podium li.first small')).toHaveText(f === 'swiss-win' ? 'You' : 'Celts');
    const podium = await plate.locator('.m-podium li').evaluateAll((lis) => lis.map((li) => [li.querySelector('small')!.textContent!.replace(/\u00a0/g, ' '), li.querySelector('b')!.textContent]));
    const endTurn = (await plate.locator('.m-plate-kick').textContent())!.match(/^Turn \d+/)?.[0];
    await plate.getByTestId('end-report').tap();
    const report = page.getByTestId('game-report');
    await expect(report).toBeVisible();
    // One number per empire: each podium VP is that empire's VP in the report.
    const standings = Object.fromEntries(await report.getByTestId('report-standings').locator('li').evaluateAll((lis) => lis.map((li) => [li.querySelector('p b')!.textContent, li.querySelector('.m-gr-vp b')!.textContent])));
    for (const [name, vp] of podium) expect(standings[name!], `${name} VP`).toBe(vp);
    for (const part of ['summary', 'time', 'battles']) {
      await report.locator(`[data-part="${part}"]`).tap();
      expect(await report.locator('.m-gr-body').evaluate((el) => el.scrollTop), 'a new part starts at its top').toBe(0);
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
      expect(await filled(page)).toBe(1);
      await page.screenshot({ path: path.join(out, `report-${part}-${f}-${size.width}x${size.height}.png`) });
      // The game ends on one turn: the plate's and the charts'.
      if (part === 'time') await expect(report.getByTestId('report-chart').locator('figcaption span').last()).toHaveText(endTurn!);
      if (part === 'summary') {
        await report.getByTestId('report-story').locator('li').last().scrollIntoViewIfNeeded();
        await page.screenshot({ path: path.join(out, `report-story-${f}-${size.width}x${size.height}.png`) });
      }
    }
    await report.getByRole('button', { name: 'Back to the result' }).tap();
    await expect(plate).toBeVisible();
    // The map names the same turn. The won game's save has a unit selected, whose tray stands over the turn button.
    await plate.getByTestId('end-map').tap();
    if (f === 'swiss-win') await page.getByRole('button', { name: 'Close Field Cannon' }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText(endTurn!.replace('Turn ', ''));
  });
});
