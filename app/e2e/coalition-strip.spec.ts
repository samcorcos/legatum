// The coalition strip under a runaway leader's row in the Victory race: once a rival leads the next team by 3 VP, its row
// says so and offers one action, "Declare War and join", which declares War and offers an Alliance to every
// empire already at War with it in one confirmation, and pledges to the coalition pact (rules 97). With nobody to ally
// with, Join the coalition is the pledge alone. Staged on a real turn-20 save (render only: standings, one War and the
// pact the core would show against that leader).
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Event, Order, PlayerView } from '../src/types';
import { test, expect } from './fixtures';
import { seedSave, readSaveFile } from './autosave';
import { momentsForTurn } from '../src/celebrate/moments';
import { expectGameTurn, showMoment } from './tour/helpers';
import { openRivals } from './rivalsDrawer';

type GameWindow = Window & { legatum: typeof useGame };
const save = () => readSaveFile('p892-alliance-loop-t20.current.legatum.gz');
const SHOTS = process.env.COALITION_SHOTS;

async function open(page: Page) {
  await seedSave(page, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expectGameTurn(page, 20, 90_000);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Stage the race: `leader` on 5 VP, everyone else on 2, and `enemy` (one you may offer an Alliance) at War with the leader. */
async function stage(page: Page) {
  return page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    const allianceTo = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason);
    const canDeclare = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'DeclareWar' && a.order.against === t && !a.blocked_reason);
    const others = v.standings.map((x) => x.team).filter((t) => t !== v.team);
    const leader = others.find((t) => canDeclare(t) && others.some((e) => e !== t && allianceTo(e)))!;
    const enemy = others.find((e) => e !== leader && allianceTo(e))!;
    v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...others])];
    v.diplomacy.relations = v.diplomacy.relations.map((r) => ((r.a === leader && r.b === enemy) || (r.a === enemy && r.b === leader) ? { ...r, state: 'War' as const } : r));
    v.diplomacy.pact = { target: leader, members: [], strength: 0, target_strength: 900, launch_percent: 100 };
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    return { leader, enemy };
  });
}

const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] as Order[]; });

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`joining the coalition against a runaway leader at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await open(page);
    const { leader, enemy } = await stage(page);
    await openRivals(page);
    const strip = page.getByTestId('coalition-strip');
    await expect(strip).toContainText('lead the race by 3 VP.');
    await expect(strip).toContainText('already at War with them.');
    // The strip sits right under the leader's row.
    await expect(page.locator(`.rivals [data-rival-team="${leader}"] + [data-testid="coalition-strip"]`)).toHaveCount(1);
    const join = strip.getByTestId('join-coalition');
    await expect(join).toHaveText('Declare War and join');
    await expect(join).toBeInViewport();
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-01-strip.png` });
    await join.click();
    const plate = page.getByTestId('war-takeover');
    await page.waitForTimeout(800); // let the plate's entrance finish before the shot
    await expect(plate.getByTestId('war-alliance-offer')).toContainText(/^You also offer .+ an Alliance/);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-02-confirm.png` });
    await page.getByRole('button', { name: /^Declare War and offer (an Alliance|Alliances)$/ }).click();
    const queued = await orders(page);
    expect(queued.some((o) => o.type === 'DeclareWar' && o.against === leader)).toBe(true);
    expect(queued.some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === enemy)).toBe(true);
    expect(queued.filter((o) => o.type === 'Coalition')).toEqual([{ type: 'Coalition', against: leader, join: true }]);
    // Joined: the button gives way to the queued orders, each with its own Cancel, and the ally's row says so too.
    await expect(strip.getByTestId('join-coalition')).toHaveCount(0);
    await expect(strip.getByTestId('coalition-queued-war')).toBeVisible();
    await expect(strip.getByTestId('coalition-queued-alliance')).toBeVisible();
    await openRivals(page);
    await expect(page.locator(`.rivals [data-rival-team="${enemy}"]`)).toContainText('Alliance offered');
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-03-queued.png` });
    // With the table closed the coalition card cancels the War, and This Turn doesn't show a second Cancel for it (#5029).
    await page.getByTestId('leader-ribbon-toggle').first().click();
    await expect(page.locator('.lr-coalition-card').getByTestId('coalition-queued-war')).toBeVisible();
    await expect(page.locator('.lr-coalition-card').getByTestId('coalition-queued-war').getByRole('button', { name: 'Cancel War', exact: true })).toBeInViewport({ ratio: 1 });
    // You can click it over at least 24 px of height, though it is one line of text.
    const cancel = page.locator('.lr-coalition-card').getByTestId('coalition-queued-war').getByRole('button');
    expect(await cancel.evaluate((el) => {
      const r = el.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
      return [-12, 0, 11.9].every((dy) => document.elementFromPoint(x, y + dy) === el);
    })).toBe(true);
    await expect(page.getByTestId('war-queued')).toHaveCount(0);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-04-one-cancel.png` });
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`the pact shows no army of an empire you haven't met at ${width}x${height} (#4644)`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await open(page);
  const { leader, enemy } = await stage(page);
  // You, an empire you know and one you have not met; then the leader itself unmet.
  const pledge = (unmetLeader: boolean) => page.evaluate(({ leader, enemy, unmetLeader }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]!);
    const stranger = v.standings.map((x) => x.team).find((t) => ![v.team, leader, enemy].includes(t))!;
    const hidden = unmetLeader ? leader : stranger;
    v.diplomacy.met = v.standings.map((x) => x.team).filter((t) => t !== hidden);
    v.diplomacy.relations = v.diplomacy.relations.filter((r) => r.a !== hidden && r.b !== hidden);
    const part = (team: number, army: number, reach: number) => ({ team, army, reach, counted: true, points: (army * reach) / 100, ...(reach < 100 ? { distance: 12 } : {}) });
    const parts = [part(v.team, 520, 100), part(enemy, 600, 50), ...(unmetLeader ? [] : [part(stranger, 7776, 50)])];
    v.diplomacy.pact = { target: leader, members: parts.map((p) => p.team), strength: parts.reduce((n, p) => n + p.points, 0), target_strength: 8888, launch_percent: 100, parts };
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, { leader, enemy, unmetLeader });
  await openRivals(page);
  const line = page.getByTestId('coalition-pact');
  const tip = page.locator('.tip-bubble:visible');
  for (const unmetLeader of [false, true]) {
    await page.mouse.move(5, height / 2);
    await pledge(unmetLeader);
    await expect(line).toContainText(unmetLeader ? "You haven't met the leader. Its army strength is unknown." : "at least 820\u00a0of\u00a08,888. You haven't met every member.");
    await line.locator('.rv-coalition-tip').hover();
    await expect(tip).toContainText(unmetLeader ? "You haven't met the leader, so its army strength is unknown." : "Only army points from members you've met are shown.");
    await expect(tip).not.toContainText(unmetLeader ? /8,888|Total|tiles/ : /7,776|3,888|4,708|Total/);
    // Every row has its value, so no name is drawn as one.
    await expect(tip.locator('.bd-row > span:last-child')).toHaveText(unmetLeader ? ['520', '600'] : ['520', '300', '?']);
    const box = (await tip.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${width}-unmet-${unmetLeader ? 'leader' : 'member'}.png` });
  }
});

test('the advisor points at Join the coalition the first time it appears', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  // Registered after `open`'s script, so it wins on reload: the advisor is on and everything else is already learned.
  await page.addInitScript(() => {
    const seen = ['welcome', 'report', 'howToWin', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy', 'deals', 'quickTrade', 'egyptGrow', 'pillage', 'breachWalls', 'harrying'];
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen }));
  });
  await page.reload();
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 90_000 });
  await stage(page);
  // No incoming offer waiting (an urgent decision comes before one-time lessons), nothing selected.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, diplomacy: { ...v.diplomacy, proposals: [] } } : v)), selection: null });
  });
  await expect(page.getByText(/^Join the coalition against /).first()).toBeVisible();
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/1440x900-04-advisor.png` });
});

/** Stage a rival 2 VP from winning with two empires at War with it whom you may offer an Alliance. */
// gate-allow: part of the name stageNear, not the removed tip
async function stageNear(page: Page) {
  return page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    const allianceTo = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason);
    const canDeclare = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'DeclareWar' && a.order.against === t && !a.blocked_reason);
    const others = v.standings.map((x) => x.team).filter((t) => t !== v.team);
    const leader = others.find((t) => canDeclare(t) && others.filter((e) => e !== t && allianceTo(e)).length >= 2)!;
    const [custom, fresh] = others.filter((e) => e !== leader && allianceTo(e));
    v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 8 : 2, fought: true }));
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...others])];
    const enemies = [custom, fresh];
    v.diplomacy.relations = v.diplomacy.relations.map((r) => (enemies.some((e) => (r.a === leader && r.b === e) || (r.a === e && r.b === leader)) ? { ...r, state: 'War' as const } : r));
    v.diplomacy.proposals = [];
    v.diplomacy.pact = { target: leader, members: [], strength: 0, target_strength: 900, launch_percent: 100 };
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    return { leader, custom, fresh };
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`the War plate says a shared upkeep waiver once at ${width}x${height}`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await open(page);
  // gate-allow: part of the name stageNear, not the removed tip
  const { leader, custom, fresh } = await stageNear(page);
  await page.evaluate(({ leader, allies }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]!);
    v.diplomacy.upkeep_waivers = allies.map((t) => [t, leader]);
    s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)), warPrompt: { seat: s.seat, view: v, unit: null, target: null, team: leader, allies } });
  }, { leader, allies: [custom, fresh] });
  const waiver = page.getByTestId('war-alliance-waiver');
  await expect(page.getByTestId('war-alliance-offer')).toHaveCount(2);
  // gate-allow: the upkeep's words, not the removed '+ Gold a turn' button
  await expect(waiver).toHaveText(/^No upkeep for now: you or those empires are at War with .+\. Later, each Alliance costs \d+ Gold a turn\.$/);
  await expect(page.getByTestId('war-alliance-offer').first()).not.toContainText('none for now');
  await page.waitForTimeout(800); // let the plate's entrance finish before the shot
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${width}-war-plate-waiver.png` });
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`already at War, the strip says a shared waiver once, until every Alliance is offered at ${width}x${height}`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await open(page);
  // gate-allow: part of the name stageNear, not the removed tip
  const { leader, custom, fresh } = await stageNear(page);
  await page.evaluate(({ leader, allies }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]!);
    v.diplomacy.relations = v.diplomacy.relations.map((r) => ((r.a === leader && r.b === v.team) || (r.a === v.team && r.b === leader) ? { ...r, state: 'War' as const } : r));
    v.diplomacy.upkeep_waivers = allies.map((t) => [t, leader]);
    s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, { leader, allies: [custom, fresh] });
  await openRivals(page);
  const strip = page.getByTestId('coalition-strip');
  await expect(strip.locator('.rival-waiver')).toHaveCount(1);
  // The waiver gives the later price once, so no offer repeats it in red.
  // gate-allow: the upkeep's words, not the removed '+ Gold a turn' button
  await expect(strip.locator('.rival-waiver')).toContainText(/Later, each Alliance costs \d+ Gold a turn\.$/);
  await expect(strip.locator('.rival-cost')).toHaveCount(0);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${width}-strip-top.png` });
  const footer = page.getByTestId('leader-ribbon-popover').locator('.rivals-foot');
  const note = strip.locator('.rival-waiver');
  await expect(note).toBeInViewport({ ratio: 1 });
  expect(await note.evaluate((el) => el.getBoundingClientRect().bottom))
    .toBeLessThanOrEqual(await footer.evaluate((el) => el.getBoundingClientRect().top));
  await strip.locator('.rival-offer button').first().click();
  await expect(strip.locator('.rival-waiver')).toHaveCount(1);
  // The near-victory alarm offers the same Alliances: the headline alone says how close the rival is, and a queued offer
  // (it has no price line) stays in line with the other one.
  await page.evaluate((team) => (window as unknown as GameWindow).legatum.getState().set({ holdReopen: { team, vp: 8, target: 10, turnsNeeded: 10, near: true } }), leader);
  const alarm = page.getByTestId('alarm-screen');
  await expect(alarm.locator('h1')).toContainText('2 VP from victory');
  await expect(alarm.getByTestId('rival-win')).not.toContainText(' VP');
  const tops = await alarm.locator('.rival-offer button').evaluateAll((all) => all.map((b) => ({ x: b.getBoundingClientRect().left, y: Math.round(b.getBoundingClientRect().top) })));
  expect(tops).toHaveLength(2);
  if (tops[0]!.x !== tops[1]!.x) expect(tops[0]!.y).toBe(tops[1]!.y);
  await page.waitForTimeout(800); // let the alarm's entrance finish before the shot
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${width}-near-alarm.png` });
  await page.keyboard.press('Escape');
  await expect(alarm).toHaveCount(0);
  await strip.locator('.rival-offer button').nth(1).click();
  await expect(strip.locator('.rival-cost, .rival-waiver')).toHaveCount(0);
});

for (const mixed of [false, true]) test(`already at War, one waived Alliance offer${mixed ? ' beside a paid offer' : ''} says no upkeep for now`, async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await open(page);
  // gate-allow: part of the name stageNear, not the removed tip
  const { leader, custom, fresh } = await stageNear(page);
  await page.evaluate(({ leader, ally, other, mixed }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]!);
    v.diplomacy.relations = v.diplomacy.relations.map((r) => ((r.a === leader && r.b === v.team) || (r.a === v.team && r.b === leader) ? { ...r, state: 'War' as const } : r));
    if (!mixed) v.diplomacy.actions = v.diplomacy.actions.filter((a) => !(a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === other));
    v.diplomacy.upkeep_waivers = [[ally, leader]];
    s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, { leader, ally: custom, other: fresh, mixed });
  await openRivals(page);
  const strip = page.getByTestId('coalition-strip');
  await expect(strip.locator('.rival-offer')).toHaveCount(mixed ? 2 : 1);
  // gate-allow: the upkeep's words, not the removed '+ Gold a turn' button
  await expect(strip.locator('.rival-waiver')).toHaveText(/^No upkeep for now: one of you is at War with .+\. Later, the Alliance costs \d+ Gold a turn\.$/);
  await expect(strip.locator('.rival-cost')).toHaveCount(mixed ? 1 : 0);
  if (mixed) {
    await expect(strip.locator('.rival-offer:has(.rival-waiver) .rival-cost')).toHaveCount(0);
    await expect(strip.locator('.rival-cost')).toContainText(/Gold a turn/);
  }
  await expect(strip).not.toContainText('none for now');
  // Centred, so the panel's fixed Diplomacy foot doesn't cover it in the picture.
  await strip.locator('.rival-waiver').evaluate((note) => note.scrollIntoView({ block: 'center' }));
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/1000-strip-${mixed ? 'mixed' : 'one'}-waiver.png` });
});

test('joining from the near-victory alarm keeps an Alliance offer you already set', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  // gate-allow: part of the name stageNear, not the removed tip
  const { leader, custom, fresh } = await stageNear(page);
  // An Alliance offer with the player's own terms is already queued to one of the leader's enemies.
  const terms = { type: 'ProposeTreaty' as const, to: custom, kind: 'Alliance' as const, gold: 7 };
  await page.evaluate(({ terms, leader }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    store.setState({ orders: s.orders.map((o, i) => (i === s.seat ? [...o, terms] : o)), holdReopen: { team: leader, vp: 8, target: 10, turnsNeeded: 10, near: true } });
  }, { terms, leader });
  const screen = page.getByTestId('alarm-screen');
  await expect(screen).toBeVisible();
  const primary = screen.getByRole('button', { name: /^(Declare War and join|Join the coalition)/ });
  await expect(primary).toBeVisible();
  await primary.click();
  // The plate offers an Alliance only to the empire with no offer queued yet.
  await expect(page.getByTestId('war-takeover').getByTestId('war-alliance-offer')).toHaveCount(1);
  await page.getByRole('button', { name: /^Declare War and offer an Alliance$/ }).click();
  const queued = await orders(page);
  expect(queued.some((o) => o.type === 'DeclareWar' && o.against === leader)).toBe(true);
  expect(queued.some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === fresh)).toBe(true);
  const kept = queued.filter((o) => o.type === 'ProposeTreaty' && o.to === custom);
  expect(kept).toEqual([expect.objectContaining({ kind: 'Alliance', gold: 7 })]);
  expect(queued.filter((o) => o.type === 'Coalition')).toEqual([{ type: 'Coalition', against: leader, join: true }]);
});

test('with nobody to ally with, Join the coalition is a pledge and declaring War stays separate', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await open(page);
  const { leader } = await stage(page);
  // Nobody is at War with the leader yet: no Alliance to offer alongside a declaration.
  await page.evaluate((leader) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    v.diplomacy.relations = v.diplomacy.relations.map((r) => (r.a === leader || r.b === leader) && r.state === 'War' ? { ...r, state: 'Peace' as const } : r);
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, leader);
  const strip = page.getByTestId('coalition-strip');
  const pledge = strip.getByTestId('pledge-coalition');
  await expect(pledge).toHaveText('Join the coalition');
  await expect(strip.getByTestId('join-coalition')).toHaveText(/^Declare War on /);
  await pledge.click();
  const queued = await orders(page);
  expect(queued.filter((o) => o.type === 'Coalition')).toEqual([{ type: 'Coalition', against: leader, join: true }]);
  expect(queued.some((o) => o.type === 'DeclareWar')).toBe(false);
  await expect(strip.getByTestId('coalition-queued-pledge')).toContainText('Joining the coalition');
});

test('the War declared row says when the War starts', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  const { leader } = await stage(page);
  await page.getByTestId('coalition-strip').getByTestId('join-coalition').click();
  await page.getByRole('button', { name: /^Declare War and offer (an Alliance|Alliances)$/ }).click();
  await openRivals(page);
  const chip = page.locator(`.rivals [data-rival-team="${leader}"] .rv-rel.declared`);
  const tip = page.locator('[role="tooltip"]');
  await chip.hover();
  await expect(tip.filter({ hasText: 'Your declaration of War.' })).toContainText(/Your declaration of War\. It starts this turn\./);
  // A declaration that starts later (breaking a treaty first) names its turn.
  const later = await page.evaluate((leader) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    v.diplomacy.actions = v.diplomacy.actions.map((a) => (a.order.type === 'DeclareWar' && a.order.against === leader ? { ...a, effective_turn: v.turn + 1 } : a));
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    return v.turn + 1;
  }, leader);
  await page.mouse.move(5, 5);
  await chip.hover();
  await expect(tip.filter({ hasText: 'Your declaration of War.' })).toContainText(`It starts on turn ${later}.`);
});

for (const width of [1000, 900, 720]) for (const [waived, gold, twin] of [[true, 0], [false, 0], [true, 250], [false, 250, true]] as const) test(`the Alliance card shows its whole upkeep line with eight empires at ${width}x600 (${waived ? 'waived' : 'due'}${gold ? ', with deal Gold' : ''}${twin ? ' and a shared people' : ''})`, async ({ page }) => {
  await page.setViewportSize({ width, height: 600 });
  await open(page);
  const v = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!; });
  // The longest name that must fit on one line.
  const other = v.players.find((p) => p.faction === 'Switzerland')!.team;
  // The longest price, as the engine would quote it when the smaller empire has twelve cities.
  v.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === other)!.upkeep = 12;
  // Two empires of one people: the title takes a second line ("Switzerland · AI 7").
  if (twin) v.players.find((p) => p.team !== v.team && p.team !== other)!.faction = 'Switzerland';
  if (waived) v.diplomacy.upkeep_waivers = [[other, v.standings.map((s) => s.team).find((t) => t !== v.team && t !== other)!]];
  const events: Event[] = [{ type: 'ProposalAccepted', effective_turn: v.turn, proposal: { id: 3, from: v.team, to: other, proposer: v.me, kind: 'Alliance', created_turn: v.turn - 2, respond_by: v.turn - 1, relation_version: 0 } },
    ...(gold ? [{ type: 'GoldGiven', from: v.me, to: v.players.find((p) => p.team === other)!.id, amount: gold } as Event] : [])];
  const moments = momentsForTurn(events, v.me, null, v);
  const report = { turn: v.turn - 1, hash: '', events: [events], moments: [moments], alarms: [[]], lines: [[]] };
  await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [], reportOpen: false }), report);
  await showMoment(page, moments[0]!.title);
  const card = page.locator('.moment-card', { hasText: 'Alliance with' }), line = card.getByTestId('moment-treaty-upkeep');
  await expect(line).toHaveText(waived ? 'No upkeep for now' : 'Upkeep −12 Gold a turn');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${width}-alliance-card-${waived ? 'waived' : 'due'}${gold ? '-gold' : ''}.png` });
  const cut = await card.locator('.moment-body').evaluate((el) => el.scrollHeight - el.clientHeight);
  expect(cut, 'nothing on the card is cut off').toBeLessThanOrEqual(1);
});
