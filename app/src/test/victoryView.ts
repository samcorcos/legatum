// A small hand-built view for the victory tests: three empires in the Medieval Age, no engine needed. You are Rome, with
// 4 VP.
import type { Event, PlayerView, VpSource } from '../types';

export interface VictoryFixture {
  turn?: number;
  /** Your VP, and each rival's. */
  vp?: [number, number, number];
  /** Teams you are at War with. */
  war?: number[];
}

/** A mission scored: Colonia Victrix, Rome's in the Medieval Age. */
export const missionScored = (extra: Partial<Extract<Event, { type: 'MissionCompleted' }>> = {}): Event =>
  ({ type: 'MissionCompleted', player: 0, chapter: 2, route: 2, city: 1, name: 'Mediolanum', vp: 1, ...extra });

export function victoryView(opts: VictoryFixture = {}): PlayerView {
  const vp = opts.vp ?? [4, 5, 6];
  const sources = (n: number): [VpSource, number][] => Array.from({ length: n }, (_, i): [VpSource, number] => [{ kind: 'CapitalTaken', capital: 100 + i }, 1]);
  const player = (id: number, name: string, faction: string, points: number) => ({ id, team: id, name, faction, alive: true, is_human: id === 0, era: 3, vp: points,
    vp_sources: sources(points), capitals_taken: [], cities: 3, gold: 100, economy: 40, army: 40, advancement: 2000, power: 100, lead_percent: 0, decadence_percent: 0 });
  return {
    me: 0, team: 0, turn: opts.turn ?? 118, turn_limit: 300, width: 8, height: 8, world_age: 3,
    players: [player(0, 'Ada', 'Rome', vp[0]), player(1, 'Bo', 'Celts', vp[1]), player(2, 'Cy', 'Athens', vp[2])],
    standings: [0, 1, 2].map((team) => ({ team, members: [team], vp: vp[team], target: 10, victory_hold: null })),
    diplomacy: { met: [1, 2], proposals: [], relations: [1, 2].map((b) => ({ a: 0, b, state: opts.war?.includes(b) ? 'War' : 'Peace', effective_turn: 1, guarantee_until: 0, version: 0, security: null, war_id: null, declarers: [] })) },
    economy: { gold: 468, bankruptcy: null },
    research: { known: [], skipped: [], catalog: [], unlocks: [], active: null, progress: 0, era: 2, era_name: 'Medieval', era_total: 6, era_known: 1, era_firsts: [] },
    cities: [], units: [], tiles: [], great_works: [], city_buys: [], courier_halls: [],
  } as unknown as PlayerView;
}
