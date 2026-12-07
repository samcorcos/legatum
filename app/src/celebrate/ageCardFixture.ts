// A small hand-built view for the Age card tests: three empires, two Ages begun, no engine needed. Rome (you) has
// 4 VP in the Medieval Age with the Classical Triumph and the Medieval Tribute both unpaid.
import type { AgePrice, EraView, ObjectiveProgress, PlayerView, VpSource } from '../types';

export interface AgeFixture {
  gold?: number;
  turn?: number;
  /** Your VP, and each rival's. */
  vp?: [number, number, number];
  /** Ages you have already paid. */
  paid?: number[];
  eras?: EraView[];
  progress?: Partial<ObjectiveProgress>[];
  /** Teams you are at War with. */
  war?: number[];
  research?: { era: number; era_total: number; era_known: number };
}

const gold = (amount: number): AgePrice => ({ price: 'Gold', amount });

export function ageEra(era: number, name: string, card: string, kind: string, text: string, price: AgePrice | null, next: AgePrice | null, extra: Partial<EraView> = {}): EraView {
  return { era, name, entered_by: [0, 1, 2], scored_by: [],
    objectives: [{ slot: 0, family: kind === 'Breach' || kind === 'HumbleTheMighty' ? 'Fight' : 'Pay', name: card, text, target: 1, vp: era >= 6 ? 2 : 1, price, next_price: next, objective: { kind } }],
    ...extra } as unknown as EraView;
}

export function ageView(opts: AgeFixture = {}): PlayerView {
  const vp = opts.vp ?? [4, 5, 6];
  const paid = new Set(opts.paid ?? []);
  const eras = opts.eras ?? [
    ageEra(2, 'Classical', 'Triumph', 'Triumph', 'Triumph: retire 1 unit with 3 promotions', { price: 'Veterans', units: 1, level: 3 }, null),
    ageEra(3, 'Medieval', 'Tribute', 'Tribute', 'Tribute: pay 450 Gold', gold(450), gold(600)),
  ];
  for (const e of eras) if (paid.has(e.era)) e.scored_by.push({ player: 0, slot: 0, turn: 61 });
  const money = opts.gold ?? 468;
  const progress = (opts.progress ?? []).map((p) => ({ era: 3, slot: 0, current: 0, target: 1, entered: true, era_scored: false, ...p }));
  const sources = (n: number): [VpSource, number][] => Array.from({ length: n }, (_, i): [VpSource, number] => [{ kind: 'CapitalTaken', capital: 100 + i }, 1]);
  const player = (id: number, name: string, faction: string, points: number) => ({ id, team: id, name, faction, alive: true, is_human: id === 0, era: 3, vp: points,
    vp_sources: sources(points), capitals_taken: [], capitals_sacked: [], faction_goal_done: false, cities: 3, gold: 100, economy: 40, army: 40, advancement: 2000, power: 100, lead_percent: 0, decadence_percent: 0 });
  const defaults: ObjectiveProgress[] = eras.filter((e) => !progress.some((p) => p.era === e.era)).map((e) => {
    const price = e.objectives[0]?.price;
    const ready = !paid.has(e.era) && price?.price === 'Gold' && money >= price.amount;
    const blocker = !paid.has(e.era) && price?.price === 'Gold' && !ready ? `The Tribute costs ${price.amount} Gold; you have ${money}` : null;
    return { era: e.era, slot: 0, current: 0, target: 1, entered: true, era_scored: paid.has(e.era), ready, blocker };
  });
  return {
    me: 0, team: 0, turn: opts.turn ?? 118, turn_limit: 300, width: 8, height: 8,
    players: [player(0, 'Ada', 'Rome', vp[0]), player(1, 'Bo', 'Celts', vp[1]), player(2, 'Cy', 'Athens', vp[2])],
    standings: [0, 1, 2].map((team) => ({ team, members: [team], vp: vp[team], target: 10, victory_hold: null })),
    diplomacy: { met: [1, 2], proposals: [], relations: [1, 2].map((b) => ({ a: 0, b, state: opts.war?.includes(b) ? 'War' : 'Peace', effective_turn: 1, guarantee_until: 0, version: 0, security: null, war_id: null, declarers: [] })) },
    economy: { gold: money, bankruptcy: null },
    research: { known: [], skipped: [], catalog: [], unlocks: [], active: null, progress: 0, era: 2, era_name: 'Medieval', era_total: 6, era_known: 1, era_firsts: [], ...(opts.research ?? {}) },
    eras, objective_progress: [...defaults, ...progress],
    cities: [], units: [], tiles: [], great_works: [], city_buys: [], courier_halls: [],
  } as unknown as PlayerView;
}
