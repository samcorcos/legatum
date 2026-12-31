// Injected visual fixtures only; not imported by the production app.
import { FixtureClient } from './fixtureEngine';
import { useGame } from '../store';
import { momentsForTurn, type Tier } from '../celebrate/moments';
import { contextFromViews, formatEvents } from '../format';
import { playTurnSounds } from '../celebrate/feedback';
import type { Event } from '../types';
import { buildCombatPlan } from '../map/combatFx';
import { fightLabel } from '../celebrate/losses';

async function startCelebrationFixture({ deals = false } = {}) {
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'India', 'Byzantium', 'Your Dominion', 'Byzantium');
  setup.players[1].is_human = false;
  if (deals) setup.deals = true;
  await client.newGame(setup);
  client.endTurn({});
  const before = client.view(0);
  return { client, before, after: structuredClone(before) };
}

export async function celebrationFixture(tier: Tier, count = 1): Promise<void> {
  const { client, before, after } = await startCelebrationFixture();
  const city = after.cities.find((c) => c.owner === 0)!;
  const event: Event = tier === 'minor' ? { type: 'CityGrew', city: city.id, owner: 0, population: 3 }
    : tier === 'legendary' ? { type: 'ProductionCompleted', city: city.id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } }
    : { type: 'RuinExplored', unit: 2, owner: 0, at: city.pos, reward: tier === 'major'
      ? { kind: 'Gold', amount: 40, balance: 80, affordable: { city: city.id, item: { kind: 'Unit', unit: 'Spearman' }, cost: 60 } }
      : { kind: 'Gold', amount: 40, balance: 80, affordable: null } };
  after.economy.gold = 80;
  if (tier === 'minor') city.population = 3;
  const events = Array.from({ length: count }, () => structuredClone(event));
  const moments = momentsForTurn(events, 0, before, after);
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal',
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: null, focus: { hex: city.pos, seq: 1 }, net: null, lastHash: `fixture-${tier}`,
    report: { turn: after.turn - 1, hash: `fixture-${tier}`, events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  window.__feelLog = [];
  playTurnSounds(useGame.getState().report!, 0, after, before, () => true);
}

/** A cleared barbarian camp: the same popup treatment as a ruin. */
export async function campCelebrationFixture(): Promise<void> {
  const { client, before, after } = await startCelebrationFixture();
  const city = after.cities.find((c) => c.owner === 0)!;
  const cleared: Event = { type: 'BarbarianCampCleared', camp: 1, at: city.pos, by: 0, unit: 2, gold: 50 };
  const events: Event[] = [cleared];
  after.economy.gold += 50;
  const moments = momentsForTurn(events, 0, before, after);
  const hash = 'fixture-camp';
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal',
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: null, focus: { hex: city.pos, seq: 1 }, net: null, lastHash: hash,
    report: { turn: after.turn - 1, hash, events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  window.__feelLog = [];
  playTurnSounds(useGame.getState().report!, 0, after, before, () => true);
}

/**
 * A finished own technology: the centred unlock card. `buildable` puts a Workshop on the capital's menu, so the primary is
 * "Show Workshop in ..."; `researching` false leaves no research set (the common real case). `others` adds that many
 * ordinary cards behind it.
 */
export async function unlockCelebrationFixture(buildable = true, researching = true, others = 0): Promise<void> {
  const { client, before, after } = await startCelebrationFixture();
  const city = after.cities.find((c) => c.owner === 0)!;
  const workshop = { kind: 'Building' as const, building: 'Workshop' as const };
  city.detail!.options = city.detail!.options.filter((o) => !(o.item.kind === 'Building' && o.item.building === 'Workshop'));
  if (buildable) city.detail!.options.push({ ...city.detail!.options[0], item: workshop, cost: 60, turns: 12 });
  after.research.unlocks = after.research.unlocks.filter((u) => !(u.tech === 'BronzeWorking' && u.item.kind === 'Building'));
  after.research.unlocks.push({ tech: 'BronzeWorking', item: workshop, name: 'Workshop', cost: 60, buy_cost: null, yields: { food: 0, production: 2, gold: 0, science: 0 }, city_strength: 0, unit_strength: 0, upgrade_cost: null });
  after.research.current = researching ? 'Currency' : null;
  after.research.turns_left = researching ? 12 : null;
  const ruin = (): Event => ({ type: 'RuinExplored', unit: 2, owner: 0, at: city.pos, reward: { kind: 'Gold', amount: 40, balance: 80, affordable: null } });
  const events: Event[] = [{ type: 'TechResearched', player: 0, tech: 'BronzeWorking' }, ...Array.from({ length: others }, ruin)];
  const moments = momentsForTurn(events, 0, before, after);
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal', unlockReopen: null,
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: null, focus: { hex: city.pos, seq: 1 }, net: null, lastHash: 'fixture-unlock',
    report: { turn: after.turn - 1, hash: 'fixture-unlock', events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  window.__feelLog = [];
}

const REWARD_KINDS = ['camp', 'ruin-gold', 'ruin-science', 'ruin-population', 'ruin-scout', 'captured', 'lost', 'founded', 'growth', 'greatwork', 'mission', 'tech-partner'] as const;
type RewardKind = (typeof REWARD_KINDS)[number];

/** One card per reward kind, for the emblem tour: each kind's own event on a founded India capital (or a Byzantium one when the kind needs it). */
export async function rewardFixture(kind: RewardKind): Promise<void> {
  const { client, before, after } = await startCelebrationFixture();
  const city = after.cities.find((c) => c.owner === 0)!;
  const at = city.pos;
  if (kind === 'growth') {
    city.population = 2;
    city.detail!.population_unlocks = [{ population: 2, item: { kind: 'Unit', unit: 'Settler' } }];
  }
  const ruin = (reward: Extract<Event, { type: 'RuinExplored' }>['reward']): Event => ({ type: 'RuinExplored', unit: 2, owner: 0, at, reward });
  const table: Record<RewardKind, Event[]> = {
    camp: [{ type: 'BarbarianCampCleared', camp: 1, at, by: 0, unit: 2, gold: 50 }],
    'ruin-gold': [ruin({ kind: 'Gold', amount: 40, balance: 80, affordable: null })],
    'ruin-science': [ruin({ kind: 'Science', amount: 30, research: null })],
    'ruin-population': [ruin({ kind: 'Population', amount: 1, city: city.id, population: 2, yields: { food: 1, production: 0, gold: 1, science: 0 } })],
    'ruin-scout': [ruin({ kind: 'FreeScout', unit: 2 })],
    captured: [{ type: 'CityCaptured', city: city.id, from: 2, to: 0 }],
    lost: [{ type: 'CityCaptured', city: city.id, from: 0, to: 2 }],
    founded: [{ type: 'CityFounded', city: city.id, owner: 0, name: city.name, at }],
    growth: [{ type: 'CityGrew', city: city.id, owner: 0, population: 2 }],
    greatwork: [{ type: 'ProductionCompleted', city: city.id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } }],
    mission: [{ type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: city.id, name: city.name, vp: 1 }],
    'tech-partner': [{ type: 'TechResearched', player: 1, tech: 'BronzeWorking' }],
  };
  const events = table[kind];
  const moments = momentsForTurn(events, 0, before, after);
  const hash = `fixture-reward-${kind}`;
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal', unlockReopen: null,
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: null, focus: { hex: at, seq: 1 }, net: null, lastHash: hash,
    report: { turn: after.turn - 1, hash, events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  window.__feelLog = [];
}

/**
 * A treaty taking effect for the viewer's team: the other empire accepted our `kind` offer, and its deal moved
 * `gold` (positive: they paid us; negative: we paid them; 0: no Gold).
 */
export async function treatyCelebrationFixture(kind: 'Peace' | 'Alliance' | 'OpenBorders' = 'OpenBorders', gold = 40): Promise<Event[]> {
  const { client, before, after } = await startCelebrationFixture({ deals: true });
  const turn = after.turn;
  const them = after.players.find((p) => p.team === 1)!.id;
  const proposal = { id: 3, from: 0, to: 1, proposer: 0, kind, created_turn: turn - 2, respond_by: turn - 1, relation_version: 0, ...(gold ? { gold: -gold } : {}) };
  const relation = { ...after.diplomacy.relations.find((r) => (r.a === 0 && r.b === 1) || (r.a === 1 && r.b === 0))!, state: kind === 'Alliance' ? 'Alliance' as const : 'Peace' as const, effective_turn: turn, guarantee_until: turn + 10 };
  const events: Event[] = [
    { type: 'ProposalAccepted', proposal, effective_turn: turn },
    ...(gold ? [gold > 0 ? { type: 'GoldGiven' as const, from: them, to: 0, amount: gold } : { type: 'GoldGiven' as const, from: 0, to: them, amount: -gold }] : []),
    kind === 'OpenBorders' ? { type: 'BordersOpened', a: 0, b: 1, effective_turn: turn }
      : kind === 'Alliance' ? { type: 'TreatyActivated', relation } : { type: 'PeaceEstablished', relation },
  ];
  after.economy.gold += gold;
  // The engine quotes no price for an empire not met, which this early game has not.
  if (kind === 'Alliance') after.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === 1)!.upkeep = 4;
  const moments = momentsForTurn(events, 0, before, after);
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal',
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: null, focus: null, net: null, lastHash: `fixture-treaty-${kind}`,
    report: { turn: turn - 1, hash: `fixture-treaty-${kind}`, events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  window.__feelLog = [];
  playTurnSounds(useGame.getState().report!, 0, after, before, () => true);
  return events;
}

/**
 * Barbarians break into your capital and loot it: the map's loot effect (Gold carried out to the raider), then the
 * first-raid film (unless this game has seen it) and the looted city's card.
 */
export async function raidCelebrationFixture(): Promise<void> {
  const { client, before, after } = await startCelebrationFixture();
  const city = after.cities.find((c) => c.owner === 0 && c.is_capital)!;
  const from = { q: city.pos.q + 1, r: city.pos.r };
  const events: Event[] = [
    { type: 'Battle', attacker: 900, attacker_owner: 255, defender: { kind: 'City', city: city.id, owner: 0 }, at: city.pos, attacker_at: from,
      damage_to_attacker: 6, damage_to_defender: 40, defender_hp_after: 0, attacker_hp_after: 70, ranged: false, meeting: false } as Event,
    { type: 'CityLooted', city: city.id, owner: 0, at: city.pos, gold: 40, population_lost: 1 },
  ];
  after.economy.gold = Math.max(0, after.economy.gold - 40);
  const moments = momentsForTurn(events, 0, before, after);
  // As the store resolves a turn: your fights queued one at a time (#2097 Part 2), kept for a replay from a loss.
  const plan = buildCombatPlan(events, before, after, { queue: true });
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    fights: plan?.queue ? { turn: after.turn - 1, beats: plan.queue.beats } : null,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal',
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: plan ? { start: performance.now(), duration: 0, paths: new Map(), plan, moments: null } : null,
    focus: { hex: city.pos, seq: 1 }, net: null, lastHash: 'fixture-raid',
    report: { turn: after.turn - 1, hash: 'fixture-raid', events: [events], moments: [moments], lines: [formatEvents(events.slice(1), contextFromViews(before, after))] },
  });
}

/**
 * A turn of losses (#2097): rival air strikes destroy two of your units. The strikes play on the map as aircraft on a
 * bomb run, and the Losses card names what you lost and to whom. `story`: the same turn
 * also finds a ruin's hoard (a major story card), which waits for your fights.
 */
export async function lossesCelebrationFixture({ story = false }: { story?: boolean } = {}): Promise<Event[]> {
  const { client, before, after } = await startCelebrationFixture();
  const rival = after.players.find((p) => p.team !== after.team)!;
  for (const v of [before, after]) v.diplomacy = { ...v.diplomacy, met: [...new Set([...(v.diplomacy.met ?? []), rival.team])] };
  const lost = after.units.filter((u) => u.owner === 0).slice(0, 2);
  const events: Event[] = lost.flatMap((u, i) => [
    { type: 'Battle', attacker: 900 + i, attacker_owner: rival.id, defender: { kind: 'Unit', unit: u.id, owner: 0, unit_kind: u.kind }, at: u.pos,
      damage_to_attacker: 0, damage_to_defender: u.hp, defender_hp_after: 0, attacker_hp_after: 100, ranged: true, air_strike: true, meeting: false,
      attacker_strength: { total: 40, parts: [['Base', 40]] }, defender_strength: { total: 10, parts: [['Base', 10]] }, attacker_roll: 0, defender_roll: 0 } as unknown as Event,
    { type: 'UnitDestroyed', unit: u.id, owner: 0, unit_kind: u.kind, at: u.pos } as Event,
  ]);
  if (story) {
    const city = after.cities.find((c) => c.owner === 0)!;
    events.push({ type: 'RuinExplored', unit: 2, owner: 0, at: city.pos,
      reward: { kind: 'Gold', amount: 40, balance: 80, affordable: { city: city.id, item: { kind: 'Unit', unit: 'Spearman' }, cost: 60 } } });
    after.economy.gold = 80;
  }
  after.units = after.units.filter((u) => !lost.includes(u));
  const moments = momentsForTurn(events, 0, before, after);
  // As the store resolves a turn: your fights queued one at a time (#2097 Part 2), kept for a replay from a loss.
  const plan = buildCombatPlan(events, before, after, { queue: true });
  for (const b of plan?.queue?.beats ?? []) b.label = fightLabel(b.events, 0, before, after);
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    fights: plan?.queue ? { turn: after.turn - 1, beats: plan.queue.beats } : null,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal',
    reportOpen: false, reportFocus: undefined, techOpen: false, vpExpanded: false, busy: null, error: null,
    anim: plan ? { start: performance.now(), duration: 0, paths: new Map(), plan, moments: null } : null,
    focus: { hex: lost[0]?.pos ?? after.cities[0].pos, seq: 1 }, net: null, lastHash: 'fixture-losses',
    report: { turn: after.turn - 1, hash: 'fixture-losses', events: [events], moments: [moments], lines: [formatEvents(events, contextFromViews(before, after))] },
  });
  return events;
}

/** A Losses card over the game that is already open (a loaded save), for layouts only a long game reaches. */
export function lossesOverOpenGame(): void {
  const st = useGame.getState();
  const seat = st.seat ?? 0, views = [...st.views!];
  const before = views[seat], after = structuredClone(before);
  const lost = after.units.filter((u) => u.owner === after.me).slice(0, 2);
  const events = lost.map((u) => ({ type: 'UnitDestroyed', unit: u.id, owner: after.me, unit_kind: u.kind, at: u.pos } as Event));
  after.units = after.units.filter((u) => !lost.includes(u));
  views[seat] = after;
  const each = <T,>(v: T) => views.map(() => v);
  useGame.setState({ views, reportOpen: false, anim: null, lastHash: 'fixture-losses-open',
    report: { turn: after.turn - 1, hash: 'fixture-losses-open', events: each(events), moments: each(momentsForTurn(events, after.me, before, after)), lines: each(formatEvents(events, contextFromViews(before, after))) } });
}
