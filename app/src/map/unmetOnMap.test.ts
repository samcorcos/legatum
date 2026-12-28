import { afterEach, describe, expect, it } from 'vitest';
import { unmetSeats, withDeclaredWars } from '../empires';
import { fromOffset } from '../hex';
import { playerColor, playerInk, setSeatFactions } from '../theme';
import type { PlayerView, UnitView } from '../types';
import { cityRing } from './cityArt';
import { cityRow } from './cityOrigin';
import { factionsOnMap, ownerGlyph } from './render';
import { mapBorderColor, mapPlayerColor, MAP_STYLES } from './style';
import { TerrainCache } from './terrain';
import { unitPiece } from './unitModel';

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

  it('has a dashed border and ordinary Walls on the 3D map too', () => {
    const marks = new TerrainCache(view([]), MAP_STYLES.atlas, 1, undefined, true) as unknown as { unmet: ReadonlySet<number>; update(v: PlayerView): void };
    expect([...marks.unmet]).toEqual([1]);
    marks.update(view([1]));
    expect([...marks.unmet]).toEqual([]);
    const town = (met: number[], extra = {}, faction = 'Switzerland') => {
      const v = view(met);
      (v.players[1] as { faction: string }).faction = faction;
      return cityRow(v, { ...v.cities[0], ...extra }, 27)?.slice(4, 6);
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

  it('reveals colours, emblem, unit figure and borders once War is queued, and reverts on undo (#2805)', () => {
    const base = view([]);
    const declared = withDeclaredWars(base, [{ type: 'DeclareWar', against: 1 }]);
    show(base);
    expect(mapPlayerColor(1)).toBe(GREY);
    expect(factionsOnMap(base).get(1)).toBeUndefined();
    expect(ownerGlyph(factionsOnMap(base).get(1))).toBe('mark-invalid');

    show(declared);
    expect(mapPlayerColor(1)).not.toBe(GREY);
    expect([...unmetSeats(declared)]).toEqual([]);
    expect(factionsOnMap(declared).get(1)).toBe('Switzerland');
    expect(ownerGlyph(factionsOnMap(declared).get(1))).toBe('glyph-switzerland');
    expect(unitPiece(declared, { id: 1, owner: 1, kind: 'Pikeman', pos: fromOffset(1, 1), military: true } as UnitView).faction).toBe('Switzerland');

    const undone = withDeclaredWars(base, []);
    show(undone);
    expect(mapPlayerColor(1)).toBe(GREY);
    expect([...unmetSeats(undone)]).toEqual([1]);

    // A whole-plan validation error (index -1) grants zero contact and keeps seat colours grey.
    const wholePlanFailed = withDeclaredWars(base, [{ type: 'DeclareWar', against: 1 }], [{ index: -1 }]);
    expect(wholePlanFailed).toBe(base);
    show(wholePlanFailed);
    expect(mapPlayerColor(1)).toBe(GREY);
    expect([...unmetSeats(wholePlanFailed)]).toEqual([1]);
  });
});
