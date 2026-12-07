import { describe, expect, it } from 'vitest';
import { hasMapReplay, reconstructTurn, replayChronicleUpTo, replayTerrain } from './mapReplay';
import type { TimelineEntry } from './postgame';
import type { GameHistory, PlayerView, Terrain } from './types';

function makeView(history: GameHistory | undefined, over: Partial<PlayerView> = {}): PlayerView {
  const width = 4;
  const height = 3;
  const terrain: Terrain[] = new Array(width * height).fill('Grassland');
  terrain[0] = 'Ocean';
  terrain[11] = 'Mountains';
  return {
    width,
    height,
    tiles: terrain.map((t, i) => ({
      explored: i < 6,
      visible: i < 4,
      terrain: i < 6 ? t : null,
      ruin: false,
      owner: null,
    })),
    replay_terrain: terrain,
    history,
    finished: true,
    ...over,
  } as unknown as PlayerView;
}

describe('mapReplay', () => {
  const history: GameHistory = {
    first_turn: 1,
    empires: [
      { vp: [0, 0, 1, 2], cities: [1, 1, 2, 1], population: [1, 1, 2, 2], science: [2, 2, 3, 3], gold: [50, 55, 60, 65], army: [10, 10, 15, 20], techs: [0, 0, 1, 1] },
      { vp: [0, 0, 0, 0], cities: [1, 1, 0, 0], population: [1, 1, 0, 0], science: [2, 2, 0, 0], gold: [50, 55, 0, 0], army: [10, 10, 0, 0], techs: [0, 0, 0, 0] },
    ],
    owner_deltas: [
      [[1, 0], [2, 0], [9, 1], [10, 1]],
      [[3, 0]],
      [[9, 0], [10, 0]],
      [[9, null], [10, null]],
    ],
    city_events: [
      { kind: 'Founded', turn: 1, tile: 1, owner: 0, name: 'Bern', capital: true },
      { kind: 'Founded', turn: 1, tile: 9, owner: 1, name: 'Sparta', capital: true },
      { kind: 'Transferred', turn: 3, tile: 9, owner: 0 },
      { kind: 'Removed', turn: 4, tile: 9 },
    ],
  };

  it('detects map replay availability cleanly', () => {
    expect(hasMapReplay(makeView(history))).toBe(true);
    expect(hasMapReplay(makeView({ ...history, owner_deltas: [] }))).toBe(false);
    expect(hasMapReplay(makeView({ ...history, owner_deltas: undefined }))).toBe(false);
    expect(hasMapReplay(makeView(undefined))).toBe(false);
  });

  it('prefers full replay_terrain and falls back to explored tiles', () => {
    const full = replayTerrain(makeView(history));
    expect(full).toHaveLength(12);
    expect(full[0]).toBe('Ocean');
    expect(full[11]).toBe('Mountains');

    const fallback = replayTerrain(makeView(history, { replay_terrain: undefined }));
    expect(fallback[0]).toBe('Ocean');
    expect(fallback[11]).toBeNull();
  });

  it('reconstructs tile ownership, borders, captures, and razes across turns', () => {
    const v = makeView(history);

    const t1 = reconstructTurn(v, 1);
    expect(Array.from(t1.owners)).toEqual([-1, 0, 0, -1, -1, -1, -1, -1, -1, 1, 1, -1]);
    expect(t1.changedTiles).toEqual(new Set([1, 2, 9, 10]));
    expect(t1.tileCounts.get(0)).toBe(2);
    expect(t1.tileCounts.get(1)).toBe(2);
    expect(t1.cities).toEqual([
      { tile: 1, owner: 0, name: 'Bern', capital: true, foundedTurn: 1 },
      { tile: 9, owner: 1, name: 'Sparta', capital: true, foundedTurn: 1 },
    ]);

    const t2 = reconstructTurn(v, 2);
    expect(t2.owners[3]).toBe(0);
    expect(t2.changedTiles).toEqual(new Set([3]));
    expect(t2.tileCounts.get(0)).toBe(3);

    const t3 = reconstructTurn(v, 3);
    expect(t3.owners[9]).toBe(0);
    expect(t3.owners[10]).toBe(0);
    expect(t3.tileCounts.get(0)).toBe(5);
    expect(t3.tileCounts.get(1)).toBeUndefined();
    expect(t3.cities.find((c) => c.tile === 9)).toEqual({
      tile: 9, owner: 0, name: 'Sparta', capital: true, foundedTurn: 1, capturedTurn: 3,
    });
    expect(t3.cityCounts.get(0)).toBe(2);

    const t4 = reconstructTurn(v, 4);
    expect(t4.owners[9]).toBe(-1);
    expect(t4.owners[10]).toBe(-1);
    expect(t4.tileCounts.get(0)).toBe(3);
    expect(t4.cities).toHaveLength(1);
    expect(t4.cities[0].name).toBe('Bern');
  });

  it('returns synchronized chronicle entries newest-first up to the current turn', () => {
    const timeline = [
      { turn: 1, kind: 'Founded', icon: 'emblem-founded', text: 'You founded Bern', who: [0], tone: 'mine', yours: true, major: false },
      { turn: 3, kind: 'Captured', icon: 'emblem-captured', text: 'You captured Sparta', who: [0, 1], tone: 'mine', yours: true, major: false },
      { turn: 5, kind: 'Won', icon: 'emblem-milestone', text: 'You won.', who: [0], tone: 'mine', yours: true, major: true },
    ] as TimelineEntry[];

    expect(replayChronicleUpTo(timeline, 2).map((e) => e.turn)).toEqual([1]);
    expect(replayChronicleUpTo(timeline, 3).map((e) => e.turn)).toEqual([3, 1]);
    expect(replayChronicleUpTo(timeline, 5).map((e) => e.turn)).toEqual([5, 3, 1]);
  });
});
