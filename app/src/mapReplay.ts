// Pure data model for the post-game map replay: reconstructs tile ownership, city markers,
// empire counts, and synchronized chronicle entries for any turn from the compact deltas
// recorded by `crates/core/src/history.rs`.
import type { TimelineEntry } from './postgame';
import type { PlayerId, PlayerView, Terrain } from './types';

export interface ReplayCity {
  tile: number;
  owner: PlayerId;
  name: string;
  capital: boolean;
  foundedTurn: number;
  capturedTurn?: number;
}

export interface ReplayTurnState {
  turn: number;
  /** Length `width * height`: `-1` when unowned, else `PlayerId`. */
  owners: Int16Array;
  /** Tile indices whose owner changed on this exact turn. */
  changedTiles: Set<number>;
  cities: ReplayCity[];
  tileCounts: Map<PlayerId, number>;
  cityCounts: Map<PlayerId, number>;
}

/** Whether the finished view carries per-turn map replay data. */
export function hasMapReplay(view: PlayerView): boolean {
  const deltas = view.history?.owner_deltas;
  return Array.isArray(deltas) && deltas.length > 0 && view.width > 0 && view.height > 0;
}

/** Full terrain array for the replay: prefers `view.replay_terrain` (all tiles), else `view.tiles`. */
export function replayTerrain(view: PlayerView): (Terrain | null)[] {
  const total = view.width * view.height;
  if (view.replay_terrain && view.replay_terrain.length === total) {
    return view.replay_terrain;
  }
  const out: (Terrain | null)[] = new Array(total).fill(null);
  for (let i = 0; i < total && i < view.tiles.length; i++) {
    out[i] = view.tiles[i]?.terrain ?? null;
  }
  return out;
}

/**
 * Reconstruct tile ownership, active cities, and per-empire counts at `turn`.
 * Runs in microseconds over compact deltas so scrubbing to any turn is instant.
 */
export function reconstructTurn(view: PlayerView, turn: number): ReplayTurnState {
  const h = view.history;
  const total = Math.max(0, view.width * view.height);
  const owners = new Int16Array(total).fill(-1);
  const changedTiles = new Set<number>();
  const tileCounts = new Map<PlayerId, number>();
  const cityCounts = new Map<PlayerId, number>();

  if (!h || !h.owner_deltas?.length) {
    return { turn, owners, changedTiles, cities: [], tileCounts, cityCounts };
  }

  const maxIdx = Math.min(h.owner_deltas.length - 1, Math.max(0, turn - h.first_turn));
  for (let i = 0; i <= maxIdx; i++) {
    const step = h.owner_deltas[i];
    if (!step) continue;
    const isCurrent = i === maxIdx;
    for (let j = 0; j < step.length; j++) {
      const [tile, owner] = step[j];
      if (tile < 0 || tile >= total) continue;
      owners[tile] = owner === null ? -1 : owner;
      if (isCurrent) changedTiles.add(tile);
    }
  }

  for (let i = 0; i < total; i++) {
    const o = owners[i];
    if (o >= 0) tileCounts.set(o, (tileCounts.get(o) ?? 0) + 1);
  }

  const cityMap = new Map<number, ReplayCity>();
  const events = h.city_events ?? [];
  for (let i = 0; i < events.length; i++) {
    const ev = events[i];
    if (ev.turn > turn) break;
    if (ev.kind === 'Founded') {
      cityMap.set(ev.tile, {
        tile: ev.tile,
        owner: ev.owner,
        name: ev.name,
        capital: Boolean(ev.capital),
        foundedTurn: ev.turn,
      });
    } else if (ev.kind === 'Transferred') {
      const existing = cityMap.get(ev.tile);
      if (existing) {
        existing.owner = ev.owner;
        existing.capturedTurn = ev.turn;
      }
    } else if (ev.kind === 'Removed') {
      cityMap.delete(ev.tile);
    }
  }

  const cities = [...cityMap.values()];
  for (const c of cities) {
    cityCounts.set(c.owner, (cityCounts.get(c.owner) ?? 0) + 1);
  }

  return { turn, owners, changedTiles, cities, tileCounts, cityCounts };
}

/** Chronicle entries up to `turn`, newest first, so the current turn's landmarks lead the feed. */
export function replayChronicleUpTo(timeline: readonly TimelineEntry[], turn: number): TimelineEntry[] {
  const out: TimelineEntry[] = [];
  for (let i = timeline.length - 1; i >= 0; i--) {
    const entry = timeline[i];
    if (entry.turn <= turn) out.push(entry);
  }
  return out;
}
