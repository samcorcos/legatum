import { describe, expect, it } from 'vitest';
import { buildCombatPlan, type CombatPlan } from './combatFx';
import { cityRow } from './cityOrigin';
import { improvementPacket, landmarkPacket, sitePacket } from './improvementPacket';
import { buildMomentPlan, ECON_MS, movesEnd } from './momentFx';
import { observerStepDelayMs } from '../observer';
import { playedBoard } from './playedBoard';
import { leaks } from '../test/surfaceAudit';
import { hexToPixel, tileIndex } from '../hex';
import { HEX_SIZE } from './grid';
import type { Event, Hex, PlayerView } from '../types';

const W = 20, H = 16, TOWN = { q: 6, r: 6 }, FIELD = { q: 7, r: 6 }, FAR = { q: 3, r: 9 };
const at = (h: Hex) => tileIndex(h, W, H);
type Change = { town?: object | null; tiles?: [Hex, object][]; units?: object[]; camps?: Hex[]; era?: number };
const view = ({ town = {}, tiles = [], units = [], camps = [], era = 2 }: Change = {}) => {
  const land = Array.from({ length: W * H }, () => ({ explored: true, visible: true, owner: null, ruin: false, terrain: 'Plains' }));
  for (const [h, t] of tiles) Object.assign(land[at(h)]!, t);
  return {
    me: 0, team: 0, width: W, height: H, tiles: land, units, aircraft: [], barbarian_camps: camps.map((pos) => ({ pos, visible: true })),
    players: [{ id: 0, team: 0, era, faction: 'Switzerland' }, { id: 2, team: 1, era: 1, faction: 'Mongols' }],
    cities: town ? [{ id: 4, owner: 2, pos: TOWN, name: 'Bern', population: 5, hp: 100, max_hp: 100, walls: true, walls_level: 1, walls_hp: 40, visible: true, ...town }] : [],
  } as unknown as PlayerView;
};
const fight = (more: Partial<CombatPlan>) => ({ volley: 1000, moves: new Map(), deaths: [], captures: [], breaches: [], hp: new Map(), ...more }) as unknown as CombatPlan;
const spot = (h: Hex) => hexToPixel(h, HEX_SIZE);
const town = (v: PlayerView) => v.cities.find((c) => c.id === 4);

describe('the board as far as the turn has played', () => {
  it('keeps a taken town as it was until the walls are breached and its taker is in', () => {
    const before = view(), after = view({ town: { owner: 0, population: 4, walls: false, walls_hp: 0 } });
    const plan = fight({ breaches: [{ city: 4, at: spot(TOWN), t: 700 }], captures: [{ city: 4, at: spot(TOWN), t: 2000, owner: 0, razed: false, orderedRaze: false }], hp: new Map([['c4', [{ t: -Infinity, hp: 100 }, { t: 900, hp: 0 }]]]) });
    const events = [{ type: 'CityCaptured', city: 4, from: 2, to: 0 }] as Event[];
    const board = playedBoard(events, before, after, 1000, plan, buildMomentPlan(events, before, after, 1000, () => 2000))!;
    expect(town(board.at(0))).toMatchObject({ owner: 2, population: 5, walls: true });
    expect(cityRow(board.at(0), town(board.at(0))!, at(TOWN))![5]).toBeGreaterThan(0);
    expect(town(board.at(700))).toMatchObject({ owner: 2, population: 5, walls: false });
    expect(town(board.at(2000))).toMatchObject({ owner: 2 });
    expect(board.at(board.total)).toBe(after);
    expect(board.total).toBeLessThan(2600);
    // The same object until something changes, so nothing is worked out twice.
    expect(board.at(10)).toBe(board.at(600));
    expect(board.at(10).tiles).toBe(after.tiles);
  });

  it('burns a town further only as the blows land', () => {
    const before = view({ town: { walls: false } }), after = view({ town: { walls: false, hp: 50 } }), blows = [[-Infinity, 100], [700, 99], [900, 60], [1100, 55], [1300, 30]].map(([t, hp]) => ({ t: t!, hp: hp! }));
    const board = playedBoard([], before, after, 1000, fight({ hp: new Map([['c4', blows]]) }), null)!;
    const burnt = (t: number) => cityRow(board.at(t), town(board.at(t))!, at(TOWN))![7];
    expect([0, 800, 900, 1200, 1300].map(burnt)).toEqual([0, 0, 2, 2, 3]);
    // Nothing is worked out for a blow that changes nothing.
    expect(board.at(0)).toBe(board.at(800));
    expect(board.at(900)).toBe(board.at(1200));
    expect(town(board.at(1300))!.hp).toBe(30);
    expect(board.at(board.total)).toBe(after);
  });

  it('keeps a razed town standing until it falls, and its people in it', () => {
    const before = view(), after = view({ town: null });
    const events = [{ type: 'CityRazed', city: 4, from: 2, by: 0, at: TOWN }] as Event[];
    const board = playedBoard(events, before, after, 1000, fight({ captures: [{ city: 4, at: spot(TOWN), t: 1500, owner: 0, razed: true, orderedRaze: false }] }), null)!;
    expect(town(board.at(1499))).toMatchObject({ owner: 2, visible: true });
    expect(board.at(1500)).toBe(after);
  });

  it('shows a new town with its founding, and its settler until then', () => {
    const settler = { id: 9, owner: 0, kind: 'Settler', pos: TOWN };
    const before = view({ town: null, units: [settler] }), after = view({ town: { owner: 0 } });
    const events = [{ type: 'CityFounded', city: 4, owner: 0, name: 'Bern', at: TOWN }] as Event[];
    const moments = buildMomentPlan(events, before, after, 300)!, board = playedBoard(events, before, after, 300, null, moments)!;
    expect([town(board.at(0)), board.at(0).units.map((u) => u.id)]).toEqual([undefined, [9]]);
    expect(board.at(moments.founds[0]!.t)).toMatchObject({ units: [], cities: [{ id: 4 }] });
  });

  it('holds growth, walls, fields, roads and a new age back until production', () => {
    const farm = { improvement: { kind: 'Farm' }, road: 65 };
    const before = view({ town: { owner: 0, walls: false } }), after = view({ town: { owner: 0, population: 9 }, tiles: [[FIELD, farm]], era: 3 });
    const events = [{ type: 'EraEntered', player: 0, era: 3, first: true }] as Event[];
    const board = playedBoard(events, before, after, 1000, null, buildMomentPlan(events, before, after, 1000))!;
    const early = board.at(1400);
    expect([town(early)!.population, town(early)!.walls, early.players[0]!.era, improvementPacket(early), early.tiles[at(FIELD)]!.road]).toEqual([5, false, 2, [], undefined]);
    expect(improvementPacket(board.at(board.total))).toHaveLength(1);
  });

  describe('what the turn built, and the fights (#4467)', () => {
    const blow = { type: 'Battle', attacker: 11, attacker_owner: 1, attacker_at: { q: 12, r: 3 }, defender: { kind: 'Unit', unit: 12, owner: 2 }, at: { q: 13, r: 3 }, damage_to_attacker: 5, damage_to_defender: 20, attacker_hp_after: 95, defender_hp_after: 80, ranged: false };
    const events = [blow, { type: 'CityFounded', city: 4, owner: 0, name: 'Bern', at: TOWN }] as unknown as Event[];
    const units = [{ id: 11, owner: 1, kind: 'Spearman', pos: blow.attacker_at, hp: 100, military: true }, { id: 12, owner: 2, kind: 'Spearman', pos: blow.at, hp: 100, military: true }];
    const farm = { improvement: { kind: 'Farm' }, road: 65 };
    const before = view({ town: null, units: [...units, { id: 9, owner: 0, kind: 'Settler', pos: TOWN }] }), after = view({ town: { owner: 0 }, tiles: [[FAR, farm]], units });
    const shown = (v: PlayerView) => [v.cities.length, improvementPacket(v).length, v.tiles[at(FAR)]!.road ?? 0, v.units.length - units.length];
    const stage = (plan: CombatPlan, watched = false) => playedBoard(events, before, after, movesEnd(plan, 0), plan, watched ? null : buildMomentPlan(events, before, after, movesEnd(plan, 0), undefined, plan.queue?.end))!;

    it('holds it all until your own fights end, and shows it all from that moment', () => {
      const ours = [{ ...blow, attacker_owner: 0 }, events[1]] as Event[], plan = buildCombatPlan(ours, before, after, { queue: true })!, end = plan.queue!.end, board = stage(plan);
      expect(shown(board.at(end - 1))).toEqual([0, 0, 0, 1]);
      expect(board.at(end)).toBe(after);
      expect(board.total).toBe(end);
    });

    it('waits for no fight of others, however long: you have control from the start', () => {
      expect(buildCombatPlan(events, before, after, { queue: true })!.queue).toBeUndefined();
      const plan = fight({ volley: 0, clashes: [{ t: 6000 }] as CombatPlan['clashes'], shots: [], loots: [], intercepts: [] }), start = movesEnd(plan, 0);
      expect(start).toBeLessThan(1000);
      for (const watched of [false, true]) expect(shown(stage(plan, watched).at(start + ECON_MS + 150))).toMatchObject({ 0: 1, 1: 1, 3: 0 });
    });

    it('is all there before an observer\'s autoplay moves on from a fight', () => {
      const plan = buildCombatPlan(events, before, after)!, board = stage(plan, true);
      for (const speed of [0.5, 1, 2, 4] as const) expect(observerStepDelayMs(speed, { start: 0, duration: 0, rate: 1, plan, moments: null }, 0, false)).toBeGreaterThanOrEqual(board.total);
    });
  });

  it.each([true, false])('keeps a wonder\'s works until it is finished, with its town in sight: %s', (visible) => {
    const works = (progress: number) => ({ building: 'MaribDam', tile: FIELD, stage: 3, progress }), tile = at(FIELD);
    const before = view({ town: { visible, construction: works(800) } }), after = view({ town: { visible, construction: null }, tiles: [[FIELD, { landmark: { building: 'MaribDam', owner: 2, city: 4 } }]] });
    const events = [{ type: 'ProductionCompleted', city: 4, owner: 2, item: { kind: 'Wonder', building: 'MaribDam', tile: FIELD } }] as Event[];
    const moments = buildMomentPlan(events, before, after, 1000)!, { t } = moments.builds.find((b) => b.wonder)!, board = playedBoard(events, before, after, 1000, null, moments)!;
    expect([0, t - 1, t].map((x) => landmarkPacket(board.at(x)))).toEqual([[[tile, 'MaribDam', 3]], [[tile, 'MaribDam', 3]], [[tile, 'MaribDam']]]);
    // Works that go on take their next stage in the same way, where the seat sees the town.
    if (!visible) return;
    const on = view({ town: { visible, construction: works(500) } }), step = buildMomentPlan([], on, before, 1000)!;
    const next = playedBoard([], on, before, 1000, null, step)!;
    expect([0, next.total].map((x) => landmarkPacket(next.at(x)))).toEqual([[[tile, 'MaribDam', 2]], [[tile, 'MaribDam', 3]]]);
  });

  it('keeps a burnt field, a cleared camp and a searched ruin until the unit has done it', () => {
    const before = view({ town: null, tiles: [[FIELD, { improvement: { kind: 'Farm' } }], [FAR, { ruin: true, visible: false }]], camps: [TOWN] });
    const after = view({ town: null, tiles: [[FIELD, { improvement: { kind: 'Farm', pillaged: true } }]] });
    const step = (h: Hex, t1: number) => [{ t0: t1 - 300, t1, path: [], from: spot(h), to: spot(h) }];
    const events = [{ type: 'TilePillaged', at: FIELD }, { type: 'BarbarianCampCleared', camp: 1, at: TOWN, by: 0, unit: 7, gold: 5 }, { type: 'RuinExplored', unit: 8, owner: 0, at: FAR }] as Event[];
    const board = playedBoard(events, before, after, 1800, fight({ moves: new Map([[7, step(TOWN, 1300)], [8, step(FAR, 1600)]]) }), null)!;
    const shown = (t: number) => [improvementPacket(board.at(t)).filter((w) => !w.pillaged).length, ...sitePacket(board.at(t)).map((s) => s.kind)];
    expect([1299, 1300, 1600, 1800].map(shown)).toEqual([[1, 'Camp', 'Ruin'], [1, 'Ruin'], [1], [0]]);
  });

  it('holds nothing this seat had not seen, and keeps the new view\'s darkness', () => {
    // A town and a field it only now sees again have no moment to wait for.
    const before = view({ town: { visible: false }, tiles: [[TOWN, { visible: false }], [FIELD, { visible: false }]] });
    const after = view({ town: { population: 9 }, tiles: [[FIELD, { improvement: { kind: 'Farm' } }]] });
    expect(playedBoard([], before, after, 1000, null, null)).toBeNull();
    // A razed town whose tile has gone dark is only remembered.
    const dark = view({ town: null, tiles: [[TOWN, { visible: false }]] });
    const board = playedBoard([{ type: 'CityRazed', city: 4, from: 2, by: 1, at: TOWN }] as Event[], view(), dark, 1000, null, null)!;
    expect(town(board.at(0))!.visible).toBe(false);
    // Another seat's view never enters.
    expect(playedBoard([], { ...view(), me: 2 }, after, 0, null, null)).toBeNull();
  });

  it('keeps the land of each lost town its owner\'s until that town falls, in sight or not, watched or played (#4453)', () => {
    const NEAR = { q: 2, r: 9 }, both = [[TOWN, FIELD], [FAR, NEAR]];
    const land = (owner: number, visible: boolean) => both.flatMap((hexes, i) => hexes.map((h): [Hex, object] => [h, { owner, visible: visible || i === 0 }]));
    const cities = (owner: number, visible: boolean) => [{ ...town(view())!, owner }, { ...town(view())!, id: 5, pos: FAR, owner, visible }];
    const before = { ...view({ tiles: land(0, true) }), cities: cities(0, true) } as PlayerView, after = { ...view({ tiles: land(2, false) }), cities: cities(2, false) } as PlayerView;
    const events = [4, 5].map((city) => ({ type: 'CityCaptured', city, from: 0, to: 2 })) as unknown as Event[];
    const falls = (first: number, second: number) => fight({ captures: [[TOWN, first], [FAR, second]].map(([h, t], i) => ({ city: 4 + i, at: spot(h as Hex), t, owner: 2, razed: false, orderedRaze: false })) as CombatPlan['captures'] });
    const plan = falls(2000, 7000), owners = (v: PlayerView) => [TOWN, FIELD, FAR, NEAR].map((h) => v.tiles[at(h)]!.owner);
    const moments = buildMomentPlan(events, before, after, 1000, (h) => h.q === TOWN.q ? 2000 : 7000);
    // An observer's playback has no moments.
    for (const m of [moments, null]) {
      const board = playedBoard(events, before, after, 1000, plan, m)!;
      expect([1999, 3000, 6999, 8000].map((t) => owners(board.at(t)))).toEqual([[0, 0, 0, 0], [2, 2, 0, 0], [2, 2, 0, 0], [2, 2, 2, 2]]);
    }
  });

  it('passes the upload check only while it plays', () => {
    const before = view({ tiles: [[FIELD, { improvement: { kind: 'Farm' } }]] }), after = view({ town: null });
    const farm = JSON.stringify([0, [{ tile: at(FIELD), kind: 'Farm', pillaged: false }]]), bern = JSON.stringify([0, [[at(TOWN), 4, 1, 1, 'Mongols', 1, 0, 0, [136, 136, 136], 5]]]);
    for (const [method, packet] of [['update_improvements', farm], ['update_cities', bern]] as const) {
      expect(leaks(after, method, [packet], before)).toEqual([]);
      expect(leaks(after, method, [packet])).toHaveLength(1);
    }
  });

  it('lets a unit fall only where this turn\'s own events say so', () => {
    const after = { ...view({ tiles: [[FAR, { visible: false }]] }), turn: 9 } as PlayerView;
    const fell = (at: Hex, more = {}) => [{ type: 'UnitDestroyed', unit: 7, owner: 2, unit_kind: 'Archer', at, ...more }] as Event[];
    const sent = (events?: Event[], row = {}) => leaks(after, 'update_units', [JSON.stringify([0, [{ id: 7, kind: 'Archer', faction: 'Mongols', ...row }]])], undefined, { events });
    expect(sent(fell(FIELD))).toEqual([]);
    expect(sent(fell(FIELD), { faction: null })).toEqual([]);
    // Nobody named it, or another one, or it fell out of sight. Nor may it tell more than the events do.
    for (const events of [undefined, [], fell(FIELD, { unit: 8 }), fell(FIELD, { unit_kind: 'Spearman' }), fell(FAR)]) expect(sent(events)).toHaveLength(1);
    for (const row of [{ faction: 'Switzerland' }, { gear: 'ladders' }]) expect(sent(fell(FIELD), row)).toHaveLength(1);
    // Its siege gear only if the seat saw it there the turn before.
    const had = (turn: number, siege: boolean, me = 0) => ({ ...view({ units: [{ id: 7, owner: 2, pos: FIELD, kind: 'Archer', hp: 100, military: true, siege }] }), turn, me }) as PlayerView;
    const geared = (gear: string, seen: PlayerView) => leaks(after, 'update_units', [JSON.stringify([0, [{ id: 7, kind: 'Archer', faction: 'Mongols', gear }]])], undefined, { events: fell(FIELD), seen });
    expect(geared('ladders', had(8, true))).toEqual([]);
    for (const [gear, seen] of [['ladders', had(8, false)], ['ladders', had(7, true)], ['ladders', had(8, true, 2)], ['trebuchet', had(8, true)]] as const) expect(geared(gear, seen)).toHaveLength(1);
  });

  it('lets a border follow the last owner only on land known in both views', () => {
    const NEXT = { q: 8, r: 6 }, east = (h: Hex) => Uint8Array.from({ length: W * H }, (_, i) => i === at(h) ? 1 : 0);
    const land = (turn: number, field: object, next: object) => ({ ...view({ town: null, tiles: [[FIELD, field], [NEXT, next]] }), turn }) as PlayerView;
    const sent = (after: PlayerView, last?: PlayerView) => leaks(after, 'update_borders', [east(FIELD)], undefined, { last });
    // Both hexes pass to 0. Between the two claims a line runs where neither view has one.
    const before = land(8, { owner: 2 }, { owner: 2 }), after = land(9, { owner: 0 }, { owner: 0 });
    expect(sent(after, before)).toEqual([]);
    expect(sent(after)).toHaveLength(1);
    // Land that was hidden, a view of an earlier turn or another seat's, and land that didn't change hands.
    expect(sent(after, land(8, { owner: 0 }, { owner: 2, explored: false }))).toHaveLength(1);
    for (const last of [{ ...before, turn: 7 }, { ...before, me: 2 }, land(8, { owner: 0 }, { owner: 0 })]) expect(sent(after, last as PlayerView)).toHaveLength(1);
    // No line on hidden land, whoever had it.
    expect(sent(land(9, { owner: 0, explored: false }, { owner: 0 }), before)).toHaveLength(1);
  });

  it('gives a town to its taker by the end of a real queue', () => {
    const unit = (id: number, owner: number, pos: Hex) => ({ id, owner, pos, kind: 'Swordsman', hp: 100, military: true, visible: true });
    const before = view({ town: { walls: false }, units: [unit(1, 0, FIELD)] }), after = view({ town: { owner: 0, walls: false }, units: [unit(1, 0, TOWN)] });
    const events = [{ type: 'UnitMoved', unit: 1, from: FIELD, to: TOWN, round: 0 }, { type: 'CityCaptured', city: 4, from: 2, to: 0 }] as unknown as Event[];
    const plan = buildCombatPlan(events, before, after, { queue: true })!;
    const board = playedBoard(events, before, after, movesEnd(plan, 490), plan, null)!;
    expect(town(board.at(0))!.owner).toBe(2);
    expect(board.at(plan.queue?.end ?? board.total)).toBe(after);
    expect(board.at(board.total)).toBe(after);
  });
});
