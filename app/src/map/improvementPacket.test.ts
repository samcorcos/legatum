import { expect, it } from 'vitest';
import { neighbors, tileIndex } from '../hex';
import { leaks } from '../test/surfaceAudit';
import type { Event, PlayerView } from '../types';
import { caravanPacket, fishPacket, improvementPacket, landmarkPacket, sitePacket } from './improvementPacket';
import { shutTiles } from './shutRoads';

const kinds = ['Farm', 'Pasture', 'Mine', 'Quarry', 'LumberMill', 'SaltpetreWorks', 'OilWell', 'QuartzMine'];
const land = () => ({
  me: 0, width: 8, height: 1, units: [], cities: [],
  tiles: kinds.map((kind) => ({ explored: true, visible: true, terrain: 'Grassland', owner: 0, improvement: { kind, upgraded: true, pillaged: false } })),
}) as unknown as PlayerView;
const tiles = (view: PlayerView) => improvementPacket(view).map((s) => s.tile);

it('sends every work in tile order and never reads a foreign upgrade', () => {
  const view = land();
  view.tiles[1].owner = 1;
  view.tiles[2].owner = null;
  for (const i of [1, 2]) Object.defineProperty(view.tiles[i].improvement!, 'upgraded', { get() { throw Error('foreign'); } });
  expect(improvementPacket(view)).toEqual(kinds.map((kind, tile) => ({ tile, kind, upgraded: tile !== 1 && tile !== 2, pillaged: false })));
});

it('keeps the works last seen on remembered land, with nothing about their level', () => {
  const view = land();
  for (const t of view.tiles) {
    t.visible = false;
    Object.defineProperty(t.improvement!, 'upgraded', { get() { throw Error('level'); } });
  }
  expect(improvementPacket(view)).toEqual(kinds.map((kind, tile) => ({ tile, kind, upgraded: false, pillaged: false })));
});

it('keeps a pillaged work and says so, in sight or as it was last seen', () => {
  const view = land();
  for (const i of [1, 6]) view.tiles[i].improvement!.pillaged = true;
  view.tiles[6].visible = false;
  expect(improvementPacket(view).filter((s) => s.pillaged)).toEqual([{ tile: 1, kind: 'Pasture', upgraded: true, pillaged: true }, { tile: 6, kind: 'OilWell', upgraded: false, pillaged: true }]);
});

it('leaves out unknown land, and the ground under a town or a camp in sight', () => {
  const view = land();
  view.tiles[0].explored = false;
  view.cities = [{ pos: { q: 3, r: 0 }, visible: true }, { pos: { q: 4, r: 0 }, visible: false }] as PlayerView['cities'];
  view.barbarian_camps = [{ pos: { q: 5, r: 0 }, visible: true }] as PlayerView['barbarian_camps'];
  expect(tiles(view)).toEqual([1, 2, 4, 6, 7]);
});

it('sends the camps and ruins of known land, in tile order, a camp over the ruin it stands on', () => {
  const view = land();
  for (const i of [1, 4, 6]) view.tiles[i].ruin = true;
  view.tiles[6].explored = false;
  view.barbarian_camps = [{ pos: { q: 4, r: 0 }, visible: true }, { pos: { q: 2, r: 0 }, visible: false }] as PlayerView['barbarian_camps'];
  expect(sitePacket(view)).toEqual([{ tile: 1, kind: 'Ruin' }, { tile: 2, kind: 'Camp' }, { tile: 4, kind: 'Camp' }]);
});

it('sends a Royal Tomb as far on as its public count, beside its city, and takes the field there away', () => {
  const at = { q: 4, r: 4 }, tile = tileIndex(neighbors(at)[0]!, 10, 10), goal = { of: 1, holder: 1, city: 3, at, name: 'Memphis' };
  const seen = (turns: number, standing = false, set: object = {}) => {
    const tiles = Array.from({ length: 100 }, (_, i) => ({ explored: true, visible: true, owner: 1, terrain: 'Desert', ...(i === tile && { improvement: { kind: 'Farm' }, ...set }) }));
    const view = { me: 0, width: 10, height: 10, tiles, units: [], players: [{ id: 0 }, { id: 1, tomb_work: true, tomb_turns: turns }], cities: [{ id: 3, owner: 1, pos: at }],
      royal_tombs: standing ? [goal] : [], tomb_sites: standing ? [] : [goal] } as unknown as PlayerView;
    const sites = sitePacket(view);
    expect(leaks(view, 'update_sites', [JSON.stringify([0, sites])])).toEqual([]);
    return { view, sites, fields: improvementPacket(view).length };
  };
  for (const [turns, kind] of [[2, 'TombStage1'], [7, 'TombStage2'], [12, 'TombStage3']] as const) expect(seen(turns)).toMatchObject({ sites: [{ tile, kind }], fields: 0 });
  expect(seen(0, true)).toMatchObject({ sites: [{ tile, kind: 'Tomb' }], fields: 0 });
  // Not begun, the land is as it was. On land this seat has not explored there is nothing.
  expect(seen(0)).toMatchObject({ sites: [], fields: 1 });
  expect(seen(7, false, { explored: false }).sites).toEqual([]);
  expect(seen(7, false, { ruin: true }).sites).toEqual([{ tile, kind: 'Ruin' }]);
  // The check itself finds one that is further on than the count, elsewhere, or not known to stand.
  const { view } = seen(7), told = (row: object) => leaks(view, 'update_sites', [JSON.stringify([0, [row]])]);
  for (const row of [{ tile, kind: 'TombStage3' }, { tile, kind: 'Tomb' }, { tile: 0, kind: 'TombStage2' }]) expect(told(row)).toHaveLength(1);
});

it('sends a finished wonder by its tile and name alone, also from land nobody has explored', () => {
  const view = land(), built = (building: string) => ({ building, city: 3, of: 1 }) as unknown as PlayerView['tiles'][number]['landmark'];
  Object.assign(view.tiles[2], { explored: false, visible: false, landmark: built('GrandCanal') });
  Object.assign(view.tiles[6], { visible: false, landmark: built('MaribDam') });
  const rows = landmarkPacket(view), told = (...rows: unknown[][]) => leaks(view, 'update_landmarks', [JSON.stringify([0, rows])]);
  expect(rows).toEqual([[2, 'GrandCanal'], [6, 'MaribDam']]);
  expect(told(...rows)).toEqual([]);
  // The check itself finds another wonder, another tile, and anything said of the land.
  for (const row of [[2, 'MaribDam'], [3, 'GrandCanal'], [2, 'GrandCanal', 'Desert']]) expect(told(row)).toHaveLength(1);
});

it('sends a wonder being built with its stage, one row a tile, and leaves out Walls and what has not begun', () => {
  const view = land(), at = (q: number) => ({ q, r: 0 });
  const own = (id: number, q: number, building: string, done: number) => ({ id, owner: 0, pos: at(0), detail: { producing: { kind: 'Wonder', building, tile: at(q) }, production_stored: done, production_cost: 100 } });
  const cities = (...list: object[]) => Object.assign({ ...view }, { players: [], cities: list }) as PlayerView;
  const seen = cities(own(1, 5, 'GreatLibrary', 80), own(2, 4, 'Fab18', 5), { id: 3, owner: 1, pos: at(1), walls_building: true },
    { id: 4, owner: 1, pos: at(1), construction: { building: 'MaribDam', tile: at(2), progress: 400 } });
  view.tiles[2].explored = false;
  view.tiles[7].landmark = { building: 'GrandCanal', city: 3, of: 1 } as unknown as PlayerView['tiles'][number]['landmark'];
  const rows = landmarkPacket(seen), told = (rows: unknown[]) => leaks(seen, 'update_landmarks', [JSON.stringify([0, rows])]);
  expect(rows).toEqual([[2, 'MaribDam', 2], [5, 'GreatLibrary', 3], [7, 'GrandCanal']]);
  expect(told(rows)).toEqual([]);
  // The check itself finds one that is further on than the view says, and one told as finished.
  for (const row of [[2, 'MaribDam', 3], [2, 'MaribDam'], [4, 'Fab18', 1], [5, 'GreatLibrary', 3, 'Desert']]) expect(told([row]), String(row)).toHaveLength(1);
});

it('sends Fish in sight alone, and the audit catches any other', () => {
  const view = land();
  view.tiles.forEach((t) => { t.terrain = 'Coast'; t.resource = 'Fish'; });
  view.tiles[1].visible = false;
  Object.assign(view.tiles[2], { visible: false, explored: false });
  view.tiles[3].resource = null;
  view.tiles[4].resource = 'Iron';
  expect(fishPacket(view)).toEqual([0, 5, 6, 7]);
  expect(leaks(view, 'update_fish', [JSON.stringify([0, fishPacket(view)])])).toEqual([]);
  for (const tile of [1, 2, 3, 4]) expect(leaks(view, 'update_fish', [JSON.stringify([0, [tile]])]), `tile ${tile}`).not.toEqual([]);
});

it('sends a caravan only along roads the view has, and the audit catches any other', () => {
  const view = land(), road = { path: [0, 1, 2], load: 12, era: 0 };
  view.tiles.forEach((t) => { t.road = 0; });
  // The engine counts a hex's sides from the east, anticlockwise: 0 is east and 3 is west.
  view.tiles[0].road = 1; view.tiles[1].road = 1 | 1 << 3; view.tiles[2].road = 1 << 3;
  view.caravans = [road];
  const told = (rows: unknown[]) => leaks(view, 'update_caravans', [JSON.stringify([0, rows])]);
  expect(caravanPacket(view)).toEqual([road]);
  expect(told([road])).toEqual([]);
  expect(told([{ ...road, load: 30 }]), 'another load').toHaveLength(1);
  expect(told([{ ...road, city: 4 }]), 'more than its road and load').toHaveLength(1);
  const shut = (tile: number, events?: Event[]) => leaks(view, 'update_caravans', [JSON.stringify([0, [], [tile]])], undefined, { events });
  expect(shut(1), 'no fight there').toHaveLength(1);
  expect(shut(1, [{ type: 'Battle', at: { q: 1, r: 0 } } as Event])).toEqual([]);
  // Beside a fight only its town is closed, and an aircraft comes from a town that nobody attacks.
  const raid = { type: 'Battle', at: { q: 5, r: 0 }, attacker_at: { q: 1, r: 0 } };
  expect(shut(1, [raid as Event])).toEqual([]);
  expect(shut(1, [{ ...raid, air_strike: true } as Event]), 'the home of an aircraft').toHaveLength(1);
  view.tiles[2].explored = false;
  expect(told([road])).not.toEqual([]);
  expect(shut(2, [{ type: 'Battle', at: { q: 2, r: 0 } } as Event]), 'a fight in the dark').toHaveLength(1);
  expect(caravanPacket(view), 'not explored yet').toEqual([]);
  Object.assign(view.tiles[2], { explored: true });
  view.tiles[1].road = 1 << 3;
  expect(told([road])).not.toEqual([]);
  expect(caravanPacket(view), 'not laid yet').toEqual([]);
});

it('sends tech-diffusion routes as standard caravans across all eras, merges shared roads, and the audit catches any other', () => {
  const view = land(), way = { path: [0, 1], era: 4 };
  view.tiles.forEach((t) => { t.road = 0; });
  view.tiles[0].road = 1; view.tiles[1].road = 1 << 3;
  view.players = [0, 1].map((id) => ({ id, team: id, name: '', alive: true, faction: id ? 'Rome' : 'Athens' })) as unknown as PlayerView['players'];
  view.scholars = [{ ...way, from: 1, percent: 10 }];
  const told = (rows: unknown[]) => leaks(view, 'update_caravans', [JSON.stringify([0, rows])]);
  const row = { ...way, load: 1 };
  expect(caravanPacket(view)).toEqual([row]);
  expect(told([row])).toEqual([]);
  expect(told([{ ...row, percent: 10 }]), 'more than its road and load').toHaveLength(1);
  expect(told([{ ...row, scholar: [200, 40, 40] }]), 'retired scholar field').toHaveLength(1);
  // Shared road merges Food/Production and tech diffusion into one stream.
  view.caravans = [{ ...way, load: 4 }];
  expect(caravanPacket(view)).toEqual([{ ...way, load: 5 }]);
  expect(told([{ ...way, load: 5 }])).toEqual([]);
  expect(told([{ ...way, load: 4 }]), 'unmerged load').toHaveLength(1);
  view.caravans = [];
  view.diplomacy = { met: [], relations: [] } as unknown as PlayerView['diplomacy'];
  expect(told([row]), 'an empire not met').toHaveLength(1);
  // Later eras (lorries, semis) also send standard caravans with no Machine Age cutoff.
  view.diplomacy = { met: [0, 1], relations: [] } as unknown as PlayerView['diplomacy'];
  view.scholars[0].era = 5;
  expect(caravanPacket(view), 'an age of lorries').toEqual([{ path: [0, 1], era: 5, load: 1 }]);
});

it('lets an army close a town to caravans only if it is at War with the owner, and the audit catches any other', () => {
  const war = (a: number, b: number, more: object = {}) => ({ a, b, state: 'War', guarantee_until: 0, ...more });
  const shut = (soldier: object, relations: object[] = [war(0, 1)], more: object = {}) => {
    const view = Object.assign(land(), {
      team: 0, turn: 4, cities: [{ id: 1, owner: 0, pos: { q: 3, r: 0 } }],
      units: [{ id: 9, kind: 'Spearman', owner: 1, pos: { q: 4, r: 0 }, hp: 100, military: true, ...soldier }],
      players: [0, 1, 2].map((id) => ({ id, team: id, faction: ['Rome', 'Mongols', 'Celts'][id], era: 2 })),
      diplomacy: { met: [0, 1, 2], relations }, ...more,
    }) as unknown as PlayerView;
    // The rule itself agrees with the audit each time.
    const found = leaks(view, 'update_caravans', [JSON.stringify([0, [], [3]])]);
    expect(shutTiles(view, []), JSON.stringify([soldier, relations, more])).toEqual(found.length ? [] : [3]);
    return found.length;
  };
  expect(shut({}), 'at War').toBe(0);
  expect(shut({ owner: 255 }), 'barbarians').toBe(0);
  expect(shut({}, [], { diplomacy: undefined }), 'an old save, where all are at War').toBe(0);
  expect(shut({}, []), 'at Peace').toBe(1);
  expect(shut({}, [{ ...war(0, 1), state: 'Alliance' }]), 'an ally').toBe(1);
  expect(shut({}, [war(0, 1, { queued: true })]), 'a War only queued').toBe(1);
  expect(shut({ hp: 0 }), 'fallen').toBe(1);
  expect(shut({ military: false }), 'a Settler').toBe(1);
  expect(shut({ pos: { q: 5, r: 0 } }), 'two hexes away').toBe(1);
  expect(shut({ owner: 0 }), 'its own garrison').toBe(1);
  expect(shut({ pos: { q: 3, r: 0 } }), 'in the town, not beside it').toBe(1);
  const theirs = { cities: [{ id: 1, owner: 2, pos: { q: 3, r: 0 } }] };
  expect(shut({}, [war(1, 2)], theirs), 'two others at War').toBe(0);
  expect(shut({}, [war(1, 2)], { ...theirs, diplomacy: { met: [0, 1], relations: [war(1, 2)] } }), 'one of them not met').toBe(1);
  expect(shut({ owner: 255 }, [], theirs), 'barbarians beside the Celts').toBe(1);
});
