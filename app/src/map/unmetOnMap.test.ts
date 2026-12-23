import { afterEach, describe, expect, it } from 'vitest';
import { unmetSeats } from '../empires';
import { fromOffset } from '../hex';
import { playerColor, playerInk, setSeatFactions } from '../theme';
import type { PlayerView } from '../types';
import { cityRing } from './cityArt';
import { factionsOnMap, ownerGlyph } from './render';
import { mapBorderColor, mapPlayerColor, MAP_STYLES } from './style';
import { TerrainCache } from './terrain';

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
});
