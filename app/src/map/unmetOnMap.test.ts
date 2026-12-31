import { afterEach, describe, expect, it } from 'vitest';
import { hideUnmetLandmarks, unmetSeats, withDeclaredWars } from '../empires';
import { fromOffset } from '../hex';
import { playerColor, playerInk, setSeatFactions } from '../theme';
import type { PlayerView, UnitView } from '../types';
import { cityRing } from './cityArt';
import { cityRow } from './cityOrigin';
import { bannerSpec, factionsOnMap, ownerGlyph } from './render';
import { mapBorderColor, mapPlayerColor, MAP_STYLES } from './style';
import { TerrainCache } from './terrain';
import { unitPiece } from './unitModel';
import { sitesOf } from './constructionSites';
import { landmarkPacket } from './improvementPacket';
import { stationSites } from './yamRelayStation';

const GREY = '#888888';
const W = 8, H = 8;

/** Seat 0 (India) sees a walled Swiss city, seat 1's, on its own land. */
function view(met: number[], extra: Partial<PlayerView> = {}): PlayerView {
  const player = (id: number, faction: string) => ({ id, team: id, name: faction, faction, is_human: id === 0, alive: true, era: 1 });
  return {
    me: 0, team: 0, turn: 1, width: W, height: H, finished: false,
    players: [player(0, 'India'), player(1, 'Switzerland')],
    diplomacy: { met, relations: [], proposals: [] },
    tiles: Array.from({ length: W * H }, (_, i) => ({ explored: true, visible: false, terrain: 'Grassland', ruin: false, owner: i === 27 ? 1 : null, resource: null, improvement: null })),
    cities: [{ id: 7, owner: 1, name: 'Bern', pos: fromOffset(3, 3), population: 1, hp: 100, max_hp: 100, walls: true, walls_level: 1, visible: false, is_capital: false, detail: null }],
    units: [], ...extra,
  } as unknown as PlayerView;
}
const show = (v: PlayerView) => setSeatFactions(v.players.map((p) => p.faction), unmetSeats(v));

afterEach(() => setSeatFactions([]));

describe('an empire not met yet on the map', () => {
  it('wears grey everywhere, and its own colour once met', () => {
    show(view([]));
    for (const color of [mapPlayerColor(1), mapBorderColor(1)]) expect(color).toBe(GREY);
    expect([playerColor(1), playerInk(1)]).toEqual(['#888', '#888']);
    expect(mapPlayerColor(0)).not.toBe(GREY);
    show(view([1]));
    for (const color of [mapPlayerColor(1), mapBorderColor(1), playerColor(1)]) expect(color).not.toMatch(/^#888/);
  });

  it('is shown once at War with you, and when the game is over', () => {
    const war = { met: [], proposals: [], relations: [{ a: 0, b: 1, state: 'War', guarantee_until: 0 }] } as unknown as PlayerView['diplomacy'];
    expect([...unmetSeats(view([], { diplomacy: war }))]).toEqual([]);
    expect([...unmetSeats(view([], { finished: true }))]).toEqual([]);
    expect([...unmetSeats(view([]))]).toEqual([1]);
  });

  it('has no people for its emblem and figures until met', () => {
    expect(factionsOnMap(view([])).get(1)).toBeUndefined();
    expect(factionsOnMap(view([])).get(0)).toBe('India');
    expect(factionsOnMap(view([1])).get(1)).toBe('Switzerland');
    expect(ownerGlyph(factionsOnMap(view([])).get(1))).toBe('mark-invalid');
    expect(ownerGlyph('Switzerland')).toBe('glyph-switzerland');
  });

  it('shows its Alpine Redoubt only once met', () => {
    const marks = new TerrainCache(view([]), MAP_STYLES.atlas, 1, undefined, true) as unknown as { wallAt: Map<number, { bastion: boolean }>; update(v: PlayerView): void };
    const bastion = () => [...marks.wallAt.values()].map((w) => w.bastion);
    expect(bastion()).toEqual([false]);
    marks.update(view([1]));
    expect(bastion()).toEqual([true]);
  });

  it('grows inside an ordinary ring of Walls until met', () => {
    const ring = (met: number[]) => {
      const v = view(met);
      return cityRing(v, { ...v.cities[0], visible: true });
    };
    expect(ring([])).toMatch(/^ancient-walls/);
    expect(ring([1])).toMatch(/^renaissance-walls/);
  });

  it('hides the marks only its people can have until met (#2805)', () => {
    const mark = [{ of: 1, holder: 1, city: 7, at: fromOffset(3, 3), name: 'Bern' }];
    const landmarks = (met: number[], extra: Partial<PlayerView> = {}) => {
      const v = view(met, { colonias: mark, courier_halls: mark, ...extra } as Partial<PlayerView>);
      Object.assign(v.cities[0], { constantinople_walls: true });
      v.tiles[28].landmark = { building: 'YamRelayStation', city: 7, of: 1 };
      v.tiles[29].landmark = { building: 'GreatLibrary', city: 7, of: 1 };
      return v;
    };
    const drawn = (v: PlayerView) => {
      const spec = bannerSpec(v, v.cities[0], null, false);
      return { walls: cityRing(v, { ...v.cities[0], visible: true })?.split('-walls')[0], banner: !!spec.constantinople, goal: spec.goal?.icon ?? null,
        stations: stationSites(v).length, tiles: [28, 29].map((i) => v.tiles[i].landmark?.building ?? null) };
    };
    const hidden = { walls: 'ancient', banner: false, goal: null, stations: 0, tiles: [null, 'GreatLibrary'] };
    const shown = { walls: 'constantinople', banner: true, goal: 'goal-colonia', stations: 1, tiles: ['YamRelayStation', 'GreatLibrary'] };
    const before = landmarks([]);
    expect(drawn(before)).toEqual(shown);
    expect(drawn(hideUnmetLandmarks(before))).toEqual(hidden);
    expect(drawn(hideUnmetLandmarks(landmarks([1])))).toEqual(shown);
    expect(drawn(hideUnmetLandmarks(before, withDeclaredWars(before, [{ type: 'DeclareWar', against: 1 }])))).toEqual(shown);
    expect(drawn(hideUnmetLandmarks(landmarks([], { finished: true })))).toEqual(shown);
    // A Colonia you took from someone else scores for you, so it stays marked though you never met Rome.
    expect(hideUnmetLandmarks(landmarks([], { colonias: [{ ...mark[0], holder: 0 }] })).colonias).toHaveLength(1);
    // The turn's playback compares views, so the same view gives the same answer.
    const plain = view([]);
    expect(hideUnmetLandmarks(plain)).toBe(plain);
    expect(hideUnmetLandmarks(before)).toBe(hideUnmetLandmarks(before));
  });

  it('hides a Yam Relay Station being built until met, but never a wonder', () => {
    const building = (met: number[], kind: string) => {
      const v = view(met);
      Object.assign(v.cities[0], { construction: { building: kind, tile: fromOffset(4, 3), stage: 3, progress: 850 } });
      return hideUnmetLandmarks(v);
    };
    expect(sitesOf(building([], 'YamRelayStation'))).toEqual([]);
    expect(landmarkPacket(building([], 'YamRelayStation'))).toEqual(landmarkPacket(view([])));
    expect(sitesOf(building([1], 'YamRelayStation'))).toHaveLength(1);
    expect(sitesOf(building([], 'GreatLibrary'))).toHaveLength(1);
  });

  it('builds them as ordinary Walls until met', () => {
    const v = view([]);
    Object.assign(v.cities[0], { walls: false, constantinople_walls_stage: 2 });
    expect(hideUnmetLandmarks(v).cities[0]).toMatchObject({ walls_building: true, constantinople_walls_stage: 0 });
  });

  it('has a dashed border and ordinary Walls on the 3D map too', () => {
    const marks = new TerrainCache(view([]), MAP_STYLES.atlas, 1, undefined, true) as unknown as { unmet: ReadonlySet<number>; update(v: PlayerView): void };
    expect([...marks.unmet]).toEqual([1]);
    marks.update(view([1]));
    expect([...marks.unmet]).toEqual([]);
    const town = (met: number[], extra = {}, faction = 'Switzerland') => {
      const v = view(met);
      (v.players[1] as { faction: string }).faction = faction;
      Object.assign(v.cities[0], extra);
      const drawn = hideUnmetLandmarks(v);
      return cityRow(drawn, drawn.cities[0]!, 27)?.slice(4, 6);
    };
    expect([town([]), town([1])]).toEqual([[null, 1], ['Switzerland', 4]]);
    // Nor do the Walls of Constantinople give Byzantium away.
    for (const [extra, hidden, shown] of [[{ constantinople_walls: true }, 1, 9], [{ constantinople_walls_stage: 2 }, 1, 11], [{ constantinople_walls_stage: 2, walls: false }, 5, 7]] as const) {
      expect([town([], extra, 'Byzantium'), town([1], extra, 'Byzantium')]).toEqual([[null, hidden], ['Byzantium', shown]]);
    }
  });

  it('sends no people and no colour of its own to the 3D map until met', () => {
    // An ally's sight shows units of an empire this seat has not met.
    const piece = (met: number[]) => unitPiece(view(met), { id: 1, owner: 1, kind: 'Pikeman', pos: fromOffset(1, 1), military: true } as UnitView);
    expect(piece([])).toEqual({ id: 1, kind: 'Pikeman', faction: null, color: [136, 136, 136, 255] });
    expect(piece([1]).faction).toBe('Switzerland');
    expect(piece([1]).color).not.toEqual(piece([]).color);
    // Nor do the pennants over its towns give it away.
    const pennant = (met: number[]) => { const v = view(met); return cityRow(v, v.cities[0]!, 27)![8]; };
    expect(pennant([])).toEqual([136, 136, 136]);
    expect(pennant([1])).toEqual(piece([1]).color.slice(0, 3));
  });

  it('repaints its land when met, though no tile changed', () => {
    const marks = new TerrainCache(view([]), MAP_STYLES.atlas, 1, undefined, true) as unknown as {
      marksOnly: boolean; sig: Int32Array; regions: null; organic: boolean; impGround: Uint8Array; staleNear: (rects: number[][]) => void; update(v: PlayerView): void;
    };
    // Diff the tiles without painting any: only the rects marked stale matter here.
    const stale: number[][][] = [];
    marks.staleNear = (rects) => { stale.push(rects); };
    marks.marksOnly = false;
    marks.organic = false;
    const rebuild = marks as unknown as { rebuildRelief(): void; rebuildFields(): void; cancelJob(): void };
    rebuild.rebuildRelief = rebuild.rebuildFields = rebuild.cancelJob = () => {};
    marks.update(view([]));
    stale.length = 0;
    marks.update(view([]));
    expect(stale).toEqual([]);
    marks.update(view([1]));
    expect(stale).toHaveLength(1);
  });

  it('stays grey while War on it is only queued, apart from the landmarks (#4553)', () => {
    const base = view([]);
    Object.assign(base.cities[0], { constantinople_walls: true });
    const order = [{ type: 'DeclareWar', against: 1 }] as const;
    const drawn = hideUnmetLandmarks(base, withDeclaredWars(base, order));
    show(drawn);
    expect(mapPlayerColor(1)).toBe(GREY);
    expect([...unmetSeats(drawn)]).toEqual([1]);
    expect(factionsOnMap(drawn).get(1)).toBeUndefined();
    expect(unitPiece(drawn, { id: 1, owner: 1, kind: 'Pikeman', pos: fromOffset(1, 1), military: true } as UnitView).faction).toBeNull();
    // The Walls of Constantinople show, on the 3D map too, on a grey town of no people.
    const row = cityRow(drawn, drawn.cities[0]!, 27)!;
    expect([row[4], row[5], row[8]]).toEqual([null, 9, [136, 136, 136]]);
    const refused = hideUnmetLandmarks(base, withDeclaredWars(base, order, [{ index: -1 }]));
    expect(cityRow(refused, refused.cities[0]!, 27)![5]).toBe(1);
    // The battle preview counts the War as in force, and that is no contact either.
    const war = view([], { diplomacy: { met: [], proposals: [], relations: [{ a: 0, b: 1, state: 'War', guarantee_until: 0, queued: true }] } as unknown as PlayerView['diplomacy'] });
    expect([...unmetSeats(war)]).toEqual([1]);
  });
});
