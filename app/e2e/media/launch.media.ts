// The README and launch clips, filmed from the running game with its 3D map: 2560x1440, 60 fps, one file each in MEDIA_OUT.
//   docs/media/src/refresh.sh                     films everything and remakes docs/media
//   MEDIA_ONLY=land,battle docs/media/src/refresh.sh   only those
// Every clip starts from a committed save of a real game between AI empires, or from a new game, and nothing on the map is
// staged or hidden: a clip may only leave out labels, borders, cards and the interface. The clips with panels hand one empire's
// seat to the player. Each has about a second to spare at both ends for the cut, and keeps its action in the middle third.
import type { Page } from '@playwright/test';
import { FACTIONS, FACTION_INFO, eraTechs } from '../../src/data';
import { choosePeople, setMapSeed } from '../mapSeed';
import { endPlanning, skipEraFilm } from '../turnActions';
import { Film, centre, command, load, move, newGame, nextTurn, noPopUps, over, pagePoint, park, pause, pictures, rehearse, resolveTurn, save, state, test, until, wanted, watched, type Cam, type Hex, type W } from './stage';

const SAVES = 'app/e2e/saves/media/';
const ROME = `${SAVES}media-rome-t115.current.legatum.gz`, CAPITAL: Hex = { q: 22, r: 24 };
const RISEN = `${SAVES}media-rome-t208.current.legatum.gz`;         // the same game at turn 208: Rome has 19 people

const clip = (name: string, fn: (page: Page) => Promise<void>) => test(name, async ({ page }) => {
  test.skip(!wanted(name));
  test.setTimeout(3_600_000);
  await fn(page);
});

// ---- the map alone ----

/** The living world, turn 142 of a game between AI empires: low over the woods and the river mouth to the walled town of Alesia and its farms. It starts when no caravan sets out or arrives (#4440). The borders are left out. */
clip('land', (page) => watched(page, 'land', { save: `${SAVES}media-alesia-t142.current.legatum.gz`, at: { q: 13, r: 27 }, plain: true, frames: 600, ends: 0.8, wait: 40,
  from: { zoom: 4.3, lean: 28, turn: -66, dx: 1.5, dy: 0.3 }, to: { zoom: 4.1, lean: 34, turn: -54, dx: -0.5, dy: 0.35 } }));

/**
 * Turn 210 of a game between AI empires: from Memphis on its river out to the whole map, with every empire's borders. No
 * caravan sets out or arrives near Memphis at that turn: they grow and shrink there (#4440).
 */
clip('world', (page) => watched(page, 'world', { save: `${SAVES}media-memphis-t210.current.legatum.gz`, at: { q: 14, r: 23 }, frames: 540, ends: 0.12,
  from: { zoom: 3.4, lean: 28, turn: -14 }, to: { zoom: 0.52, lean: 60, turn: 0, dx: -0.9, dy: -5.8 } }));

/** One city through four ages, under one camera: Rome in a game between AI empires, at turns 16, 124, 208 and 292. The caravans there drive through, so none grows or shrinks (#4440). */
for (const [name, turn] of [['growth-a', 16], ['growth-b', 124], ['growth-c', 208], ['growth-d', 292]] as const) clip(name, (page) => watched(page, name, {
  save: `${SAVES}media-rome-t${turn}.current.legatum.gz`, at: CAPITAL, plain: true, frames: 330, ends: 1,
  from: { zoom: 4.4, lean: 31, turn: -8, dx: 0.35, dy: -0.5 }, to: { zoom: 4.8, lean: 29, turn: 0, dx: 0.35, dy: -0.5 } }));

/** Turn 81 of a game between AI empires: Mongol horse archers and Aztec warriors fight for a town on the coast. Two turns, with the borders left out. */
clip('battle', (page) => watched(page, 'battle', { save: `${SAVES}media-coast-t81.current.legatum.gz`, at: { q: 22, r: 9 }, turns: 2, plain: true, frames: 580, ends: 0.8,
  from: { zoom: 5, lean: 24, turn: 0 }, to: { zoom: 5.7, lean: 21, turn: 14 } }));

/** Turn 178 of another: cavalry charges the howitzers before a town. */
clip('battle-cavalry', (page) => watched(page, 'battle-cavalry', { save: `${SAVES}media-front-t178.current.legatum.gz`, at: { q: 13, r: 19 }, turns: 2, plain: true, frames: 400, ends: 0.8,
  from: { zoom: 5.7, lean: 25, turn: 44, dx: -0.45, dy: -0.85 }, to: { zoom: 6.3, lean: 22, turn: 54, dx: -0.35, dy: -0.85 } }));

/**
 * Turns 282 and 283 of a game between AI empires, as two shots: tanks roll up to walled Tenochtitlan, the largest city that
 * falls in our games, and shell it, bomb it and take it. A turn starts with the town as the turn leaves it, so the walls go
 * in a single frame: that frame is left out, at the cut. The borders are left out.
 */
clip('siege', async (page) => {
  const at = { q: 20, r: 13 }, A = 230, B = 335, SKIP = 90;
  await load(page, save(`${SAVES}media-tenochtitlan-t282.current.legatum.gz`));
  await page.evaluate(() => (window as unknown as W).film.noBorders());
  const come = move(over(at, { zoom: 5.8, lean: 27, turn: 30 }, 0, -0.3), over(at, { zoom: 6.5, lean: 25, turn: 23 }, 0, -0.3), A, 0.8);
  const storm = move(over(at, { zoom: 7.2, lean: 24, turn: 2 }, -0.15, -0.4), over(at, { zoom: 8, lean: 21, turn: 14 }, -0.1, -0.45), B, 0.8);
  await rehearse(page, storm, B, true);
  await rehearse(page, come, A, true);
  // The turn's first second and a half, before anything happens here, is not filmed.
  await nextTurn(page);
  await page.evaluate(async ({ n, cam }) => { for (let i = 0; i < n; i++) await (window as unknown as W).film.step(1000 / 60, cam); }, { n: SKIP, cam: come(0) });
  const film = await Film.start(page, 'siege', true);
  await film.frames(A, come);
  await page.evaluate((cam) => (window as unknown as W).film.step(0, cam), storm(0));
  await nextTurn(page);
  await page.evaluate((cam) => (window as unknown as W).film.step(50, cam), storm(0));
  await film.frames(B, storm);
  await film.stop();
});

/** Turn 234 of a game between AI empires: seven tanks ring a city of glass towers and shell the rocket launcher that holds it, while bombers pass over. */
clip('air', (page) => watched(page, 'air', { save: `${SAVES}media-tanks-t234.current.legatum.gz`, at: { q: 21, r: 26 }, turns: 1, calm: 45, plain: true, frames: 390, ends: 0.8,
  from: { zoom: 4.3, lean: 25, turn: 0, dx: -0.25, dy: -0.95 }, to: { zoom: 5, lean: 23, turn: 12, dx: -0.2, dy: -0.8 } }));

/** Turn 44 of another: horsemen and spearmen meet in the open. Two turns. */
clip('battle-ancient', (page) => watched(page, 'battle-ancient', { save: `${SAVES}media-raid-t44.current.legatum.gz`, at: { q: 24, r: 18 }, turns: 2, plain: true, frames: 580, ends: 0.8,
  from: { zoom: 5, lean: 24, turn: 0 }, to: { zoom: 5.7, lean: 21, turn: 14 } }));

/** Turn 148 of another: cannon fire into a burning town, and a cataphract rides down its pikemen. It starts with the turn, whose first frame changes the town's houses. */
clip('battle-gunpowder', (page) => watched(page, 'battle-gunpowder', { save: `${SAVES}media-guns-t148.current.legatum.gz`, at: { q: 15, r: 10 }, turns: 1, calm: 0, plain: true, frames: 390, ends: 0.8,
  from: { zoom: 5.3, lean: 25, turn: 4, dx: 0.35, dy: 0.1 }, to: { zoom: 6, lean: 22, turn: 14, dx: 0.45, dy: 0.1 } }));

// ---- with the interface ----

/** Sets the camera for a clip with the interface, and loads what it shows. Then the game has the camera again. The card about the tile under the pointer is left out: it would cover the map. */
async function setScene(page: Page, cam: Cam) {
  await page.addStyleTag({ content: '.tilecard { display: none !important }' });
  await rehearse(page, () => cam, 1, false);
  await park(page);
  await page.evaluate(() => (window as unknown as W).film.step(0, null));
}
const NORMAL = { zoom: 1.25, lean: 46, turn: 0 };

/** A new game as Sparta: the first build, then ten turns of exploring while the fog lifts. The cards a turn opens are left out. */
clip('opening', async (page) => {
  await newGame(page, async () => { await setMapSeed(page, process.env.MEDIA_SEED ?? '1492'); await choosePeople(page, process.env.MEDIA_PEOPLE ?? 'Sparta'); });
  await noPopUps(page);
  const home = await state(page, (_s, v) => v.cities.find((c: any) => c.owner === v.me).pos) as Hex;
  // The orders a player would give besides the two that are filmed: research, a veteran's training, and units that explore.
  const plan = async (first = false) => command(page, await page.evaluate(({ first, techs }) => {
    const s = (window as unknown as W).legatum.getState(), v = s.views[s.seat], orders: any[] = [], city = v.cities.find((c: any) => c.owner === v.me);
    for (const u of v.units) if (u.owner === v.me) {
      if (!u.automation) orders.push({ type: 'SetAutomation', unit: u.id, automation: 'Explore' });
      if (u.promotion_choices) orders.push({ type: 'PromoteUnit', unit: u.id, perk: u.promotion_choices[0] });
    }
    if (first) orders.push({ type: 'SetResearchQueue', techs });
    else if (!city.producing) orders.push({ type: 'SetProductionQueue', city: city.id, queue: ['Scout', 'Spearman'].map((unit) => ({ kind: 'Unit', unit })) });
    return orders;
  }, { first, techs: eraTechs(0) }));
  const TURNS = 9, EACH = 48, LEAD = 104, n = LEAD + TURNS * (EACH + 5);
  const path = move(over(home, { zoom: 1.9, lean: 36, turn: -8 }), over(home, { zoom: 1.02, lean: 46, turn: 4 }), n, 0.4);
  await rehearse(page, path, n, false);
  await park(page);
  await plan(true);
  const film = await Film.start(page, 'opening', false), cta = page.locator('.turn-action-dock .cta').first();
  let at = 0;
  const cam = (i: number) => path(at + i), run = async (k: number, what: Promise<void>) => { await what; at += k; };
  await run(16, film.frames(16, cam));
  await run(34, film.glide(await centre(page.locator('.city-panel button.prod').filter({ hasText: 'Scout' }).first()), 34, cam));
  await run(5, film.press(cam));
  await run(10, film.frames(10, cam));
  await run(34, film.glide(await centre(cta), 34, cam));
  for (let turn = 1; turn <= TURNS; turn++) {
    await run(5, film.hold(cam));
    await nextTurn(page, () => film.release());
    await page.evaluate(() => (window as unknown as W).legatum.getState().select(null));
    await plan();
    await run(EACH, film.frames(EACH, cam));
  }
  await film.still();
  await film.stop();
});

/** Rome at turn 208 of a game between AI empires, handed to the player: what it makes, and choosing what it builds next. */
clip('city', async (page) => {
  await load(page, save(RISEN, { seat: 1 }));
  await setScene(page, over(CAPITAL, { zoom: 2.3, lean: 38, turn: 0 }, -0.45, -0.15));
  const film = await Film.start(page, 'city', false);
  await film.frames(40);
  await film.glide(await pagePoint(page, CAPITAL), 34);
  await film.press();
  await film.frames(45);
  // Down the panel to what the city can make: point at one, then choose another.
  const offer = (item: string) => page.locator(`.city-panel .production-choice button.prod`).filter({ hasText: item }).first();
  await film.glide({ x: 235, y: 470 }, 30);
  await film.scroll(offer('Mechanised Infantry'), 0.42, 50);
  await film.glide(await centre(offer('Mechanised Infantry')), 20);
  await film.frames(36);
  await film.glide(await centre(offer('Main Battle Tank')), 24);
  await film.frames(20);
  await film.press();
  await film.frames(80);
  await film.still();
  await film.stop();
});

/** Turn 81 of a game between AI empires, whose Mongols are handed to the player: the forecast of a charge, the order, and then the charge itself. */
clip('forecast', async (page) => {
  await load(page, save(`${SAVES}media-coast-t81.current.legatum.gz`, { seat: 0 }));
  const from: Hex = { q: 21, r: 10 }, to: Hex = { q: 22, r: 10 };
  const near = over(to, { zoom: 2.4, lean: 36, turn: 0 }, 0, -0.4), close = over(to, { zoom: 3.2, lean: 34, turn: 0 }, -0.2, -0.35);
  await noPopUps(page);
  await setScene(page, near);
  const film = await Film.start(page, 'forecast', false), hold = () => near;
  await film.frames(40, move({ ...near, zoom: 2.28 }, near, 40, 0.3));
  await film.glide(await pagePoint(page, from), 34, hold);
  await film.press(hold);
  await film.frames(24, hold);
  await film.glide(await pagePoint(page, to), 34, hold);
  await film.frames(96, hold);
  await film.still();
  await film.press(hold, 'right');
  await page.evaluate(() => (window as unknown as W).legatum.getState().select(null)); // the game goes on to the next unit, and its forecast
  await film.glide({ x: 800, y: 700 }, 30, hold);
  console.log('forecast orders', JSON.stringify(await state(page, (s) => s.orders?.[s.seat])));
  const ms = await nextTurn(page), n = Math.min(380, Math.ceil(ms / 1000 * 60) + 50);
  await film.frames(n, move(near, close, 230, 0));
  await film.stop();
});

/** Turn 115 of a game between AI empires, whose Rome is handed to the player: its last technology of the Renaissance comes in, and the Industrial era takes over the screen. */
clip('era', async (page) => {
  const s = save(ROME, { seat: 1 }), hold = over({ q: 22, r: 24 }, NORMAL);
  await load(page, s);
  await setScene(page, hold);
  const film = await Film.start(page, 'era', false);
  await film.frames(60, move({ ...hold, zoom: 1.12, y: hold.y - 30 }, hold, 60, 0.5));
  // The clock runs again while the turn resolves, and stops at the first frame of the new era's card.
  await resolveTurn(page, s.turn, [], false);
  await until(page, 'the new era', async () => {
    if (await page.getByTestId('era-takeover').count()) return true;
    if (await page.locator('.promo-modal, .unit-intro, .moment-card').count()) await page.keyboard.press('Escape');
    return false;
  });
  await page.evaluate(() => (window as unknown as W).film.freezeAt('[data-testid="era-takeover"]', '[data-testid="era-cinematic"]'));
  await skipEraFilm(page).catch(() => undefined); // it asks for a moment to pass after the film, and the clock has stopped by then
  await until(page, 'the card of the new era', () => page.evaluate(() => (window as unknown as W).film.frozen));
  await film.frames(360);
  await film.still();
  await film.stop();
});

/** Research at turn 124, as Rome: compare what two technologies of the Industrial era bring. */
clip('research', async (page) => {
  await load(page, save(`${SAVES}media-rome-t124.current.legatum.gz`, { seat: 1 }));
  await setScene(page, over(CAPITAL, NORMAL));
  const film = await Film.start(page, 'research', false);
  await film.frames(30);
  await film.glide(await centre(page.locator('.topbar .research-chip')), 32);
  await film.press();
  await film.frames(50);
  for (const tech of ['Rifling', 'SteamPower']) {
    const card = page.getByTestId('tech-tree').locator(`.tree-node[data-tech="${tech}"]`);
    await film.glide(await centre(card), 32);
    await film.press();
    await film.frames(80);
  }
  await film.still();
  await film.stop();
});

/** The public race at turn 220 of a close game between AI empires, whose Mongols are handed to the player: who leads, every empire's points, and what they are for. */
clip('race', async (page) => {
  await load(page, save(`${SAVES}media-race-t220.current.legatum.gz`, { seat: 2 }));
  const home = await state(page, (_s, v) => v.cities.filter((c: any) => c.owner === v.me).sort((a: any, b: any) => b.population - a.population)[0].pos) as Hex;
  await setScene(page, over(home, NORMAL));
  const film = await Film.start(page, 'race', false);
  await film.frames(36);
  await film.glide(await centre(page.getByTestId('leader-ribbon').first().locator('.lr-track > *').first()), 34);
  await film.frames(56);
  await film.glide(await centre(page.getByTestId('leader-ribbon-ledger').first()), 26);
  await film.press();
  await film.frames(66);
  const rows = page.locator('.sl-row-btn');
  await film.glide(await centre(rows.nth(1)), 36);
  await film.press();
  await film.frames(30);
  await film.glide(await centre(page.locator('.sl-goals li').filter({ hasText: 'Celts' }).first()), 40);
  await film.frames(70);
  await film.still();
  await film.stop();
});

/** Turn 115, as Rome: Egypt answers our offer of an Alliance, and says why. The running game made and scored the answer. */
clip('diplomacy', async (page) => {
  await load(page, save(ROME, { seat: 1 }));
  const team = await state(page, (_s, v) => v.players.find((p: any) => p.faction === 'Egypt').team) as number;
  await noPopUps(page);
  await setScene(page, over(CAPITAL, NORMAL));
  const answered = () => state(page, (_s, v) => (v.diplomacy.replies ?? []).some((r: any) => r.proposal.from === v.team && r.effective_turn >= 115)) as Promise<boolean>;
  for (let turn = 115; !await answered(); turn++) {
    if (turn > 118) throw new Error('diplomacy: no scored answer came');
    if (turn === 115) await command(page, [{ type: 'ProposeTreaty', to: team, kind: 'Alliance' }, { type: 'SetResearchQueue', techs: ['Banking', 'Industrialization', 'MilitaryScience', 'Rifling'] }]);
    await nextTurn(page);
  }
  await page.evaluate(async () => { for (let i = 0; i < 300; i++) await (window as unknown as W).film.step(50); }); // the fights of the last turn play out
  // The turns' cards and reports stay away, and the panel this clip is about comes back.
  await page.addStyleTag({ content: 'dialog.diplomacy-panel[open] { display: flex !important } dialog.diplomacy-panel::backdrop { display: block !important }' });
  await setScene(page, over(CAPITAL, NORMAL));
  const film = await Film.start(page, 'diplomacy', false);
  await film.frames(32);
  await film.glide(await centre(page.getByTestId(`leader-ribbon-team-${team}`)), 34);
  await film.press();
  await film.frames(34);
  const replies = page.locator('.diplomatic-replies'), why = replies.locator('article summary').first();
  await film.glide({ x: 640, y: 420 }, 24);
  await film.scroll(replies, 0.75, 44);
  if (!await why.isVisible()) { await film.glide(await centre(replies.locator('> summary')), 26); await film.press(); await film.frames(12); }
  await film.scroll(replies, 0.1, 30);
  await film.glide(await centre(why), 26);
  await film.press();
  await film.frames(12);
  await film.scroll(replies.locator('article details p').first(), 0.9, 30);
  await film.frames(115);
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
  film.ready = () => pictures(page);
  await film.frames(45);
  for (const f of FACTIONS.slice(1)) {
    await film.glide(await centre(option(FACTION_INFO[f].name)), 12);
    await film.press();
    await film.frames(22);
  }
  await film.frames(45);
  await film.still();
  await film.stop();
});

/** Rome wins a game between AI empires at turn 293: the player is given its seat for the last turn, ends it, and the winner's screen opens. */
clip('victory', async (page) => {
  await load(page, save(`${SAVES}media-rome-t292.current.legatum.gz`, { seat: 1 }));
  await page.evaluate(() => (window as unknown as W).film.freezeAt('[data-testid="game-reveal"]'));
  await endPlanning(page);
  const skip = page.locator('dialog.gameover .et-skip');
  await until(page, 'the winner\'s screen', async () => {
    if (await skip.isVisible()) await skip.click({ timeout: 1000 }).catch(() => undefined);
    return page.evaluate(() => (window as unknown as W).film.frozen);
  });
  await pictures(page);
  const film = await Film.start(page, 'victory', false);
  await film.frames(420);
  await film.still();
  await film.stop();
});
