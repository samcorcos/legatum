// A victory view for UI tests and screenshots with staged World Ages. Render-only; the numbers are the ones the core
// would send for such a game, except that each Age here carries three cards (a real game draws one) so the lists and
// sheets are exercised with more than one line.
import { decadencePercent, decadenceRules } from '../data';
import type { AgeCardKind, AgePrice, EraView, Faction, ObjectiveProgress, ObjectiveView, PlayerPublic, PlayerView, RuleSwitches, VpSource } from '../types';

// NOT A REAL GAME SHAPE: a real World Ages game draws ONE card per Age. Each Age here
// deliberately carries three cards (slots 0, 1, 2) so the list, the sheet and the "which card scored" paths are tested
// with more than one line; the tests count on it. Use `withWorldAges` (below) for a one-card-per-Age view.
const card = (slot: number, kind: AgeCardKind, vp: number, text: string, target: number, price: AgePrice, next?: AgePrice): ObjectiveView => ({
  slot, family: kind === 'Breach' || kind === 'HumbleTheMighty' ? 'Fight' : 'Pay', name: text.split(':')[0], text, target, vp, price, ...(next ? { next_price: next } : {}), objective: { kind },
});
const HUMBLE = 'Humble the mighty: capture a city from a rival ahead of you on VP';
const BREACH = 'Breach: capture a city with Walls';
const V2_ERAS: EraView[] = [
  {
    era: 2, name: 'Classical', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Tribute', 1, 'Tribute: pay 450 Gold', 450, { price: 'Gold', amount: 450 }, { price: 'Gold', amount: 600 }),
      card(1, 'Emigration', 1, 'Emigration: your largest city loses half its people', 1, { price: 'People', cities: 1 }),
      card(2, 'Breach', 1, BREACH, 1, { price: 'Captures', cities: 1 }),
    ],
  },
  {
    era: 3, name: 'Medieval', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Levy', 1, 'Levy: give up all your Iron for 30 turns', 2, { price: 'Supply', resources: ['Iron'], turns: 30 }),
      card(1, 'Treatise', 1, 'Treatise: spend 360 Science. Research waits until it is paid', 360, { price: 'Science', amount: 360 }, { price: 'Science', amount: 520 }),
      card(2, 'HumbleTheMighty', 1, HUMBLE, 1, { price: 'Captures', cities: 1 }),
    ],
  },
  {
    era: 4, name: 'Renaissance', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Treatise', 1, 'Treatise: spend 520 Science. Research waits until it is paid', 520, { price: 'Science', amount: 520 }, { price: 'Science', amount: 700 }),
      card(1, 'Triumph', 1, 'Triumph: retire a unit with 3 promotions', 1, { price: 'Veterans', units: 1, level: 3 }, { price: 'Veterans', units: 2, level: 3 }),
      card(2, 'Breach', 1, BREACH, 1, { price: 'Captures', cities: 1 }),
    ],
  },
  {
    era: 5, name: 'Industrial', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Emigration', 1, 'Emigration: each of your 2 largest cities loses half its people', 2, { price: 'People', cities: 2 }),
      card(1, 'Tribute', 1, 'Tribute: pay 760 Gold', 760, { price: 'Gold', amount: 760 }, { price: 'Gold', amount: 920 }),
      card(2, 'Breach', 1, BREACH, 1, { price: 'Captures', cities: 1 }),
    ],
  },
  {
    era: 6, name: 'Machine Age', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Levy', 2, 'Levy: give up every strategic resource for 30 turns', 3, { price: 'Supply', resources: ['Iron', 'Niter', 'Coal', 'Oil', 'Silicon'], turns: 30 }),
      card(1, 'Tribute', 2, 'Tribute: pay 1,400 Gold', 1400, { price: 'Gold', amount: 1400 }, { price: 'Gold', amount: 1600 }),
      card(2, 'HumbleTheMighty', 2, HUMBLE.replace('a city', '2 cities'), 2, { price: 'Captures', cities: 2 }),
    ],
  },
  {
    era: 7, name: 'World War', entered_by: [], scored_by: [],
    objectives: [
      card(0, 'Emigration', 2, 'Emigration: each of your 3 largest cities loses half its people', 3, { price: 'People', cities: 3 }),
      card(1, 'Triumph', 2, 'Triumph: retire 3 units with 3 promotions', 3, { price: 'Veterans', units: 3, level: 3 }, { price: 'Veterans', units: 4, level: 3 }),
      card(2, 'Breach', 2, BREACH.replace('a city', '2 cities'), 2, { price: 'Captures', cities: 2 }),
    ],
  },
];

export interface V2Options {
  /** Your era (1-based). Eras up to it are entered. The first rival is in era 3, so Ages up to the later of the two have begun. */
  era?: number;
  /** Overreach: your lead over the average empire in percent (default 0: no decadence), and the first rival's. The rates derive from `data.ts` (and `rules`). */
  lead?: number;
  rivalLead?: number;
  /** Decadence settings a game changes (`view.rule_experiments`). */
  rules?: RuleSwitches;
  /** Eras you have scored. */
  scored?: number[];
  /** Your progress, per era and slot: [current, target]. A card whose count is at its target is `ready` (payable, or met for a capture card). */
  progress?: Record<string, [number, number]>;
  /** More of your standing on a card, per era and slot: the blocker sentence, the veterans, the cities, the units a Levy hits. */
  cards?: Record<string, Partial<ObjectiveProgress>>;
}

export function withV2(base: PlayerView, o: V2Options = {}): PlayerView {
  const view = structuredClone(base);
  // Age cards belong to games saved before missions became the only scoring.
  delete view.missions;
  view.rule_experiments = { ...view.rule_experiments, missions: undefined, ...((o.lead || o.rivalLead) ? { decadence_slope: 45 } : {}), ...o.rules };
  const era = o.era ?? 2, scored = o.scored ?? [];
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  const others = view.players.filter((p) => p.alive && p.id !== view.me);
  view.players = view.players.map((p) => {
    const pe = p.id === view.me ? era : p.id === rival.id ? 3 : 1;
    const lead = p.id === view.me ? o.lead ?? 0 : p.id === rival.id ? o.rivalLead ?? 0 : 0;
    const rules = decadenceRules(view.rule_experiments);
    return {
      ...p, era: pe, economy: 40, army: 40, advancement: pe * 1000 + 3, power: 100 + lead, lead_percent: lead,
      decadence_percent: decadencePercent(lead, rules),
    };
  });
  // An Age is in the view from the turn the first empire enters its era.
  view.eras = V2_ERAS.filter((ev) => ev.era <= Math.max(era, 3)).map((ev) => ({
    ...structuredClone(ev),
    entered_by: [...(ev.era <= era ? [view.me] : []), ...(ev.era <= 3 ? [rival.id] : []), ...(ev.era === 2 && others[1] ? [others[1].id] : [])],
    scored_by: [
      ...(scored.includes(ev.era) ? [{ player: view.me, slot: 1, turn: 40 }] : []),
      ...(ev.era === 2 ? [{ player: rival.id, slot: 0, turn: 37 }] : []),
    ],
  }));
  const prog: Record<string, [number, number]> = o.progress ?? { '2:0': [300, 450], '2:1': [0, 1], '2:2': [0, 1], '3:0': [1, 2], '3:1': [110, 360], '3:2': [0, 1] };
  view.objective_progress = view.eras.flatMap((ev) => ev.objectives.map((ob): ObjectiveProgress => {
    const [current, target] = prog[`${ev.era}:${ob.slot}`] ?? [0, ob.target];
    const done = scored.includes(ev.era);
    return { era: ev.era, slot: ob.slot, current, target, entered: true, era_scored: done, ready: !done && target > 0 && current >= target, ...o.cards?.[`${ev.era}:${ob.slot}`] };
  }));
  view.players = view.players.map((p) => {
    const sources = p.vp_sources.filter(([s]) => s.kind !== 'EraObjective');
    const eraSources = view.eras.filter((ev) => ev.scored_by.some((s) => s.player === p.id)).map((ev) => [{ kind: 'EraObjective' as const, era: ev.era }, ev.objectives[0]?.vp ?? 1] as [{ kind: 'EraObjective'; era: number }, number]);
    return { ...p, vp_sources: [...sources, ...eraSources] };
  });
  return view;
}

/**
 * A World Age game on top of `withV2(base, { era: 3 })`: two open Ages, one card each, and a rival who has scored
 * Classical. The Classical card is the Tribute, which you can pay now (468 Gold against 450, 600 in the next Age); the
 * Medieval card is the Triumph, which you cannot pay yet (no unit with 3 promotions).
 */
export function withWorldAges(base: PlayerView): PlayerView {
  const view = withV2(base, { era: 3, scored: [] });
  view.eras = view.eras.filter((e) => e.era <= 3).map((e) => ({
    ...e,
    objectives: [e.era === 2
      ? card(0, 'Tribute', 1, 'Tribute: pay 450 Gold', 450, { price: 'Gold', amount: 450 }, { price: 'Gold', amount: 600 })
      : card(0, 'Triumph', 1, 'Triumph: retire a unit with 3 promotions', 1, { price: 'Veterans', units: 1, level: 3 }, { price: 'Veterans', units: 2, level: 3 })],
  }));
  view.objective_progress = [
    { era: 2, slot: 0, current: 468, target: 450, entered: true, era_scored: false, ready: true },
    { era: 3, slot: 0, current: 0, target: 1, entered: true, era_scored: false, ready: false, blocker: 'Only your own units with 3 promotions or more can retire for a Triumph' },
  ];
  return view;
}

/**
 * The Age score check's example game (render only): the viewer opens the Medieval Age with eight empires on the track,
 * the Classical card scored, a world wonder held and rivals spread across the score. Extra rivals are copies of the
 * fixture's first rival with their own ids, factions and VP sources; they have no cities or units.
 */
export function withScoreCheck(base: PlayerView): PlayerView {
  const view = withWorldAges(base);
  view.eras = view.eras.map((e) => e.era === 3
    ? { ...e, objectives: [card(0, 'Breach', 1, BREACH, 1, { price: 'Captures', cities: 1 })] }
    : e);
  view.objective_progress = [
    { era: 2, slot: 0, current: 468, target: 450, entered: true, era_scored: true, ready: false },
    { era: 3, slot: 0, current: 0, target: 1, entered: true, era_scored: false, ready: false },
  ];
  const me = view.players.find((p) => p.id === view.me)!;
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  const extra: [Faction, string, number, [VpSource, number][], [number, string][]][] = [
    ['Celts', 'Celts', 3, [[{ kind: 'EraObjective', era: 2 }, 1], [{ kind: 'CapitalTaken', capital: 901 }, 1]], [[901, 'Carthage']]],
    ['Switzerland', 'Switzerland', 3, [[{ kind: 'EraObjective', era: 2 }, 1]], []],
    ['Sparta', 'Sparta', 2, [[{ kind: 'CapitalTaken', capital: 902 }, 1], [{ kind: 'EraObjective', era: 2 }, 1]], [[902, 'Corinth']]],
    ['Byzantium', 'Byzantium', 2, [], []],
    ['Rome', 'Rome', 1, [[{ kind: 'EraObjective', era: 2 }, 1]], []],
    ['Aztecs', 'Aztecs', 0, [], []],
  ];
  const firstId = Math.max(...view.players.map((p) => p.id)) + 1;
  const firstTeam = Math.max(...view.players.map((p) => p.team)) + 1;
  const added: PlayerPublic[] = extra.map(([faction, name, vp, sources, taken], i) => ({
    ...structuredClone(rival), id: firstId + i, team: firstTeam + i, name, faction, vp, vp_sources: sources, capitals_taken: taken, faction_goal_done: false, alive: true,
  }));
  // Just you, one rival from the fixture and the added rivals: eight empires, one each.
  view.players = view.players.filter((p) => p.id === view.me || p.id === rival.id).map((p) => {
    if (p.id === view.me) return { ...p, vp: 3, vp_sources: [[{ kind: 'EraObjective', era: 2 }, 1], [{ kind: 'GreatWork', of: p.id }, 1]] as [VpSource, number][], capitals_taken: [] };
    if (p.id === rival.id) return { ...p, faction: 'Mongols' as Faction, name: 'Mongols', vp: 5, vp_sources: [[{ kind: 'EraObjective', era: 2 }, 1], [{ kind: 'CapitalTaken', capital: 903 }, 1], [{ kind: 'EraObjective', era: 3 }, 1], [{ kind: 'FactionGoal', of: p.id }, 2]] as [VpSource, number][], capitals_taken: [[903, 'Tenochtitlan']] as [number, string][] };
    return p;
  }).concat(added);
  const live = view.players.filter((p) => p.alive);
  view.standings = live.map((p) => ({ team: p.team, members: [p.id], vp: p.vp, target: 10, victory_hold: null }));
  view.eras = view.eras.map((e) => ({ ...e, scored_by: [
    ...(e.era === 2 ? [{ player: me.id, slot: 0, turn: 60 }, ...live.filter((p) => p.vp_sources.some(([s]) => s.kind === 'EraObjective' && s.era === 2) && p.id !== me.id).map((p) => ({ player: p.id, slot: 0, turn: 70 }))] : []),
    ...(e.era === 3 ? [{ player: rival.id, slot: 0, turn: 88 }] : []),
  ] }));
  view.great_works = [{ player: me.id, completed: 'GreatLibrary', building: null, city: null, progress: 0, cost: 600, production_per_turn: 0, turns: null, blocker: null }];
  view.turn = 92;
  return view;
}
