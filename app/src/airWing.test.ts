import { battleCues } from './map/cues';
import { empireOfPlayer } from './empires';
import { beforeAll, describe, expect, it } from 'vitest';
import { addCity, addUnit, arenaView } from './test/arenaView';
import { holdAfterEdit, settleHealing, withAirHealing, aircraftNeedingOrders, airChoices, airUpgrades, upgradeEffect, airHeadline, airRestingHeal, airTurnsToHeal, airOverlayFor, airState, fightersOnGuard, noTargetReason, peaceStrikeText, peaceWord, pickerCandidates, rebaseOptions, readyNotice, reconBlocker, reconTargets, spotsIn, strikeRange, strikeTargets, guardRange, type Hold } from './airWing';
import { armyRows } from './armyUpgrades';
import { nextDecision, pendingDecisions } from './turnFlow';
import { momentsForTurn } from './celebrate/moments';
import { contextFromViews, formatEvent } from './format';
import { distance, fromOffset, tileIndex } from './hex';
import { describeOrder } from './orders';
import type { AircraftView, AirPick, BattleForecast, CityView, Event, Order, PlayerView } from './types';
import { stockRow } from './test/stockFixture';
import { meetEveryone } from './test/meetEveryone';

let base: PlayerView;
beforeAll(async () => {
  // Air strikes come from empires at War with you, so every empire is met here.
  base = meetEveryone(await arenaView());
  // Keep a single Athens for the possessive-copy fixture regardless of lobby rotation.
  const rival = base.players.find((p) => p.id === 2)!;
  const athens = base.players.find((p) => p.faction === 'Athens');
  if (athens) athens.faction = rival.faction;
  rival.faction = 'Athens';
});

const HOME = fromOffset(8, 8);
/** Bern with a Fighter (id 50) and a Bomber (id 51) in the hangar; an enemy Spearman `tiles` east of it, when given. */
function wing(tiles: number | null = null, extra: (v: PlayerView, city: CityView) => void = () => {}) {
  const v = JSON.parse(JSON.stringify(base)) as PlayerView;
  const city = addCity(v, 0, 'Bern', HOME);
  v.aircraft = [
    { id: 50, owner: 0, kind: 'Fighter', city: city.id, hp: 100 },
    { id: 51, owner: 0, kind: 'Bomber', city: city.id, hp: 100 },
  ] satisfies AircraftView[];
  if (tiles !== null) addUnit(v, 2, 'Spearman', fromOffset(8 + tiles, 8));
  extra(v, city);
  return { v, city, fighter: v.aircraft[0], bomber: v.aircraft[1] };
}
/** The War declarations core offers on `teams`, each starting on `turn` (this turn on a rival, next turn on an ally). */
const wars = (teams: number[], turn: number) => teams.map((against) => ({ order: { type: 'DeclareWar', against, breach: false }, effective_turn: turn, cost: 0, betrayal: false }));
const held = (v: PlayerView, ...planes: number[]): Hold => ({ turn: v.turn, planes });

describe('what an aircraft is doing, in plain words', () => {
  it('a Fighter with nothing to strike is on guard, and still needs orders until it is answered', () => {
    const { v, city, fighter } = wing();
    const state = airState(v, city, fighter, [], undefined);
    expect(state).toMatchObject({ kind: 'guard', targets: 0, held: false });
    expect(airHeadline(fighter, city, state)).toBe('Air superiority: covers 5 tiles around Bern');
    // Unanswered it is a decision (like any idle unit); "stay on guard" moves it to This Turn.
    expect(fightersOnGuard(v, [], undefined)).toEqual([]);
    expect(aircraftNeedingOrders(v, [], undefined).map((a) => [a.plane.id, a.targets])).toEqual([[50, 0], [51, 0]]);
    expect(fightersOnGuard(v, [], held(v, 50)).map((g) => g.plane.id)).toEqual([50]);
    expect(aircraftNeedingOrders(v, [], held(v, 50, 51))).toEqual([]);
  });

  it('a patrolling Fighter stays active across raids while a waiting Bomber wakes for targets', () => {
    const { v, city, fighter, bomber } = wing();
    const asleep: Hold = { turn: v.turn - 3, planes: [], asleep: [50, 51] };
    expect(airState(v, city, fighter, [], asleep)).toMatchObject({ kind: 'guard', held: true, asleep: true });
    expect(airState(v, city, bomber, [], asleep)).toMatchObject({ kind: 'idle', held: true, asleep: true });
    expect(airHeadline(bomber, city, airState(v, city, bomber, [], asleep))).toBe('Waiting: wakes when an enemy is within reach');
    expect(aircraftNeedingOrders(v, [], asleep)).toEqual([]);
    expect(fightersOnGuard(v, [], asleep).map((g) => g.plane.id)).toEqual([50]);
    // An enemy in reach wakes only the Bomber.
    const near = wing(2);
    expect(airState(near.v, near.city, near.bomber, [], asleep)).toMatchObject({ kind: 'ready', targets: 1 });
    expect(aircraftNeedingOrders(near.v, [], asleep).map((a) => a.plane.id)).toEqual([51]);
    const before = structuredClone(near.v);
    near.fighter.hp -= 50;
    const after = settleHealing({ [near.v.me]: asleep }, [near.v], [before]);
    expect(aircraftNeedingOrders(near.v, [], after[near.v.me]).map((a) => a.plane.id)).toEqual([50, 51]);
  });

  it('stands healing Fighters down every turn and never replaces an explicit order', () => {
    const { v, fighter } = wing(2);
    fighter.hp = 50;
    const healing: Hold = { turn: v.turn, planes: [], healing: [50] };
    expect(fightersOnGuard(v, [], healing)).toEqual([]);
    const overlay = airOverlayFor(v, fighter.city, { plane: null, what: null, hover: null }, [], [], healing);
    expect(overlay?.rings.map((ring) => ring.radius)).toEqual([8]);
    for (const what of ['recon', 'rebase'] as const) {
      const open = airOverlayFor(v, fighter.city, { plane: fighter.id, what, hover: null }, [], [], healing);
      expect(open?.pickKind).toBe(what);
      expect(open?.rings).toHaveLength(2);
    }
    expect(withAirHealing(v, [], healing)).toEqual([{ type: 'AirHeal', plane: 50 }]);
    const orders: Order[] = [{ type: 'AirRecon', plane: 50, target: HOME }];
    expect(withAirHealing(v, orders, healing)).toEqual(orders);
    fighter.hp = 100;
    expect(withAirHealing(v, [], healing)).toEqual([]);
  });

  it('a Fighter reaches 5 tiles, a Bomber 8: an enemy at 6 tiles is only the Bomber\'s target', () => {
    const near = wing(5), far = wing(6);
    expect(airState(near.v, near.city, near.fighter, [], undefined)).toMatchObject({ kind: 'ready', targets: 1 });
    expect(airHeadline(near.fighter, near.city, airState(near.v, near.city, near.fighter, [], undefined))).toBe('1 target within 5 tiles');
    expect(airState(far.v, far.city, far.fighter, [], undefined)).toMatchObject({ kind: 'guard', targets: 0 });
    expect(airState(far.v, far.city, far.bomber, [], undefined)).toMatchObject({ kind: 'ready', targets: 1 });
    expect(airHeadline(far.bomber, far.city, airState(far.v, far.city, far.bomber, [], undefined))).toBe('1 target within 8 tiles');
    const beyond = wing(9);
    expect(airState(beyond.v, beyond.city, beyond.bomber, [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(airHeadline(beyond.bomber, beyond.city, airState(beyond.v, beyond.city, beyond.bomber, [], undefined))).toBe('No targets within 8 tiles');
  });

  it('a teammate\'s unit is never a target, and the reason names what is missing', () => {
    const { v, city, bomber } = wing(null, (view) => { addUnit(view, 1, 'Spearman', fromOffset(10, 8)); });
    expect(airState(v, city, bomber, [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(noTargetReason(v, city, 'Bomber')).toBe('No enemy unit or city is visible within 8 tiles of Bern.');
  });

  it('a rival you are not at war with is named as the reason', () => {
    const { v, city } = wing(2, (view) => {
      const team = view.players.find((p) => p.id === 2)!.team;
      view.diplomacy = { ...view.diplomacy, legacy: false, relations: [{ a: 0, b: team, state: 'Peace' }], actions: wars([team], view.turn) } as unknown as PlayerView['diplomacy'];
    });
    expect(airState(v, city, v.aircraft![1], [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(noTargetReason(v, city, 'Bomber')).toMatch(/within reach: declare War to strike/);
  });

  it('an empire you have not met is never named, though an ally\'s sight shows it (#2805)', () => {
    const { v, city, bomber } = wing(2, (view) => {
      addUnit(view, 1, 'Spearman', fromOffset(11, 8));
      addCity(view, 2, 'Sardis', fromOffset(12, 8));
      view.players.forEach((p) => { p.team = p.id; });
      view.team = 0;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1], strangers: [], relations: [] } as unknown as PlayerView['diplomacy'];
    });
    const met = empireOfPlayer(v, 1);
    expect(spotsIn(v, city, 8).peaceful.map((s) => s.name).sort()).toEqual(['Sardis · Unknown\u00a0empire', 'Spearman · Unknown\u00a0empire', `Spearman · ${met.split(' · ')[0]}`].sort());
    expect(airHeadline(bomber, city, airState(v, city, bomber, [], undefined), v)).toBe(`${met} and an unknown empire are within reach, but at Peace`);
    v.diplomacy!.met = [];
    expect(airChoices(v, city, bomber, [], [], undefined).status).toBe('Needs orders · At Peace with 2\u00a0unknown empires');
    expect(noTargetReason(v, city, 'Bomber')).toBe('2 unknown empires are within reach: declare War on one to strike it. You can strike the same turn.');
    v.units = v.units.filter((u) => u.owner !== 1);
    expect(noTargetReason(v, city, 'Bomber')).toBe('An unknown empire is within reach: declare War to strike. You can strike the same turn.');
    expect(airChoices(v, city, bomber, [], [], undefined).status).toBe('Needs orders · At Peace with an\u00a0unknown empire');
  });

  it('three or more empires at Peace in reach are counted, not listed (#2805)', () => {
    const { v, city, bomber } = wing(null, (view) => {
      for (const owner of [1, 2, 3]) addUnit(view, owner, 'Spearman', fromOffset(9 + owner, 8));
      view.players.forEach((p) => { p.team = p.id; });
      view.team = 0;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1, 2], strangers: [], relations: [], actions: wars([1, 2, 3], view.turn) } as unknown as PlayerView['diplomacy'];
    });
    expect(airChoices(v, city, bomber, [], [], undefined).status).toBe('Needs orders · At Peace with 3 empires');
    expect(airHeadline(bomber, city, airState(v, city, bomber, [], undefined), v)).toBe('3 empires are within reach, but at Peace');
    expect(noTargetReason(v, city, 'Bomber')).toBe('3 empires are within reach: declare War on one to strike it. You can strike the same turn.');
    // A War is with a whole team, so allies in one team leave nothing to choose.
    v.players.forEach((p) => { if (p.id !== v.me) p.team = 1; });
    expect(noTargetReason(v, city, 'Bomber')).toBe('3 empires are within reach: declare War to strike. You can strike the same turn.');
  });

  it('War on an ally starts next turn, so the hint offers no strike this turn; under a Peace guarantee it says no War can be declared (#2805)', () => {
    const { v, city, bomber } = wing(null, (view) => {
      for (const owner of [1, 2]) addUnit(view, owner, 'Spearman', fromOffset(9 + owner, 8));
      view.players.forEach((p, i) => { p.team = p.id; p.faction = (['India', 'Mongols', 'Switzerland', 'Sparta'] as const)[i]; });
      view.team = 0;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1, 2], strangers: [], relations: [], actions: [...wars([1], view.turn + 1), ...wars([2], view.turn)] } as unknown as PlayerView['diplomacy'];
    });
    const why = (orders: Order[] = []) => noTargetReason(v, city, 'Bomber', orders);
    expect(why()).toBe('The Mongols and Switzerland are within reach: declare War on one to strike it. War on an ally starts next turn.');
    expect(airChoices(v, city, bomber, [], [], undefined).status).toBe('Needs orders · At Peace with the Mongols and Switzerland');
    // With War on the ally queued, only the others are left to declare on, and the picker's rows say when each strike can happen.
    const queued: Order[] = [{ type: 'DeclareWar', against: 1, breach: false }];
    expect(why(queued)).toBe('The Mongols and Switzerland are within reach: declare War on Switzerland to strike. You can strike the same turn.');
    expect([peaceStrikeText(v, 1, []), peaceStrikeText(v, 1, queued), peaceStrikeText(v, 2, queued)])
      .toEqual(['Declare War, strike next turn', 'War starts next turn', 'Declare War and strike']);
    addUnit(v, 3, 'Spearman', fromOffset(12, 8));
    expect(why(queued)).toBe('3 empires are within reach: declare War on one of the others to strike it. You can strike the same turn.');
    v.units = v.units.filter((u) => u.owner !== 2 && u.owner !== 3);
    expect(why()).toBe('The Mongols are within reach: declare War to strike next turn.');
    expect(why(queued)).toBe('The Mongols are within reach, but at Peace: War starts next turn.');
    v.diplomacy.actions.forEach((a) => { a.blocked_reason = 'Peace is guaranteed'; });
    expect(why()).toBe("The Mongols are within reach, but at Peace: you can't declare War now.");
    expect(peaceStrikeText(v, 1, [])).toBe("Can't declare War now");
    // A Peace guarantee says when it ends: `guarantee_until` is the first turn War can be declared.
    const relation = { a: 0, b: 1, state: 'Peace', guarantee_until: v.turn + 6 } as unknown as PlayerView['diplomacy']['relations'][number];
    v.diplomacy.relations.push(relation);
    expect(why()).toBe(`The Mongols are within reach, but at Peace: you can't declare War before turn ${v.turn + 6}.`);
    expect(peaceStrikeText(v, 1, [])).toBe(`No War before turn ${v.turn + 6}`);
    relation.guarantee_until = v.turn;
    v.players.find((p) => p.id === 1)!.faction = 'Athens';
    expect(why()).toBe("Athens is within reach, but at Peace: you can't declare War now.");
  });

  it('Strike leads only when something in reach can be struck or have War declared on it (#2805)', () => {
    const { v, city, bomber, fighter } = wing(null, (view) => {
      for (const owner of [1, 2]) addUnit(view, owner, 'Spearman', fromOffset(9 + owner, 8));
      view.players.forEach((p) => { p.team = p.id; });
      view.team = 0;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1, 2], strangers: [], relations: [], actions: [...wars([1], view.turn + 1), ...wars([2], view.turn)] } as unknown as PlayerView['diplomacy'];
    });
    const leads = (plane = bomber, orders: Order[] = [], shown: AirPick | null = null) => {
      const c = airChoices(v, city, plane, orders, [], undefined, shown);
      expect(c.inReach).toBeGreaterThan(0);
      return [c.strikePrimary && 'strike', c.healPrimary && 'heal', c.holdPrimary && 'hold'].filter(Boolean);
    };
    expect(leads()).toEqual(['strike']);
    // A Peace guarantee on one of them leaves War on the other to declare.
    v.diplomacy.actions[1].blocked_reason = 'Peace is guaranteed';
    expect(leads()).toEqual(['strike']);
    // With War on that ally queued for next turn, nothing is left to do about either.
    expect(leads(bomber, [{ type: 'DeclareWar', against: 1, breach: false }])).toEqual(['hold']);
    v.diplomacy.actions[0].blocked_reason = 'Peace is guaranteed';
    expect([leads(), leads(fighter)]).toEqual([['hold'], ['hold']]);
    // Opening the list, which only says why, keeps that answer filled; Recon and Rebase wait for a pick.
    expect([leads(bomber, [], 'strike'), leads(bomber, [], 'recon'), leads(bomber, [], 'rebase')]).toEqual([['hold'], [], []]);
    bomber.hp = 60;
    expect([leads(), leads(bomber, [], 'strike')]).toEqual([['heal'], ['heal']]);
  });

  it('an ally in reach is called allied, not at Peace (#2805)', () => {
    const { v, city, bomber } = wing(null, (view) => {
      for (const owner of [1, 2]) addUnit(view, owner, 'Spearman', fromOffset(9 + owner, 8));
      view.players.forEach((p, i) => { p.team = p.id; p.faction = (['India', 'Mongols', 'Switzerland', 'Sparta'] as const)[i]; });
      view.team = 0;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1, 2], strangers: [], relations: [{ a: 0, b: 1, state: 'Alliance' }, { a: 0, b: 2, state: 'Peace' }],
        actions: [...wars([1], view.turn + 1), ...wars([2], view.turn)] } as unknown as PlayerView['diplomacy'];
    });
    const says = () => [airChoices(v, city, bomber, [], [], undefined).status, airHeadline(bomber, city, airState(v, city, bomber, [], undefined), v), noTargetReason(v, city, 'Bomber')];
    // One ally and one empire at Peace: neither word is true of both.
    expect(says()).toEqual(['Needs orders · Not at War with the Mongols and Switzerland', 'The Mongols and Switzerland are within reach, but not at War with you',
      'The Mongols and Switzerland are within reach: declare War on one to strike it. War on an ally starts next turn.']);
    v.units = v.units.filter((u) => u.owner !== 2);
    expect(says()).toEqual(['Needs orders · Allied with the Mongols', 'The Mongols are within reach, but allied with you',
      'The Mongols are within reach, but allied with you: declare War to strike next turn.']);
    expect(peaceWord(v, spotsIn(v, city, 8).peaceful)).toBe('allied');
  });

  it('spared barbarians are in reach but ask for no answer, and the reason says so', () => {
    const { v, city, fighter, bomber } = wing(null, (view) => {
      view.players.find((p) => p.id === view.me)!.faction = 'Celts';
      addUnit(view, 2, 'Spearman', fromOffset(10, 8));
      view.units[view.units.length - 1].owner = 255;
    });
    expect(airState(v, city, fighter, [], undefined)).toMatchObject({ kind: 'guard', targets: 0 });
    expect(airState(v, city, bomber, [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(noTargetReason(v, city, 'Fighter')).toBe("Only barbarians are within 5 tiles of Bern, and they don't attack you. You can still strike them.");
  });

  it('the headline never says "No targets" over a list of at-Peace targets (8.9.6 UI review)', () => {
    const { v, city, bomber } = wing(2, (view) => {
      view.diplomacy = { ...view.diplomacy, legacy: false, relations: [{ a: 0, b: view.players.find((p) => p.id === 2)!.team, state: 'Peace' }] } as PlayerView['diplomacy'];
    });
    const state = airState(v, city, bomber, [], undefined);
    const headline = airHeadline(bomber, city, state, v);
    expect(headline).toMatch(/ within reach, but at Peace$/);
    expect(headline).not.toMatch(/No targets/);
    // The status line says it in the fewest words (#2131).
    expect(airChoices(v, city, bomber, [], [], undefined).status).toMatch(/^Needs orders · At Peace with [^,]+$/);
  });

  it('an ordered strike or rebase is its own state, and a Fighter that strikes says it will not intercept', () => {
    const { v, city, fighter, bomber } = wing(2);
    const strike: Order = { type: 'AirStrike', plane: 50, target: fromOffset(10, 8) };
    const state = airState(v, city, fighter, [strike], undefined);
    expect(state.kind).toBe('ordered');
    expect(airHeadline(fighter, city, state)).toBe('Striking this turn, so it will not intercept');
    expect(airHeadline(bomber, city, airState(v, city, bomber, [{ type: 'AirStrike', plane: 51, target: fromOffset(10, 8) }], undefined))).toBe('Striking this turn');
    // At a city with an Air Defence, each ordered strike says what becomes of it: the lowest id's is stopped (#2519).
    const city2 = addCity(v, 2, 'Nicaea', fromOffset(9, 8));
    city2.has_air_defence = true;
    const at = (plane: number): Order => ({ type: 'AirStrike', plane, target: city2.pos });
    const says = (plane: typeof bomber, orders: Order[]) => airHeadline(plane, city, airState(v, city, plane, orders, undefined), v, orders);
    expect(says(bomber, [at(51)])).toBe('Striking this turn · Air Defence stops the strike');
    expect(says(bomber, [at(51), at(50)])).toBe('Striking this turn · Air Defence stops your other strike');
    expect(says(fighter, [at(51), at(50)])).toBe('Striking this turn · Air Defence stops the strike');
    expect(says({ ...bomber, kind: 'StealthBomber' }, [at(51)])).toBe('Striking this turn');
    expect(airChoices(v, city, bomber, [at(51)], [], undefined).stopped).toBe(true);
    expect(airChoices(v, city, bomber, [at(51), at(50)], [], undefined).stopped).toBe(false);
    // A teammate's older aircraft in reach may strike first, and their orders are not in the view (#2532).
    const mate = addCity(v, 1, 'Zurich', fromOffset(8, 10));
    const withMate = (id: number, kind: AircraftView['kind'], from = mate) => {
      v.aircraft = [...v.aircraft!.filter((a) => a.owner === 0), { id, owner: 1, kind, city: from.id, hp: 100 }];
      return says(bomber, [at(51)]);
    };
    expect(withMate(49, 'Bomber')).toBe('Striking this turn · Air Defence may stop it');
    expect(airChoices(v, city, bomber, [at(51)], [], undefined).stopped).toBe(true);
    expect(says(bomber, [at(51), at(50)])).toBe('Striking this turn · Air Defence stops another strike');
    const stops = 'Striking this turn · Air Defence stops the strike';
    expect(withMate(52, 'Bomber')).toBe(stops);
    expect(withMate(49, 'StealthBomber')).toBe(stops);
    expect(withMate(49, 'Bomber', addCity(v, 1, 'Basel', fromOffset(8, 24)))).toBe(stops);
    // An ordered Fighter is not on guard.
    expect(fightersOnGuard(v, [strike], undefined)).toEqual([]);
  });
});

describe('Recon', () => {
  it('lights every on-map tile from 1 to the aircraft\'s strike range of its city', () => {
    const { v, city, fighter, bomber } = wing();
    const f = reconTargets(v, city, fighter.kind);
    const b = reconTargets(v, city, bomber.kind);
    expect(f.length).toBe(3 * 5 * 6);
    expect(b.length).toBe(3 * 8 * 9);
    expect([...f, ...b].every((at) => distance(at, city.pos) >= 1 && distance(at, city.pos) <= (f.includes(at) ? 5 : 8))).toBe(true);
    const open = airOverlayFor(v, city.id, { plane: 51, what: 'recon', hover: null })!;
    expect(open.pickKind).toBe('recon');
    expect(open.candidates).toEqual(b);
    expect(pickerCandidates(v, city, bomber, 'recon').map((c) => c.at)).toEqual(b);
  });

  it('tiles off the map are not offered', () => {
    const { v, city, bomber } = wing(null, (_view, c) => { c.pos = fromOffset(1, 1); });
    const targets = reconTargets(v, city, bomber.kind);
    expect(targets.length).toBeLessThan(3 * 8 * 9);
    expect(targets.every((at) => tileIndex(at, v.width, v.height) >= 0)).toBe(true);
  });

  it('an ordered Recon is its own state: the Fighter still guards, the Bomber scouts', () => {
    const { v, city, fighter, bomber } = wing();
    const order = (plane: number): Order => ({ type: 'AirRecon', plane, target: fromOffset(12, 8) });
    expect(airState(v, city, fighter, [order(50)], undefined).kind).toBe('ordered');
    expect(airHeadline(fighter, city, airState(v, city, fighter, [order(50)], undefined))).toBe('Scouting this turn; it still guards');
    expect(airHeadline(bomber, city, airState(v, city, bomber, [order(51)], undefined))).toBe('Scouting this turn');
    expect(aircraftNeedingOrders(v, [order(50)], undefined).map((a) => a.plane.id)).toEqual([51]);
    expect(describeOrder(order(51), v)).toMatch(/^Bomber: recon of /);
  });

  it('says why it is unavailable', () => {
    const { v, city, bomber } = wing();
    expect(reconBlocker(v, city, bomber, [])).toBeNull();
    expect(reconBlocker(v, city, bomber, [{ type: 'AirStrike', plane: 51, target: fromOffset(10, 8) }])).toContain('already has an order this turn');
    expect(reconBlocker({ ...v, finished: true }, city, bomber, [])).toContain('game is over');
  });
});

describe('the Return queue', () => {
  it('every idle Bomber or Fighter needs orders like a unit, with or without a target in reach', () => {
    const { v } = wing(2);
    const list = pendingDecisions(v, [], []);
    expect(list.filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([50, 51]);
    expect(list.find((d) => d.kind === 'air')).toMatchObject({ kind: 'air', city: v.cities[0].id, label: 'Fighter in Bern: 1 target within 5 tiles, strike or establish air superiority' });
    expect(list.filter((d) => d.kind === 'air')[1].label).toBe('Bomber in Bern: 1 target within 8 tiles, strike or hold');
    // A Stealth Bomber reaches the whole map; every kind of fighter can stay on guard.
    v.aircraft![0].kind = 'StealthFighter'; v.aircraft![1].kind = 'StealthBomber';
    expect(pendingDecisions(v, [], []).filter((d) => d.kind === 'air').map((d) => d.label)).toEqual([
      'Stealth Fighter in Bern: 1 target within 7 tiles, strike or establish air superiority', 'Stealth Bomber in Bern: 1 target visible, strike or hold']);
    // Nothing in reach: it is still in the queue, so the player knows it exists.
    const idle = pendingDecisions(wing().v, [], []).filter((d) => d.kind === 'air');
    expect(idle.map((d) => d.id)).toEqual([50, 51]);
    expect(idle.map((d) => d.label)).toEqual(['Fighter in Bern: needs orders', 'Bomber in Bern: needs orders']);
  });

  it('holding an aircraft answers it for this turn only', () => {
    const { v } = wing(2);
    const answered = pendingDecisions(v, [], [], { humans: [0], orders: [[]], errors: [[]], airHeld: { 0: held(v, 50) } });
    expect(answered.filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([51]);
    const stale = pendingDecisions(v, [], [], { humans: [0], orders: [[]], errors: [[]], airHeld: { 0: { turn: v.turn - 1, planes: [50, 51] } } });
    expect(stale.filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([50, 51]);
    // The held Fighter is on guard (This Turn lists it); the held Bomber simply holds.
    expect(fightersOnGuard(v, [], held(v, 50)).map((g) => g.plane.id)).toEqual([50]);
  });

  it('an order answers it, and an invalid order does not hide it from the player', () => {
    const { v } = wing(2);
    const strike: Order = { type: 'AirStrike', plane: 51, target: fromOffset(10, 8) };
    expect(pendingDecisions(v, [strike], []).filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([50]);
    expect(pendingDecisions(v, [strike], [{ index: 0, message: 'out of range' }]).filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([50, 51]);
  });

  it('a rebase answers it too', () => {
    const { v } = wing();
    expect(pendingDecisions(v, [{ type: 'Rebase', plane: 51, to: 7 }], []).filter((d) => d.kind === 'air').map((d) => d.id)).toEqual([50]);
  });

  it('Return goes to the aircraft after units and before idle cities', () => {
    const { v } = wing(2);
    const list = pendingDecisions(v, [], []);
    const first = nextDecision(list, null)!;
    expect(first.kind).toBe(list[0].kind);
    expect(list.map((d) => d.kind).indexOf('air')).toBeLessThan(list.findIndex((d) => d.kind === 'city') === -1 ? 99 : list.findIndex((d) => d.kind === 'city'));
  });

  it('a finished game and rival aircraft ask nothing', () => {
    const { v } = wing(2);
    expect(aircraftNeedingOrders({ ...v, finished: true }, [], undefined)).toEqual([]);
    const rival = JSON.parse(JSON.stringify(v)) as PlayerView;
    rival.aircraft = rival.aircraft!.map((a) => ({ ...a, owner: 2 }));
    expect(aircraftNeedingOrders(rival, [], undefined)).toEqual([]);
  });
});

describe('the map', () => {
  it('omits the Stealth Bomber strike ring while showing Stealth Fighter strike and guard ranges', () => {
    const { v, city } = wing(2);
    v.aircraft![0].kind = 'StealthBomber';
    v.aircraft![1].kind = 'StealthFighter';
    expect(airOverlayFor(v, city.id, { plane: null, what: null, hover: null })!.rings.map((r) => [r.radius, r.label])).toEqual([
      [7, 'Stealth Fighter Air Superiority and strikes within 7 tiles'],
    ]);
  });

  it('gives Stealth Bombers map-wide strike, recon, and threat reach', () => {
    const { v, city } = wing(1, (view) => {
      view.width = 40;
      view.height = 16;
      view.units = [];
      addUnit(view, 2, 'Infantry', fromOffset(35, 8));
    });
    v.aircraft![0].kind = 'StealthBomber';
    const plane = v.aircraft![0];
    const state = airState(v, city, plane, [], undefined);
    expect(state).toEqual({ kind: 'ready', targets: 1 });
    expect(airHeadline(plane, city, state, v)).toBe('1 target visible');
    expect(pickerCandidates(v, city, plane, 'strike')).toEqual([{ at: fromOffset(35, 8) }]);
    expect(reconTargets(v, city, 'StealthBomber')).toHaveLength(40 * 16 - 1);
    expect(readyNotice('StealthBomber', city.name).effect).toContain('anywhere on the map');
  });
  it('rings what the city\'s aircraft cover: the Bomber 8, the Fighter\'s guard and strike 5', () => {
    const { v, city } = wing(2);
    const overlay = airOverlayFor(v, city.id, { plane: null, what: null, hover: null })!;
    expect(overlay.rings.map((r) => [r.radius, r.line])).toEqual([[8, 'solid'], [5, 'dashed']]);
    expect(overlay.rings.map((r) => r.label)).toEqual(['Bomber strikes 8 tiles', 'Fighter Air Superiority and strikes within 5 tiles']);
    expect(overlay.pickKind).toBeNull();
    // Only a Bomber in the hangar: one ring.
    v.aircraft = v.aircraft!.filter((a) => a.kind === 'Bomber');
    expect(airOverlayFor(v, city.id, { plane: null, what: null, hover: null })!.rings.map((r) => r.radius)).toEqual([8]);
    // A city with no aircraft, or one that is not yours, draws nothing.
    expect(airOverlayFor(wing().v, 999, { plane: null, what: null, hover: null })).toBeNull();
  });

  it('an open strike picker rings its candidates: the Fighter\'s are the ones within 5', () => {
    const { v, city } = wing(2, (view) => { addUnit(view, 2, 'Spearman', fromOffset(15, 8)); });
    const f = airOverlayFor(v, city.id, { plane: 50, what: 'strike', hover: null })!;
    const b = airOverlayFor(v, city.id, { plane: 51, what: 'strike', hover: null })!;
    expect(f.pickKind).toBe('strike');
    expect(f.candidates).toEqual([fromOffset(10, 8)]);
    expect(b.candidates).toEqual([fromOffset(10, 8), fromOffset(15, 8)]);
    expect(pickerCandidates(v, city, v.aircraft![0], 'rebase')).toEqual([]);
  });

  it('rebase options include own cities at any distance', () => {
    const { v, city, bomber } = wing();
    const far = addCity(v, 0, 'Distant', fromOffset(60, 8));
    expect(rebaseOptions(v, city).map((option) => option.city.id)).toContain(far.id);
    expect(pickerCandidates(v, city, bomber, 'rebase').map((c) => c.city?.id)).toContain(far.id);
  });

  it('rebase options count hangar aircraft and valid queued rebases, while explaining full cities', () => {
    const { v, city, bomber } = wing();
    const destination = addCity(v, 0, 'Emain Macha', fromOffset(12, 8));
    v.aircraft!.push({ id: 52, owner: 0, kind: 'Bomber', city: destination.id, hp: 100 });
    const queued: Order[] = [{ type: 'Rebase', plane: 50, to: destination.id }, { type: 'Rebase', plane: 51, to: destination.id }];
    const options = rebaseOptions(v, city, queued, [{ index: 1 }]);
    expect(options.find((option) => option.city.id === destination.id)).toMatchObject({ city: destination, count: 2, queued: 1, cap: 2, available: false });
    expect(rebaseOptions(v, city, queued).find((option) => option.city.id === destination.id)).toMatchObject({ count: 3, queued: 2, available: false });
    expect(pickerCandidates(v, city, bomber, 'rebase', queued)).toEqual([]);
  });

  it('makes room to rebase into a full hangar after a valid aircraft disband', () => {
    const { v, city, bomber } = wing();
    const destination = addCity(v, 0, 'Emain Macha', fromOffset(12, 8));
    v.aircraft!.push({ ...bomber, id: 52, city: destination.id }, { ...bomber, id: 53, city: destination.id });
    const disband: Order = { type: 'DisbandUnit', unit: 52 };
    const destinationOption = (orders: Order[], errors: { index: number }[] = []) =>
      rebaseOptions(v, city, orders, errors).find((option) => option.city.id === destination.id);

    expect(destinationOption([])).toMatchObject({ count: 2, available: false });
    expect(destinationOption([disband])).toMatchObject({ count: 1, available: true });
    expect(destinationOption([disband], [{ index: 0 }])).toMatchObject({ count: 2, available: false });
    expect(destinationOption([{ type: 'Rebase', plane: 52, to: city.id }, disband])).toMatchObject({ count: 2, available: false });
  });

  it('excludes final-turn razing destinations from rebase options, respecting queued start/stop and Settler buys', () => {
    const { v, city, bomber } = wing();
    const destination = addCity(v, 0, 'Emain Macha', fromOffset(12, 8));
    destination.population = 1;
    const option = (orders: Order[] = []) =>
      rebaseOptions(v, city, orders).find((o) => o.city.id === destination.id);

    // Free hangar normally available.
    expect(option([])).toMatchObject({ available: true, razingFinalTurn: false });
    // Queued start at pop 1 makes it unavailable.
    expect(option([{ type: 'Raze', city: destination.id, razing: true }])).toMatchObject({ available: false, razingFinalTurn: true });
    expect(pickerCandidates(v, city, bomber, 'rebase', [{ type: 'Raze', city: destination.id, razing: true }])).toEqual([]);
    // Ongoing raze at pop 1 is unavailable unless a Stop order is queued.
    destination.razing = true;
    expect(option([])).toMatchObject({ available: false, razingFinalTurn: true });
    expect(option([{ type: 'Raze', city: destination.id, razing: false }])).toMatchObject({ available: true, razingFinalTurn: false });
    // Multi-turn raze (pop 2) stays available unless a queued Settler purchase drops pop to 1.
    destination.population = 2;
    expect(option([])).toMatchObject({ available: true, razingFinalTurn: false });
    expect(option([{ type: 'BuyItem', city: destination.id, item: { kind: 'Unit', unit: 'Settler' } }])).toMatchObject({ available: false, razingFinalTurn: true });
  });
});

describe('the moment an aircraft is ready', () => {
  it('states the job in one plain line', () => {
    expect(readyNotice('Fighter', 'Bern')).toMatchObject({ kicker: 'Aircraft ready · Bern', title: 'Fighter ready', effect: 'On air superiority duty it intercepts enemy air strikes within 5 tiles of its city, except a Stealth Bomber’s. Fighters duel first. Each remaining Fighter stops one Bomber without taking damage. Order it to strike enemies within 5 tiles instead; that uses its turn.' });
    expect(readyNotice('Bomber', 'Bern')).toMatchObject({ kicker: 'Aircraft ready · Bern', title: 'Bomber ready', effect: "Order it to strike enemies within 8 tiles of Bern each turn. Its targets can't hit back, and it gets +28 against city health. A Fighter on guard or an Air Defence can intercept the strike." });
  });

  it('completing one is a card for you, with its art; ground units still get none', () => {
    const { v, city } = wing();
    const done = (unit: 'Fighter' | 'Bomber' | 'Spearman'): Event => ({ type: 'ProductionCompleted', city: city.id, owner: 0, item: { kind: 'Unit', unit } });
    const [card] = momentsForTurn([done('Fighter')], 0, v, v);
    expect(card).toMatchObject({ tier: 'notable', kicker: 'Aircraft ready · Bern', title: 'Fighter ready', at: city.pos, unit: { kind: 'Fighter' } });
    expect(card.effect).toContain('Order it to strike enemies within 5 tiles instead');
    expect(momentsForTurn([done('Bomber')], 0, v, v)[0].effect).toContain('each turn');
    expect(momentsForTurn([done('Spearman')], 0, v, v)).toEqual([]);
    // A rival's aircraft is not announced to you.
    expect(momentsForTurn([{ ...done('Fighter'), owner: 2 } as Event], 0, v, v)).toEqual([]);
  });
});

describe('the turn report', () => {
  const duel = (at: PlayerView['cities'][number], striker: number, strikerOwner: number, fighterOwner: number): Event => ({
    type: 'Battle', attacker: striker, attacker_owner: strikerOwner, defender: { kind: 'Unit', unit: 77, owner: fighterOwner, unit_kind: 'Fighter' },
    at: at.pos, attacker_strength: { total: 36, parts: [['Bomber', 36]] }, defender_strength: { total: 58, parts: [['Fighter', 58]] },
    damage_to_attacker: 21, damage_to_defender: 0, attacker_roll: 100, defender_roll: 100, attacker_hp_after: 79, defender_hp_after: 100, ranged: false, meeting: true, air_strike: true,
  } as Event);

  it('says a Fighter of yours intercepted, with the damage, and that the strike did not land', () => {
    const { v, city } = wing();
    const ctx = { ...contextFromViews(v, v), unitKind: (id: number) => (id === 61 ? 'Bomber' as const : null) };
    const line = formatEvent(duel(city, 61, 2, 0), ctx);
    expect(line.text).toMatch(/^Your Fighter intercepted Athens' Bomber: the strike did not land\.$/);
    expect(line.tone).toBe('good');
    expect(line.details[0]).toContain('Bombers cannot fire back');
    expect(line.hp?.map((mark) => mark.text)).toEqual(['−21 health']);
  });

  it('reports an escort duel without suggesting the Bomber was stopped or naming a hidden base', () => {
    const { v, city } = wing();
    const event = duel(city, 50, 0, 2) as Extract<Event, { type: 'Battle' }>;
    const line = formatEvent({ ...event, damage_to_attacker: 50, damage_to_defender: 50, attacker_hp_after: 50, defender_hp_after: 50 }, contextFromViews(v, v));
    expect(line.text).toContain('dogfight');
    const outcome = (attacker: number, defender: number) => formatEvent({ ...event,
      damage_to_attacker: 50, damage_to_defender: 50, attacker_hp_after: attacker, defender_hp_after: defender }, contextFromViews(v, v)).tone;
    expect(line.tone).toBe('neutral');
    expect(outcome(0, 0)).toBe('neutral');
    expect(battleCues([{ ...event, damage_to_attacker: 50, damage_to_defender: 50, attacker_hp_after: 0, defender_hp_after: 0 }], v))
      .toMatchObject([{ text: 'Shot down', tone: 'neutral' }]);
    expect(outcome(0, 50)).toBe('bad');
    expect(outcome(50, 0)).toBe('good');
    expect(line.text).not.toMatch(/from Bern|did not land/);
    expect(line.hp?.map((mark) => mark.text)).toEqual(['−50 health', '−50 health']);
  });

  it('says your Bomber was intercepted, and names an unseen striker as an air strike', () => {
    const { v, city } = wing();
    const ctx = { ...contextFromViews(v, v), unitKind: (id: number) => (id === 51 ? 'Bomber' as const : null) };
    const mine = formatEvent(duel(city, 51, 0, 2), ctx);
    expect(mine.text).toMatch(/^Your Bomber was intercepted by Athens' Fighter: the strike did not land\.$/);
    expect(mine.tone).toBe('bad');
    expect(formatEvent(duel(city, 61, 2, 0), contextFromViews(v, v)).text).toMatch(/^Your Fighter intercepted Athens' air strike: the strike did not land\.$/);
  });

  it('a finished aircraft carries its job on the report line', () => {
    const { v, city } = wing();
    const line = formatEvent({ type: 'ProductionCompleted', city: city.id, owner: 0, item: { kind: 'Unit', unit: 'Fighter' } }, contextFromViews(v, v));
    expect(line.details[0]).toContain('intercepts enemy air strikes within 5 tiles');
  });
});

describe('strike targets: one per tile', () => {
  it('a city and its garrison are one target; same-named units on different tiles stay apart', () => {
    const { v, city, bomber } = wing(null, (view) => {
      const surat = addCity(view, 2, 'Surat', fromOffset(11, 8));
      surat.visible = true;
      addUnit(view, 2, 'Rifleman', fromOffset(11, 8));
      addUnit(view, 2, 'Spearman', fromOffset(9, 8));
      addUnit(view, 2, 'Spearman', fromOffset(8, 10));
    });
    const { hostile } = spotsIn(v, city, 5);
    expect(hostile.map((s) => s.name).sort()).toEqual(['Spearman · ' + v.players.find((p) => p.id === 2)!.faction, 'Spearman · ' + v.players.find((p) => p.id === 2)!.faction, 'Surat (Rifleman) · ' + v.players.find((p) => p.id === 2)!.faction].sort());
    expect(hostile.find((s) => s.city)).toMatchObject({ at: fromOffset(11, 8), name: 'Surat (Rifleman) · ' + v.players.find((p) => p.id === 2)!.faction });
    // The count on the card matches the rows: three tiles, three targets.
    expect(airState(v, city, bomber, [], undefined)).toMatchObject({ kind: 'ready', targets: 3 });
  });
  it.each(['War', 'Peace'])('a third empire\'s guard in a city at 1 population is its own target, at %s with you', (state) => {
    const { v, city, bomber } = wing(null, (view) => {
      Object.assign(addCity(view, 2, 'Surat', fromOffset(11, 8)), { hp: 0, population: 1 });
      addUnit(view, 3, 'Rifleman', fromOffset(11, 8));
      const team = (id: number) => view.players.find((p) => p.id === id)!.team;
      view.players.find((p) => p.id === 3)!.team = Math.max(...view.players.map((p) => p.team)) + 1;
      view.diplomacy = { ...view.diplomacy, legacy: false, met: view.players.map((p) => p.team), relations: [{ a: view.team, b: team(2), state: 'War' }, { a: view.team, b: team(3), state }] } as unknown as PlayerView['diplomacy'];
    });
    const { hostile, peaceful } = spotsIn(v, city, 8);
    expect(hostile.map((s) => [s.owner, s.city])).toEqual(state === 'War' ? [[3, false]] : []);
    expect(peaceful.map((s) => [s.owner, s.city])).toEqual(state === 'War' ? [] : [[3, false]]);
    expect(airState(v, city, bomber, [], undefined)).toMatchObject(state === 'War' ? { kind: 'ready', targets: 1 } : { kind: 'idle', targets: 0 });
    // At Peace the guard can still be struck, after a War: the list says so, not that only a melee unit can take the city (#4531).
    if (state === 'Peace') expect(noTargetReason(v, city, 'Bomber')).toMatch(/within reach.*War/);
    // A rival at Peace elsewhere in reach doesn't hide why the city itself is no target.
    if (state === 'Peace') { v.units.find((u) => u.owner === 3)!.pos = fromOffset(10, 8); expect(noTargetReason(v, city, 'Bomber')).toBe('Surat is at 1 population. Only a melee unit can take it.'); }
  });
  it('War queued this turn on a city\'s owner, or on the ally it fights beside, says why its empty city at 1 population is no target (#4590)', () => {
    const { v, city } = wing(null, (view) => {
      Object.assign(addCity(view, 2, 'Surat', fromOffset(11, 8)), { hp: 0, population: 1 });
      view.players.forEach((p) => { p.team = p.id; });
      view.team = 0;
      const [onOwner, onAlly] = wars([2, 3], view.turn);
      view.diplomacy = { ...view.diplomacy, legacy: false, met: [1, 2, 3], strangers: [], relations: [2, 3].map((b) => ({ a: 0, b, state: 'Peace', guarantee_until: 0 })),
        actions: [onOwner, { ...onAlly, new_wars: [{ team: 2, enemy: 0 }] }] } as unknown as PlayerView['diplomacy'];
    });
    const why = (...against: number[]) => noTargetReason(v, city, 'Bomber', against.map((team) => ({ type: 'DeclareWar', against: team, breach: false })));
    expect(why()).toBe('No enemy unit or city is visible within 8 tiles of Bern.');
    expect(why(2)).toBe('Surat is at 1 population. Only a melee unit can take it.');
    expect(why(3)).toBe('Surat is at 1 population. Only a melee unit can take it.');
    v.diplomacy.actions.forEach((a) => { a.effective_turn = v.turn + 1; });
    expect(why(2)).toBe('No enemy unit or city is visible within 8 tiles of Bern.');
  });
  it('a strike an Air Defence stops comes after every strike that can land', () => {
    const { v, city } = wing(null, (view) => {
      for (const col of [9, 10, 11]) addUnit(view, 2, 'Spearman', fromOffset(col, 8));
    });
    const { hostile } = spotsIn(v, city, 5);
    const col = (at: { q: number; r: number }) => distance(at, city.pos);
    // The forecast of a stopped strike still carries the damage a landed one would do.
    const rows = strikeTargets(hostile, [], (at) => ({ expected_damage_to_defender: col(at) * 10, air_defence: col(at) === 3 ? {} : null }) as BattleForecast);
    expect(rows.map((r) => col(r.at))).toEqual([2, 1, 3]);
  });
  it('a city target keeps the player suffix when two rival teams share a faction', () => {
    const { v, city } = wing(null, (view) => {
      const surat = addCity(view, 2, 'Surat', fromOffset(11, 8));
      surat.visible = true;
      const rival = view.players.find((p) => p.id === 2)!;
      const twin = view.players.find((p) => p.id !== 2 && p.id !== view.me && p.team !== rival.team)!;
      twin.faction = rival.faction;
    });
    const target = spotsIn(v, city, 5).hostile.find((s) => s.city)!;
    expect(target.name).toBe(`Surat · ${empireOfPlayer(v, 2)}`);
    expect(empireOfPlayer(v, 2)).toContain(' · ');
  });
});

describe('a strike on the turn war is declared', () => {
  /** A rival at Peace with a Spearman 2 tiles east, and the War declaration core offers (it starts this turn). */
  function peace() {
    return wing(2, (view) => {
      const team = view.players.find((p) => p.id === 2)!.team;
      view.diplomacy = {
        ...view.diplomacy, legacy: false, relations: [{ a: view.team, b: team, state: 'Peace' }], actions: wars([team], view.turn),
      } as unknown as PlayerView['diplomacy'];
    });
  }
  const declare = (v: PlayerView): Order => ({ type: 'DeclareWar', against: v.players.find((p) => p.id === 2)!.team, breach: false });

  it('a target at Peace is not strikeable until War is queued, then it is, in the same turn', () => {
    const { v, city, bomber } = peace();
    expect(airState(v, city, bomber, [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(noTargetReason(v, city, 'Bomber')).toMatch(/within reach: declare War to strike\. You can strike the same turn/);
    // The picker still offers the tile, marked as needing a declaration.
    const [offered] = pickerCandidates(v, city, bomber, 'strike');
    expect(offered).toMatchObject({ at: fromOffset(10, 8), peaceTeam: v.players.find((p) => p.id === 2)!.team });
    const orders = [declare(v)];
    expect(airState(v, city, bomber, orders, undefined)).toMatchObject({ kind: 'ready', targets: 1 });
    expect(spotsIn(v, city, 5, orders).hostile[0]).toMatchObject({ surprise: true });
    expect(pickerCandidates(v, city, bomber, 'strike', orders)[0].peaceTeam).toBeUndefined();
    expect(airOverlayFor(v, city.id, { plane: 51, what: 'strike', hover: null }, orders)!.candidates).toEqual([fromOffset(10, 8)]);
  });

  it('a War on their ally that draws them in this turn opens the strike too (#4531)', () => {
    const { v, city, bomber } = peace();
    const team = v.players.find((p) => p.id === 2)!.team, against = 99;
    v.diplomacy!.relations.push({ ...v.diplomacy!.relations[0], b: against });
    v.diplomacy!.actions = [{ ...v.diplomacy!.actions[0], order: { type: 'DeclareWar', against, breach: false }, new_wars: [{ team, enemy: v.team }] }];
    expect(airState(v, city, bomber, [], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
    expect(airState(v, city, bomber, [{ type: 'DeclareWar', against, breach: false }], undefined)).toMatchObject({ kind: 'ready', targets: 1 });
  });

  it('a War that only starts next turn does not open the strike', () => {
    const { v, city, bomber } = peace();
    (v.diplomacy as unknown as { actions: { effective_turn: number }[] }).actions[0].effective_turn = v.turn + 1;
    expect(airState(v, city, bomber, [declare(v)], undefined)).toMatchObject({ kind: 'idle', targets: 0 });
  });
});

describe('airRestingHeal', () => {
  const plane = (extra: Partial<AircraftView> = {}): AircraftView => ({ id: 7, owner: 0, kind: 'Bomber', city: 1, hp: 25, level: 2, promotions: ['DiveBomber'], promotion_choices: ['PrecisionBombing', 'GroundCrew'], resting_heal: { total: 20, parts: [['Resting in its hangar', 20]] }, ...extra });
  const crew: Order[] = [{ type: 'PromoteUnit', unit: 7, perk: 'GroundCrew' }];
  it('counts a queued Ground Crew promotion, which the engine applies before healing', () => {
    expect(airRestingHeal(plane(), crew)).toEqual({ total: 30, parts: [['Resting in its hangar', 20], ['Ground Crew', 10]] });
    expect(airTurnsToHeal(plane(), crew)).toBe(3);
    expect(airTurnsToHeal(plane(), [])).toBe(4);
  });
  it('ignores the other perk, and a Ground Crew order the aircraft is not offered', () => {
    expect(airRestingHeal(plane(), [{ type: 'PromoteUnit', unit: 7, perk: 'PrecisionBombing' }])?.total).toBe(20);
    expect(airRestingHeal(plane({ promotion_choices: null }), crew)?.total).toBe(20);
  });
});

it('gives a posture back when an upgrade is taken back, but not after another order (#4798)', () => {
  const hold: Hold = { turn: 9, planes: [50], asleep: [51], healing: [52] };
  const upgraded = holdAfterEdit(hold, 9, [50, 51, 52], [50, 51, 52], []);
  expect(upgraded).toMatchObject({ planes: [], asleep: [], healing: [] });
  expect(holdAfterEdit(upgraded, 9, [], [], [50, 51, 52])).toMatchObject(hold);
  const struck = holdAfterEdit(upgraded, 9, [51], [], []);
  expect(holdAfterEdit(struck, 9, [], [], [51])).toMatchObject({ asleep: [] });
  expect(holdAfterEdit(upgraded, 10, [], [], [51])).toMatchObject({ asleep: [] });
});

it('asks again about an aircraft held on an earlier turn, though its upgrade was taken back (#4798)', () => {
  const old: Hold = { turn: 8, planes: [50], asleep: [52] };
  const upgraded = holdAfterEdit(old, 9, [50], [50], []);
  // Another aircraft is held on this turn in between.
  const undone = holdAfterEdit({ ...upgraded, turn: 9, planes: [53] }, 9, [], [], [50]);
  expect(undone).toMatchObject({ turn: 9, planes: [53], asleep: [52] });
});

describe('an aircraft upgrade (issue 2142)', () => {
  it('leaves the Gold of a gift and the materials of a sale alone (#4798)', () => {
    const { v, bomber } = wing();
    const plane: AircraftView = { ...bomber, kind: 'Biplane', upgrade_options: [{ via: 'Bomber', to: 'Bomber', cost: 100 }] };
    v.aircraft = [plane];
    v.industry = { factory_cities: [], active_corridors: [] };
    v.economy.gold = 150;
    v.stockpiles = [stockRow('Munitions', 40), stockRow('Machines', 20)];
    const why = (o: Order, errors: { index: number }[] = []) => airUpgrades(v, plane, ready, [o], errors).options[0]!.blocker;
    const gift: Order = { type: 'GiveGold', to: 1, amount: 100 };
    expect(why(gift)).toContain('50 left after your queued orders');
    expect(why(gift, [{ index: 0 }])).toBeNull();
    expect(why({ type: 'MarketSell', kind: 'Munitions', amount: 20 })).toMatch(/^Needs 30 Munitions: you have 20 left after your queued orders\./);
    expect(airUpgrades(v, plane, ready, [gift], []).kept).toBe(100);
    expect(armyRows(v, [gift], []).find((r) => r.air)!.offers[0]!.blocker).toBe('Needs 100 Gold (50 left after your queued orders).');
  });
  const ready = { kind: 'ready' } as Parameters<typeof airUpgrades>[2];
  it('only the bomber branch costs Munitions, and two aircraft cannot spend the same 30', () => {
    const { v, bomber } = wing();
    const plane: AircraftView = { ...bomber, kind: 'Biplane', upgrade_options: [
      { via: 'Fighter', to: 'Fighter', cost: 80 }, { via: 'Bomber', to: 'Bomber', cost: 100 },
    ] };
    v.aircraft = [plane, { ...plane, id: plane.id + 1 }];
    v.industry = { factory_cities: [], active_corridors: [] };
    v.economy.gold = 500;
    v.stockpiles = [stockRow('Munitions', 30, { income: 2 }), stockRow('Machines', 20)];
    v.stock_plan = null; // The rows above are this test's own.
    const quote = (orders: Order[]) => airUpgrades(v, v.aircraft![1]!, ready, orders, []).options.map((o) => o.blocker);
    expect(quote([])).toEqual([null, null]);
    expect(quote([{ type: 'UpgradeAircraft', plane: plane.id, to: 'Bomber' }]))
      .toEqual([null, 'Needs 30 Munitions: you have 0. +2\u00a0a\u00a0turn, ready in 15 turns.']);
    v.stockpiles = [stockRow('Munitions', 14, { aside: 10 }), stockRow('Machines', 10)];
    expect(quote([])).toEqual([null, 'Needs 30 Munitions: you have 4 free. How to earn Munitions.']);
  });

  it('a jet costs only the Microchips its old form did not, and stealth costs nothing more', () => {
    const { v, bomber } = wing();
    v.industry = { factory_cities: [], active_corridors: [] };
    v.economy.gold = 500;
    v.stockpiles = [stockRow('Microchips', 30), stockRow('Munitions', 0), stockRow('Oil', 10)];
    const plane: AircraftView = { ...bomber, upgrade_options: [{ via: 'JetBomber', to: 'JetBomber', cost: 100 }] };
    const quote = () => airUpgrades(v, plane, ready, [], []).options[0]!;
    expect(quote()).toMatchObject({ needs: [{ kind: 'Microchips', amount: 30 }], blocker: null });
    v.stockpiles = [stockRow('Microchips', 4), stockRow('Oil', 10)];
    expect(quote().blocker).toBe('Needs 30 Microchips: you have 4. How to earn Microchips.');
    plane.kind = 'JetBomber';
    plane.upgrade_options![0]!.to = 'StealthBomber';
    expect(quote()).toMatchObject({ needs: [], blocker: null });
  });

  it('one row per line it can take, priced in Gold, with why it cannot be bought now', () => {
    const { v, bomber } = wing();
    v.economy.gold = 100;
    const plane = { ...bomber, kind: 'Biplane' as const, upgrade_options: [{ via: 'Fighter' as const, to: 'Fighter' as const, cost: 80 }, { via: 'Bomber' as const, to: 'Bomber' as const, cost: 140 }] };
    const { options, gold } = airUpgrades(v, plane, ready, [], []);
    expect(gold).toBe(100);
    expect(options.map((o) => [o.name, o.cost])).toEqual([['Fighter', 80], ['Bomber', 140]]);
    expect(options[1]!.blocker).toMatch(/^Not enough Gold: the upgrade costs 140 and you have 100\.$/);
    // An aircraft with an order this turn takes no upgrade.
    expect(airUpgrades(v, plane, { kind: 'ordered' } as Parameters<typeof airUpgrades>[2], [], []).options).toEqual([]);
    expect(upgradeEffect('Bomber')).toMatch(/^Strikes \d+ tiles away, \+\d+ against city health$/);
    for (const kind of ['Fighter', 'JetFighter'] as const) {
      expect(upgradeEffect(kind)).toMatch(/^Air Superiority and strikes within \d+ tiles$/);
      expect(guardRange(kind), `${kind}: one distance says both`).toBe(strikeRange(kind));
    }
  });
});
