import { expect, it } from 'vitest';
import { hexEq, neighbors, tileIndex } from '../hex';
import { siegeCover, siegeTier } from '../combat';
import { wallsLine } from '../ui/forecastWarnings';
import { coreFixture } from './coreFixture';
import { blankMap, createState, FixtureClient, makeStandardSetup, parseSave, spawnUnit, stateFromCore } from './fixtureEngine';
import { settlementScores } from '../settlement';
import { viewFromFixture } from './fixtureEngine';
import { settleLensFixture } from './settleLensFixture';
import { siegeUnitsFixture } from './siegeUnitsFixture';

it('stages three core-ranked settlement sites and two visible wonders', () => {
  const scene = settleLensFixture();
  const view = viewFromFixture(scene.fixture, 0);
  const settler = view.units.find((u) => u.id === scene.settler)!;
  const scores = settlementScores(view, settler, []);
  expect(scores.map((s) => s.rank).filter((rank) => rank !== null).sort()).toEqual([1, 2, 3]);
  expect(scores.find((s) => hexEq(s.pos, scene.rich))?.band).toBe('Exceptional');
  expect(view.tiles.filter((t) => t.wonder).map((t) => t.wonder)).toEqual(expect.arrayContaining(['Uluru', 'MountFuji']));
  expect(view.tiles[tileIndex(scene.rich, view.width, view.height)].explored).toBe(true);
});

it('keeps the staged Siege flags in the core view', () => {
  const scene = siegeUnitsFixture();
  const view = scene.client.view(0);
  expect(view.units.find((u) => u.id === scene.spear)?.siege).toBe(true);
  expect(view.units.find((u) => u.id === scene.archer)?.siege).toBe(true);
  expect(view.units.find((u) => u.id === scene.bare)?.siege).not.toBe(true);
});

it('an Industrial unit covers Walls IV with built-in Siege', () => {
  const scene = siegeUnitsFixture('Metallurgy');
  const f = scene.client.debugState();
  f.cities[1].wallsLevel = 4;
  const rifle = spawnUnit(f, 0, 'Rifleman', neighbors(scene.cityAt).find((h) => !f.units.some((u) => hexEq(u.pos, h)) && f.terrain[tileIndex(h, f.width, f.height)] !== 'Ocean')!, false);
  scene.client.load(coreFixture(f));
  const view = scene.client.view(0);
  const card = view.units.find((u) => u.id === rifle.id)!;
  expect(card.siege).not.toBe(true);
  expect(card.siege_offer ?? null).toBeNull();
  expect(siegeCover('Rifleman', false, view.research.known)).toBe(4);
  const forecast = scene.client.forecast(0, rifle.id, scene.cityAt, 'Melee')!;
  expect(forecast.walls).toMatchObject({ tier: 4, covered: 4, percent: 100, built_in: true });
  expect(wallsLine(forecast, 'Athens', 'Rifleman', siegeTier(view.research.known))).toEqual({ text: "Level IV Walls: built-in Siege does full damage to them.", tone: 'good' });
  // A bare Spearman beside it is still halved.
  const bare = scene.client.forecast(0, scene.bare, scene.cityAt, 'Melee');
  if (bare?.walls) expect(bare.walls.built_in).toBeUndefined();
});

it('keeps built world wonders when a save becomes an editable fixture', () => {
  const state = createState(makeStandardSetup('1', 'Athens', 'India', 'A', 'B'));
  const wonders: NonNullable<typeof state.landmark> = Array(state.terrain.length).fill(null);
  wonders[4] = { building: 'GreatLibrary', city: 1, of: 0 };
  wonders[9] = { building: 'GrandCanal', city: 1, of: 0 };
  state.landmark = wonders;
  const client = new FixtureClient();
  client.load(coreFixture(state));
  // An edit sends the editable copy back to the engine.
  client.debugState().players[0].gold += 1;
  client.view(0);
  expect((JSON.parse(client.save()) as { map: { tiles: { landmark?: unknown }[] } }).map.tiles.map((t) => t.landmark ?? null)).toEqual(wonders);
});

/** Every value of a save by its path. The replay archive is left out: the core refuses
 *  one that no longer matches an edited game, so the fixture drops it. */
function values(save: string): Map<string, string> {
  const out = new Map<string, string>();
  const walk = (v: unknown, path: string) => {
    if (v && typeof v === 'object' && Object.keys(v).length) for (const [k, x] of Object.entries(v)) walk(x, `${path}.${k}`);
    else out.set(path, JSON.stringify(v));
  };
  walk({ ...parseSave(save), archive: null }, '');
  return out;
}

it('keeps every value of a played game when its save becomes an editable fixture', async () => {
  const setup = makeStandardSetup('5', 'Athens', 'India', 'A', 'B');
  // The fixture names a level for every seat (see `coreFixture`).
  setup.players = setup.players.map((p) => ({ ...p, difficulty: p.difficulty ?? 'Hard' }));
  const game = new FixtureClient(), back = new FixtureClient();
  await game.newGame(setup);
  for (let turn = 0; turn < 100; turn++) {
    game.endTurn({});
    if (turn >= 59 && game.save().includes('"terrain_improvement"')) break;
  }
  const played = game.save();
  // Compared as the core writes it, so a default the fixture writes out equals one the save leaves out.
  back.load(coreFixture(stateFromCore(played)));
  const a = values(played), b = values(back.save());
  expect([...new Set([...a.keys(), ...b.keys()])].filter((k) => a.get(k) !== b.get(k)).map((k) => `${k}: ${a.get(k)} became ${b.get(k)}`)).toEqual([]);
  // The game must hold what used to be lost, or the comparison proves nothing.
  for (const field of ['river', 'terrain_improvement', 'wonders_discovered', 'power_history', 'created_turn']) expect([...a.keys()].some((k) => k.split('.').includes(field)), field).toBe(true);
});

it('keeps a field it has never heard of, wherever a later version adds it', () => {
  const raw = JSON.parse(coreFixture(createState(makeStandardSetup('7', 'Athens', 'India', 'A', 'B'))));
  const spots = (s: typeof raw) => {
    // The last empire plays alone: a team's members share one memory in the fixture.
    const empire = s.players.at(-1), memory = empire.tile_memory.find((t: { city: unknown } | null) => t?.city);
    return { game: s, map: s.map, tile: s.map.tiles[5], empire, city: Object.values(s.cities)[0], unit: Object.values(s.units)[0], 'remembered tile': memory, 'remembered city': memory.city } as Record<string, { added_later?: unknown }>;
  };
  for (const [name, spot] of Object.entries(spots(raw))) spot.added_later = { name };
  const back = spots(JSON.parse(coreFixture(stateFromCore(JSON.stringify(raw)))));
  for (const [name, spot] of Object.entries(back)) expect(spot.added_later, name).toEqual({ name });
  // Whole numbers too large for JavaScript come back digit for digit.
  for (const big of ['18446744073709551615', '-9007199254740992']) {
    expect(coreFixture(stateFromCore(JSON.stringify(raw).replace('"added_later":{"name":"game"}', `"added_later":${big}`)))).toContain(`"added_later":${big}`);
  }
});

it('keeps a tile an ally showed you remembered but not explored', () => {
  const state = createState(makeStandardSetup('7', 'Athens', 'India', 'A', 'B'));
  const shown = state.players[0].explored.indexOf(1);
  state.players[0].explored[shown] = 0;
  const back = stateFromCore(coreFixture(state));
  expect(back.players[0].explored).toEqual(state.players[0].explored);
  expect(back.knownTerrain![state.players[0].team][shown]).toBe(1);
});

it('leaves nothing of the generated world on a blank map', () => {
  const state = createState(makeStandardSetup('7', 'Athens', 'India', 'A', 'B')), at = state.cities[0].pos;
  const i = tileIndex(at, state.width, state.height);
  state.improved![i] = 1;
  state.land![i] = { ...state.land![i], terrain_improvement: 'Farm' };
  const played = stateFromCore(coreFixture(state));
  expect(Object.keys(played.knownCities![played.players[0].team])).not.toEqual([]);
  expect(played.land!.some((t) => t.river)).toBe(true);
  blankMap(played, 'Plains');
  const blank = JSON.parse(coreFixture(played));
  expect(blank.history).toBeUndefined();
  for (const field of ['river', 'improved', 'terrain_improvement']) expect(blank.map.tiles.some((t: Record<string, unknown>) => t[field]), field).toBe(false);
  for (const p of blank.players) expect(p.tile_memory.some((t: { city: unknown; improved?: boolean } | null) => t?.city || t?.improved)).toBe(false);
});
