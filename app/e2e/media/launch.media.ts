// The README and launch clips, filmed from the running game with its 3D map: 2560x1440, 60 fps, one file each in MEDIA_OUT.
//   docs/media/src/refresh.sh                     films everything and remakes docs/media
//   MEDIA_ONLY=land,battle docs/media/src/refresh.sh   only those
// Every clip starts from a committed save of a real game, or from a new one, and the engine resolves every fight. What a shot
// stages on top (armies mustered at a front, a worn-down city, earlier or later technology) is written in the clip itself.
// Each has about a second to spare at both ends for the cut, and keeps its action in the middle third for the tall version.
import type { Page } from '@playwright/test';
import { FACTIONS, FACTION_INFO, eraTechs } from '../../src/data';
import { setMapSeed } from '../mapSeed';
import { skipEraFilm } from '../turnActions';
import { Film, apart, atWar, centre, cityOf, clearField, load, move, muster, newGame, over, overAll, pagePoint, park, pause, rehearse, resolveTurn, save, state, test, until, wanted, war, watched, type Cam, type Game, type Hex, type Save, type W } from './stage';

const SAVES = 'app/e2e/saves/', WON = 'crates/wasm/tests/fixtures/saves/';
const EARLY = `${SAVES}p892-alliance-loop-t20.current.legatum.gz`;  // turn 20, eight empires with a town or two each
const MID = `${SAVES}sidebar-mid-t117.current.legatum.gz`;          // turn 117, the Swiss seat
const LATE = `${SAVES}p892-race-panel-t203.current.legatum.gz`;     // the same game at turn 203: 38 cities, eight empires

const clip = (name: string, fn: (page: Page) => Promise<void>) => test(name, async ({ page }) => {
  test.skip(!wanted(name));
  test.setTimeout(3_600_000);
  await fn(page);
});
const each = (x: any): any[] => (Array.isArray(x) ? x : Object.values(x));
/** Gives an empire every technology up to an era, which its towns and what they fire then show. */
const advance = (g: Game, player: number, era: number) => {
  const p = g.players[player];
  for (let e = 0; e <= era; e++) for (const t of eraTechs(e)) if (!p.techs.includes(t)) p.techs.push(t);
};

// ---- the map alone ----

/** One slow move over a place where nobody fights. */
async function flight(page: Page, name: string, s: Save, a: Cam, b: Cam, frames: number, ends = 0.35) {
  await load(page, s);
  const path = move(a, b, frames, ends);
  await rehearse(page, path, frames, true);
  const film = await Film.start(page, name, true);
  await film.frames(frames, path);
  await film.stop();
}

/** The living world, turn 142 of a game between AI empires: low over the woods and the river mouth to the walled town of Alesia and its farms. The borders are left out. */
clip('land', (page) => watched(page, 'land', { save: `${SAVES}media-alesia-t142.current.legatum.gz`, at: { q: 13, r: 27 }, plain: true, frames: 600, ends: 0.8,
  from: { zoom: 4.3, lean: 22, turn: -64, dx: 1.6, dy: 0.2 }, to: { zoom: 3.7, lean: 26, turn: -46, dx: -0.9, dy: -0.6 } }));

/** From one city out to the whole map of eight empires. */
clip('world', (page) => flight(page, 'world', save(LATE),
  over({ q: 16, r: 16 }, { zoom: 2.1, lean: 30, turn: 12 }, 0, 0.3), over({ q: 16, r: 16 }, { zoom: 0.34, lean: 62, turn: 0 }), 540, 0.08));

/** One city through four ages, under one camera. The first and the last are staged from the real middle and late game. */
const GROWN: Hex = { q: 9, r: 23 };
const first = (g: Game) => {
  // The founding: a small town and its first fields, before the roads and every other town.
  const home = cityOf(g, GROWN), ids = new Set(each(g.cities).filter((c) => c !== home).map((c) => c.id));
  for (const c of each(g.cities)) if (apart(c.pos, GROWN) <= 6 && c !== home) { c.population = 1; c.buildings = []; }
  Object.assign(home, { population: 2, buildings: [], production_queue: [] });
  for (const t of g.map.tiles) { delete t.road; if (t.improved && !ids.has(t.city)) delete t.improved; }
  const early = new Set(eraTechs(0));
  g.players[0].techs = g.players[0].techs.filter((t: any) => early.has(t));
};
for (const [name, file, patch] of [
  ['growth-a', MID, first],
  ['growth-b', MID, undefined],
  ['growth-c', LATE, undefined],
  ['growth-d', LATE, (g: Game) => { advance(g, 0, 6); cityOf(g, GROWN).population = 22; }],
] as const) clip(name, (page) => flight(page, name, save(file, { patch }),
  over(GROWN, { zoom: 1.75, lean: 34, turn: 8 }, 0, 0.2), over(GROWN, { zoom: 1.95, lean: 32, turn: 8 }, 0, 0.1), 330, 1));

/** A turn of fighting that the engine resolves, filmed to the end of its playback (at most `most` frames). */
async function fight(page: Page, name: string, s: Save, at: Hex, reach: number, look: { from: Omit<Cam, 'x' | 'y'>; to: Omit<Cam, 'x' | 'y'> }, most: number, extra?: (page: Page) => Promise<any[]>) {
  await load(page, s);
  const plan = await war(page, at, reach), more = extra ? await extra(page) : [];
  const spots = [...plan.targets, ...plan.targets, ...plan.at];
  console.log(name, 'orders', JSON.stringify([...plan.orders, ...more]));
  if (!spots.length && !more.length) throw new Error(`${name}: nobody can attack here`);
  const a = overAll(spots.length ? spots : [at], look.from), b = overAll(spots.length ? spots : [at], look.to), path = move(a, b, most, 0.6);
  await rehearse(page, path, most, true);
  const ms = await resolveTurn(page, s.turn, [...plan.orders, ...more]);
  const frames = Math.min(most, Math.ceil(ms / 1000 * 60) + 60);
  console.log(name, 'playback', ms, 'ms,', frames, 'frames');
  const film = await Film.start(page, name, true);
  // A second of peace first, for the cut: the clock has stopped just before the first shot.
  await film.frames(frames, move(a, b, frames, 0.6));
  await film.stop();
}

/** Turn 178 of a game between AI empires: cavalry overruns the howitzers before a town. Two turns, as the engine fought them, with the borders left out. */
clip('battle', (page) => watched(page, 'battle', { save: `${SAVES}media-front-t178.current.legatum.gz`, at: { q: 13, r: 19 }, turns: 2, plain: true, frames: 460, ends: 0.8,
  from: { zoom: 3, lean: 27, turn: 44, dx: -1.3, dy: -0.6 }, to: { zoom: 3.6, lean: 24, turn: 58, dx: -1.8, dy: -0.6 } }));

/** Cannon at the walls of Ajmer, already breached and nearly beaten, then the assault that takes it. */
clip('siege', (page) => fight(page, 'siege', save(LATE, { seat: 7, patch: (g) => {
  const at = { q: 16, r: 16 };
  clearField(g, at, 2);
  Object.assign(cityOf(g, at), { hp: 45, walls_damage: 1000 });
  muster(g, 7, at, ['Musketman', 'Musketman', 'Cuirassier'], { from: 1, side: 70, wide: 100 });
  muster(g, 7, at, ['FieldCannon', 'FieldCannon', 'FieldCannon'], { from: 2, side: 80, wide: 90 });
  muster(g, 2, at, ['Musketman', 'Crossbowman'], { from: 1, side: -110 });
} }), { q: 16, r: 16 }, 3, { from: { zoom: 1.9, lean: 33, turn: 14 }, to: { zoom: 2.3, lean: 29, turn: 2 } }, 480));

/** The same ground a century on: tanks, rockets and bombers. No committed save has a large late war, so this one is staged. */
clip('air', (page) => fight(page, 'air', save(LATE, { seat: 7, patch: (g) => {
  const at = { q: 17, r: 18 }, base = cityOf(g, { q: 20, r: 15 });
  for (const p of [2, 7]) advance(g, p, 6);
  clearField(g, at, 4);
  muster(g, 2, at, ['Tank', 'Infantry', 'Infantry', 'Artillery', 'Infantry'], { from: 1, side: -100 });
  muster(g, 7, at, ['Tank', 'Tank', 'Infantry', 'Tank', 'Artillery'], { from: 1, side: 80 });
  for (const kind of ['Bomber', 'Bomber', 'Fighter']) g.aircraft.push({ id: g.next_unit_id++, city: base.id, kind, hp: 100, promotions: [], xp: 0 });
} }), { q: 17, r: 18 }, 4, { from: { zoom: 1.7, lean: 34, turn: -10 }, to: { zoom: 2.05, lean: 30, turn: 6 } }, 420, (page) => page.evaluate((at) => {
  const s = (window as unknown as W).legatum.getState(), v = s.views[s.seat], d = (a: Hex, b: Hex) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
  const foes = v.units.filter((u: any) => u.owner === 2 && u.military && d(u.pos, at) <= 4);
  return (v.aircraft ?? []).filter((a: any) => a.kind === 'Bomber').map((a: any, i: number) => ({ type: 'AirStrike', plane: a.id, target: foes[i % foes.length].pos }));
}, { q: 17, r: 18 })));

/** Turn 20: spears, bows and riders before a young Sparta. */
clip('battle-ancient', (page) => fight(page, 'battle-ancient', save(EARLY, { seat: 0, patch: (g) => {
  const at = { q: 23, r: 11 };
  atWar(g, 0, 4);
  muster(g, 4, at, ['Spearman', 'Spearman', 'Archer', 'Spearman'], { from: 0, side: 60 });
  muster(g, 0, at, ['Spearman', 'Archer', 'Horseman', 'Spearman', 'Archer', 'Horseman'], { from: 1, side: -120 });
} }), { q: 23, r: 11 }, 4, { from: { zoom: 1.9, lean: 33, turn: 8 }, to: { zoom: 2.3, lean: 29, turn: -4 } }, 420));

/** Muskets and field cannon on the green ground by Tara. */
clip('battle-gunpowder', (page) => fight(page, 'battle-gunpowder', save(LATE, { seat: 7, patch: (g) => {
  const at = { q: 30, r: 21 };
  atWar(g, 5, 7);
  clearField(g, at, 3);
  muster(g, 5, at, ['Musketman', 'Musketman', 'FieldCannon', 'Musketman'], { from: 1, side: -60, wide: 90 });
  muster(g, 7, at, ['Musketman', 'Musketman', 'FieldCannon', 'Cuirassier', 'FieldCannon'], { from: 1, side: 120, wide: 90 });
} }), { q: 30, r: 21 }, 4, { from: { zoom: 1.9, lean: 32, turn: -12 }, to: { zoom: 2.25, lean: 29, turn: 0 } }, 420));

// ---- with the interface ----

/** Sets the camera for a clip with the interface, and loads what it shows. Then the game has the camera again. */
async function setScene(page: Page, cam: Cam) {
  await rehearse(page, () => cam, 1, false);
  await park(page);
  await page.evaluate(() => (window as unknown as W).film.step(0, null));
}
const NORMAL = { zoom: 1.25, lean: 46, turn: 0 };

/** A new game: a Scout in training, every unit exploring, and the fog lifting over nine turns. */
clip('opening', async (page) => {
  await newGame(page, () => setMapSeed(page, '20261121'));
  const home = await state(page, (_s, v) => (v.cities.find((c: any) => c.owner === v.me) ?? v.units.find((u: any) => u.owner === v.me)).pos) as Hex;
  const explore = (first: boolean) => page.evaluate(({ first, tech }) => {
    const s = (window as unknown as W).legatum.getState(), v = s.views[s.seat], orders: any[] = [];
    const settler = v.units.find((u: any) => u.owner === v.me && u.kind === 'Settler');
    if (first && settler && !v.cities.some((c: any) => c.owner === v.me)) orders.push({ type: 'FoundCity', unit: settler.id });
    // A unit whose way was blocked stops exploring: send it out again, as a player would.
    for (const u of v.units) if (u.owner === v.me && (u.kind === 'Scout' || u.military) && !u.automation) orders.push({ type: 'SetAutomation', unit: u.id, automation: 'Explore' });
    const city = v.cities.find((c: any) => c.owner === v.me);
    if (city && !city.producing) orders.push({ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Scout' } });
    if (first) orders.push({ type: 'SetResearch', tech });
    return orders;
  }, { first, tech: eraTechs(0)[0] });
  const TURNS = 9, EACH = 62, path = move(over(home, { zoom: 1.75, lean: 36, turn: 0 }), over(home, { zoom: 0.95, lean: 50, turn: 0 }), 60 + TURNS * EACH, 0.2);
  let orders = await explore(true);
  await rehearse(page, path, 60 + TURNS * EACH, false);
  await park(page);
  const film = await Film.start(page, 'opening', false);
  let at = 0;
  const roll = async (n: number) => { const from = at; await film.frames(n, (i) => path(from + i)); at += n; };
  await roll(60);
  for (let turn = 1; turn <= TURNS; turn++) {
    await resolveTurn(page, turn, orders, false);
    await page.evaluate(() => { const { film, legatum } = window as unknown as W; film.freeze(); legatum.getState().select(null); });
    await roll(EACH);
    orders = await explore(false);
  }
  await film.still();
  await film.stop();
});

/** A city at turn 203: what it makes, and choosing what it builds next. */
clip('city', async (page) => {
  await load(page, save(LATE));
  const at = { q: 9, r: 23 };
  await setScene(page, over(at, { ...NORMAL, zoom: 1.6 }));
  const film = await Film.start(page, 'city', false);
  await film.frames(50);
  await film.glide(await pagePoint(page, at), 40);
  await film.press();
  await film.frames(70);
  // The first two things on offer: point at each long enough to read it, then choose the second.
  const offers = page.locator('.city-panel .production-choice button.prod').filter({ visible: true });
  for (let i = 0; i < Math.min(2, await offers.count()); i++) { await film.glide(await centre(offers.nth(i)), 34); await film.frames(45); }
  if (await offers.count()) await film.press();
  await film.frames(90);
  await film.still();
  await film.stop();
});

/** The forecast before an attack, then the attack itself. */
clip('forecast', async (page) => {
  const s = save(LATE, { seat: 7 });
  await load(page, s);
  const plan = await war(page), k = Math.max(0, plan.orders.findIndex((o) => o.type === 'MoveUnit'));
  const order = plan.orders[k], from = plan.at[k], to = plan.targets[k];
  if (!order) throw new Error('forecast: nobody can attack');
  const cam = overAll([from, to], { zoom: 2, lean: 40, turn: 0 });
  await setScene(page, cam);
  const film = await Film.start(page, 'forecast', false), hold = () => cam;
  await film.frames(45, hold);
  await film.glide(await pagePoint(page, from), 34, hold);
  await film.press();
  await page.evaluate((id) => (window as unknown as W).legatum.getState().select({ kind: 'unit', id }, true), order.unit);
  await film.frames(24, hold);
  await film.glide(await pagePoint(page, to), 34, hold);
  await film.frames(130, hold);
  await film.still();
  const ms = await resolveTurn(page, s.turn, [order]);
  await film.frames(Math.min(260, Math.ceil(ms / 1000 * 60) + 40), hold);
  await film.stop();
});

/** The last technology of an era comes in, and the new age takes over the screen. */
clip('era', async (page) => {
  const s = save(MID, { patch: (g) => {
    const p = g.players[0];
    let era = 0;
    while (eraTechs(era).length && eraTechs(era).every((t) => p.techs.includes(t))) era++;
    const todo = eraTechs(era).filter((t) => !p.techs.includes(t)), last = todo.pop();
    p.techs.push(...todo);
    Object.assign(p, { researching: last, research_queue: [last], science_stored: 100_000 });
  } });
  await load(page, s);
  await setScene(page, over({ q: 9, r: 23 }, NORMAL));
  await resolveTurn(page, s.turn, [], false);
  await until(page, 'the new era', async () => {
    if (await page.getByTestId('era-takeover').count()) return true;
    if (await page.locator('.promo-modal, .unit-intro, .moment-card').count()) await page.keyboard.press('Escape');
    return false;
  });
  await page.evaluate(() => (window as unknown as W).film.freezeAt('[data-testid="era-takeover"]', '[data-testid="era-cinematic"]'));
  await skipEraFilm(page).catch(() => undefined); // it asks for a moment to pass after the film, and the clock has stopped by then
  await until(page, 'the card of the new era', () => page.evaluate(() => (window as unknown as W).film.frozen));
  const film = await Film.start(page, 'era', false);
  await film.frames(420);
  await film.still();
  await film.stop();
});

/** Research at turn 203: compare what two technologies bring. */
clip('research', async (page) => {
  await load(page, save(LATE));
  await setScene(page, over({ q: 9, r: 23 }, NORMAL));
  const film = await Film.start(page, 'research', false);
  await film.frames(40);
  await film.glide(await centre(page.locator('.topbar .research-chip')), 36);
  await film.press();
  await film.frames(80);
  for (const tech of ['Electricity', 'Combustion']) {
    const card = page.getByTestId('tech-tree').locator(`.tree-node[data-tech="${tech}"]`);
    await card.evaluate((el) => el.scrollIntoView({ block: 'nearest', inline: 'nearest' }));
    await film.glide(await centre(card), 36);
    await film.press();
    await film.frames(85);
  }
  await film.still();
  await film.stop();
});

/** The save predates missions: those each empire has finished, and one the Swiss still have under way. */
const FINISHED: Record<number, number[]> = { 0: [1, 3, 4, 6], 1: [2, 3, 5], 2: [1, 2, 4, 5, 7], 3: [2, 4], 4: [1, 3, 6], 5: [2, 5], 6: [1, 2, 3, 6], 7: [1, 4, 5] };
const missions = (g: Game) => {
  for (const [p, keys] of Object.entries(FINISHED)) {
    const own = each(g.cities).filter((c) => c.owner === +p), record = (c: any) => ({ city: c.id, city_name: c.name, base_population: 1, counts: [] });
    g.players[+p].missions = Object.fromEntries(keys.map((key, i) => { const turn = 40 + 28 * i + 3 * +p; return [key, { ...record(own[i % own.length]), started: turn - 15, done: turn, scoring: true }]; }));
    if (+p === 0) g.players[0].missions[7] = { ...record(own[0]), base_population: own[0].population, started: 196, active: true };
  }
};
/** The public race: who leads, then every empire's points. */
clip('race', async (page) => {
  await load(page, save(LATE, { patch: missions }));
  await setScene(page, over({ q: 9, r: 23 }, NORMAL));
  const film = await Film.start(page, 'race', false);
  await film.frames(45);
  await film.glide(await centre(page.getByTestId('leader-ribbon').first().locator('.lr-track > *').first()), 36);
  await film.frames(75);
  await film.glide(await centre(page.getByTestId('leader-ribbon-ledger').first()), 30);
  await film.press();
  await film.frames(210);
  await film.still();
  await film.stop();
});

/** A rival answers our offer of an Alliance, and says why. The running game made and scored the answer. */
clip('diplomacy', async (page) => {
  await load(page, save(MID));
  const team = await state(page, (_s, v) => v.diplomacy.actions.find((a: any) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && !a.blocked_reason
    && !v.players.some((p: any) => p.team === a.order.to && p.faction === 'Switzerland'))?.order.to) as number | undefined;
  if (team === undefined) throw new Error('diplomacy: no empire can be offered an Alliance');
  await setScene(page, over({ q: 9, r: 23 }, NORMAL));
  const answered = () => state(page, (_s, v) => (v.diplomacy.replies ?? []).some((r: any) => r.proposal.from === v.team && r.effective_turn >= 117)) as Promise<boolean>;
  for (let turn = 117; !await answered(); turn++) {
    if (turn > 120) throw new Error('diplomacy: no scored answer came');
    await resolveTurn(page, turn, turn === 117 ? [{ type: 'ProposeTreaty', to: team, kind: 'Alliance' }] : [], false);
    await pause(3000);
  }
  await page.evaluate((team) => (window as unknown as W).legatum.getState().set({ diplomacyTeam: team }), team);
  await setScene(page, over({ q: 9, r: 23 }, NORMAL));
  const film = await Film.start(page, 'diplomacy', false);
  await film.frames(40);
  await film.glide(await centre(page.getByTestId('leader-ribbon-toggle').first()), 34);
  await film.press();
  await film.frames(24);
  const inbox = page.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).first();
  if (await inbox.isVisible()) { await film.glide(await centre(inbox), 30); await film.press(); }
  else await page.evaluate(() => (window as unknown as W).legatum.getState().set({ diplomacyOpen: true }));
  await film.frames(30);
  for (const part of [page.locator('.diplomatic-replies > summary'), page.locator('.diplomatic-replies article summary').first()]) {
    await part.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    await film.glide(await centre(part), 30);
    await film.press();
    await film.frames(14);
  }
  await film.frames(170);
  await film.still();
  await film.stop();
});

/** The people picker: all thirteen, each with its strengths and what they cost. */
clip('factions', async (page) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  await until(page, 'the picker', () => page.locator('dialog[open] .fs-gallery').isVisible());
  const option = (name: string) => page.locator('dialog[open]').getByRole('option', { name: new RegExp(`^${name}`) });
  // Each portrait once, so that none is still loading in the film.
  for (const f of FACTIONS) { await option(FACTION_INFO[f].name).click(); await pause(700); }
  await option(FACTION_INFO[FACTIONS[0]].name).click();
  await pause(1500);
  const film = await Film.start(page, 'factions', false);
  await film.frames(45);
  for (const f of FACTIONS.slice(1)) {
    await film.glide(await centre(option(FACTION_INFO[f].name)), 12);
    await film.press();
    await film.frames(28);
  }
  await film.frames(45);
  await film.still();
  await film.stop();
});

/** The game is won: the winner's screen, from a real finished game. */
clip('victory', async (page) => {
  await load(page, save(`${WON}postgame-swiss-win-t203.current.legatum`), true);
  const skip = page.locator('dialog.gameover .et-skip');
  await page.evaluate(() => (window as unknown as W).film.freezeAt('[data-testid="game-reveal"]'));
  await until(page, 'the winner\'s screen', async () => {
    if (await skip.isVisible()) await skip.click({ timeout: 1000 }).catch(() => undefined);
    return page.evaluate(() => (window as unknown as W).film.frozen);
  });
  const film = await Film.start(page, 'victory', false);
  await film.frames(450);
  await film.still();
  await film.stop();
});
