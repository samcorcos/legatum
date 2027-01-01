import { describe, expect, it } from 'vitest';
import { BEAT_FLOOR_MS, BEAT_LEAD_MS, BEAT_MAX_MS, beatAt, beatGaps, buildCombatPlan, cityShotKind, CUE_MIN_MS, cueLeave, DEATH_MS, QUEUE_BUDGET_MS, replayPlan, skipQueue, fxUnits, FLAT_PACE, hexMs, hpAt, HP_DRAIN_MS, lossLabelAt, lungeAmount, lungeTimes, plainGlide, plainMoves, shotKindFor, SOLID_PACE, stepPos, world } from './combatFx';
import { observerAnimElapsedMs } from '../observer';
import { HEX_SIZE } from './grid';
import { bannerBarOf } from './render';
import { aircraftPassProgress } from './combatFxDraw';
import { cuesAt, battleCues, CUE_HOLD_MS, CUE_LEAVE_FADE_MS } from './cues';
import type { Event, Hex, PlayerView } from '../types';

const view = (units: { id: number; owner: number; kind: string; pos: Hex }[], cities: { id: number; owner: number; pos: Hex }[] = []) => ({
  me: 0, team: 0, width: 40, height: 30,
  players: [{ id: 0, team: 0, era: 3 }, { id: 2, team: 1, era: 1 }],
  units: units.map((u) => ({ hp: 100, military: true, ranged: 0, ...u })),
  cities: cities.map((c) => ({ hp: 100, max_hp: 100, walls: true, name: 'Lugano', ...c })),
  aircraft: [],
}) as unknown as PlayerView;

const battle = (over: Partial<Extract<Event, { type: 'Battle' }>>) => ({
  type: 'Battle', attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Spearman' }, at: { q: 5, r: 3 },
  attacker_at: { q: 3, r: 3 }, damage_to_attacker: 0, damage_to_defender: 30, ranged: true, meeting: false, ...over,
}) as Event;
const moved = (unit: number, from: Hex, to: Hex, owner = 0) => ({ type: 'UnitMoved', unit, owner, from, to }) as Event;

const before = view([
  { id: 7, owner: 0, kind: 'Archer', pos: { q: 3, r: 3 } },
  { id: 8, owner: 0, kind: 'Spearman', pos: { q: 3, r: 4 } },
  { id: 9, owner: 2, kind: 'Spearman', pos: { q: 5, r: 3 } },
], [{ id: 1, owner: 2, pos: { q: 6, r: 4 } }]);

describe('combat plan', () => {
  it('is null for a turn with no fighting, so plain moves keep the glide', () => {
    expect(buildCombatPlan([moved(8, { q: 3, r: 4 }, { q: 4, r: 4 })], before, before)).toBeNull();
  });

  it('fires the ranged phase first, then moves the units round by round', () => {
    const events = [
      battle({}),
      battle({ attacker: { city: 1 }, attacker_owner: 2, attacker_at: { q: 6, r: 4 }, defender: { kind: 'Unit', unit: 8, owner: 0, unit_kind: 'Spearman' }, at: { q: 3, r: 4 }, damage_to_defender: 12 }),
      moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }),
      moved(8, { q: 4, r: 4 }, { q: 5, r: 4 }),
    ];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.shots.map((s) => [s.kind, s.city])).toEqual([['arrows', false], ['arrows', true]]);
    // The volley ends before anyone moves.
    const lastImpact = Math.max(...plan.shots.map((s) => s.launch + s.flight));
    expect(plan.volley).toBeGreaterThan(lastImpact);
    // Two steps in consecutive rounds are one glide spanning both rounds.
    const glides = plan.moves.get(8)!;
    expect(glides).toHaveLength(1);
    expect(glides[0].t0).toBe(plan.volley);
    expect(glides[0].t1).toBeCloseTo(plan.volley + plan.stepMs * 1.94);
    expect(glides[0].path).toHaveLength(3);
    // Each hex's damage cue waits for its own blow.
    expect(plan.cueDelay.get('5,3')).toBe(plan.shots[0].launch + plan.shots[0].flight);
    expect(plan.cueDelay.get('3,4')).toBe(plan.shots[1].launch + plan.shots[1].flight);
  });

  it('lands a melee clash mid-step of its round, and the attacker that did not step in lunges and comes back', () => {
    const events = [
      moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }),
      moved(8, { q: 4, r: 4 }, { q: 4, r: 3 }),
      battle({ attacker: 8, ranged: false, attacker_at: { q: 4, r: 3 }, damage_to_attacker: 10 }),
    ];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.volley).toBe(0);
    const c = plan.clashes[0];
    expect(c.t).toBe(plan.stepMs * 1.5);
    expect(c.lunge).toBe(true);
    const at = fxUnits(plan, c.t).shift.get(8)!;
    const dir = { x: world({ q: 5, r: 3 }).x - world({ q: 4, r: 3 }).x, y: world({ q: 5, r: 3 }).y - world({ q: 4, r: 3 }).y };
    expect(at.x * dir.x + at.y * dir.y).toBeGreaterThan(0);
    expect(fxUnits(plan, c.t + plan.stepMs * 2).shift.get(8)).toBeUndefined();
    // The defender flinches on contact.
    expect(fxUnits(plan, c.t + 30).shift.get(9)).toBeDefined();
  });

  it('a killer that steps into the tile charges with its own step, no lunge', () => {
    const events = [
      battle({ attacker: 8, ranged: false, attacker_at: { q: 4, r: 3 } }),
      { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at: { q: 5, r: 3 } } as Event,
      moved(8, { q: 4, r: 3 }, { q: 5, r: 3 }),
    ];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.clashes[0].lunge).toBe(false);
    // The fallen unit stands until the blow, then sinks and fades out.
    const d = plan.deaths[0];
    expect(d.t).toBeGreaterThanOrEqual(plan.clashes[0].t);
    expect(fxUnits(plan, d.t - 10).ghosts[0]).toMatchObject({ alpha: 1, sink: 0 });
    expect(fxUnits(plan, d.t + 350).ghosts[0].alpha).toBeLessThan(1);
    expect(fxUnits(plan, d.t + 2000).ghosts).toEqual([]);
    expect(plan.cueDelay.get('5,3')).toBe(plan.clashes[0].t);
  });

  it('starts only a 3D melee defender’s fall at contact and keeps the label on its old clock', () => {
    for (const ranged of [false, true]) {
      const events = [battle({ ranged }), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at: { q: 5, r: 3 } } as Event];
      for (const pace of [SOLID_PACE, FLAT_PACE]) {
        const plan = buildCombatPlan(events, before, before, { pace, queue: true })!;
        const contact = ranged ? plan.shots[0]!.launch + plan.shots[0]!.flight : plan.clashes[0]!.t;
        expect(plan.deaths[0]!.t).toBe(contact + (pace.solid && !ranged ? 0 : 60));
        expect(lossLabelAt(plan.deaths[0]!)).toBe(contact + 60);
      }
    }
  });

  it('brings an attacker down after the blow of the defender who survives, with his loss shown when it was', () => {
    const plan = buildCombatPlan([
      battle({ ranged: false, damage_to_attacker: 100 }),
      { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Archer', at: { q: 3, r: 3 } },
    ], before, before, { pace: SOLID_PACE })!;
    expect(plan.deaths[0]!.t).toBe(plan.answers![0]!.t + 60);
    expect(plan.answers![0]!.t).toBe(plan.clashes[0]!.t + 200);
    expect(lossLabelAt(plan.deaths[0]!)).toBe(plan.clashes[0]!.t + 60);
    expect(plan.deaths[0]!.atContact).toBeUndefined();
  });

  it('takes a city when the taker arrives, and ends after the last effect', () => {
    const events = [
      battle({ attacker: 7, defender: { kind: 'City', city: 1, owner: 2 }, at: { q: 6, r: 4 } }),
      moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }),
      moved(8, { q: 4, r: 4 }, { q: 5, r: 4 }),
      moved(8, { q: 5, r: 4 }, { q: 6, r: 4 }),
      { type: 'CityCaptured', city: 1, from: 2, to: 0 } as Event,
    ];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.captures).toHaveLength(1);
    const arrive = plan.moves.get(8)![0].t1;
    expect(plan.captures[0].t).toBe(arrive);
    expect(plan.total).toBeGreaterThan(plan.captures[0].t + 1000);
    expect(plan.shots[0].atCity).toBe(true);
  });

  it('carries looted Gold from the city out to the raider after the blow that broke in', () => {
    const events = [
      battle({ attacker: 30, attacker_owner: 255, attacker_at: { q: 5, r: 4 }, ranged: false, defender: { kind: 'City', city: 1, owner: 2 }, at: { q: 6, r: 4 } }),
      { type: 'CityLooted', city: 1, owner: 2, at: { q: 6, r: 4 }, gold: 40, population_lost: 1 } as Event,
    ];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.loots).toHaveLength(1);
    expect(plan.loots[0]).toMatchObject({ city: 1, at: world({ q: 6, r: 4 }), to: world({ q: 5, r: 4 }), gold: 40 });
    expect(plan.loots[0].t).toBeGreaterThan(plan.clashes[0].t);
    expect(plan.total).toBeGreaterThan(plan.loots[0].t + 1000);
    // A loot seen without its battle still plays, from the city toward one side.
    const alone = buildCombatPlan([events[1]], before, before)!;
    expect(alone.loots).toHaveLength(1);
  });

  it('marks an ordered raze for the map label', () => {
    const event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 6, r: 4 }, ordered: true } as Event;
    const plan = buildCombatPlan([event], before, before)!;
    expect(plan.captures[0]).toMatchObject({ city: 1, razed: true, orderedRaze: true });
  });

  it('drains each HP bar as its blow lands, not before', () => {
    const plan = buildCombatPlan([battle({ defender_hp_after: 70 }), battle({ attacker: 8, attacker_at: { q: 3, r: 4 }, defender_hp_after: 45 })], before, before)!;
    const [a, b] = plan.shots.map((s) => s.launch + s.flight);
    expect(hpAt(plan, 'u9', 0)).toBe(100);
    expect(hpAt(plan, 'u9', a)).toBe(100);
    const mid = hpAt(plan, 'u9', a + HP_DRAIN_MS / 2)!;
    expect(mid).toBeLessThan(100);
    expect(mid).toBeGreaterThan(70);
    expect(hpAt(plan, 'u9', b + HP_DRAIN_MS)).toBe(45);
    expect(hpAt(plan, 'u8', b)).toBeUndefined();
  });

  it('is deterministic', () => {
    const events = [battle({}), battle({ attacker: 8, attacker_at: { q: 3, r: 4 } })];
    expect(JSON.stringify([...buildCombatPlan(events, before, before)!.shots])).toBe(JSON.stringify([...buildCombatPlan(events, before, before)!.shots]));
  });
});

describe('an air strike', () => {
  it.each(['Fighter', 'Bomber', 'StealthFighter', 'StealthBomber'])('carries its %s into the plan and crosses the map before it releases', (kind) => {
    const air = { ...before, aircraft: [{ id: 40, owner: 0, kind, city: 1, hp: 100 }] } as unknown as PlayerView;
    const plan = buildCombatPlan([battle({ attacker: 40, attacker_at: undefined })], air, air)!;
    const shot = plan.shots[0];
    expect([shot.kind, shot.craft]).toEqual(['bombs', kind]);
    expect(shot.launch).toBeGreaterThanOrEqual(shot.flight * 1.3);
    expect(aircraftPassProgress(shot, shot.launch)).toBeCloseTo(0.5);
    expect(aircraftPassProgress(shot, shot.launch - shot.flight * 1.3 - 1)).toBeNull();
    expect(aircraftPassProgress(shot, shot.launch + shot.flight * 1.3 + 1)).toBeNull();
  });
});

describe('a rival air strike on your unit (#2097)', () => {
  // Player 2's unseen aircraft strikes your Spearman: the report says it was an air strike, not which aircraft.
  const strike = (over: Partial<Extract<Event, { type: 'Battle' }>> = {}) => battle({ attacker: 77, attacker_owner: 2, attacker_at: undefined, air_strike: true,
    defender: { kind: 'Unit', unit: 8, owner: 0, unit_kind: 'Spearman' }, at: { q: 3, r: 4 }, ...over });
  const atEra = (era: number, extra: Partial<PlayerView> = {}) => ({ ...before, players: [{ id: 0, team: 0, era: 3 }, { id: 2, team: 1, era }], ...extra }) as unknown as PlayerView;

  it('is drawn as an aircraft on a bomb run with its lead time, never a shell from nowhere', () => {
    const v = atEra(7);
    const shot = buildCombatPlan([strike()], v, v)!.shots[0];
    expect(shot.kind).toBe('bombs');
    expect(shot.launch).toBeGreaterThanOrEqual(shot.flight * 1.3);
    expect(aircraftPassProgress(shot, shot.launch)).toBeCloseTo(0.5);
  });

  it("flies the striker's bomber for its era when nothing names the aircraft", () => {
    expect(buildCombatPlan([strike()], atEra(6), atEra(6))!.shots[0].craft).toBe('Biplane');
    expect(buildCombatPlan([strike()], atEra(7), atEra(7))!.shots[0].craft).toBe('Bomber');
    expect(buildCombatPlan([strike()], atEra(9), atEra(9))!.shots[0].craft).toBe('StealthBomber');
  });

  it('flies the aircraft your contacts or sightings name', () => {
    const contact = atEra(9, { turn: 20, air_contacts: [{ owner: 2, kind: 'JetBomber', turn: 20 }] } as Partial<PlayerView>);
    expect(buildCombatPlan([strike()], contact, contact)!.shots[0].craft).toBe('JetBomber');
    const sighted = atEra(9, { turn: 20, air_sightings: [{ owner: 2, kind: 'Bomber', city: 1 }] } as Partial<PlayerView>);
    expect(buildCombatPlan([strike({ attacker_at: { q: 6, r: 4 } })], sighted, sighted)!.shots[0].craft).toBe('Bomber');
  });
});

describe('a loss with no battle behind it (#2097)', () => {
  it('still falls, after the moves', () => {
    const events = [moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }), { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Archer', at: { q: 3, r: 3 } } as Event];
    const plan = buildCombatPlan(events, before, before)!;
    expect(plan.deaths.map((d) => d.unit.id)).toEqual([7]);
    expect(plan.deaths[0].t).toBeGreaterThanOrEqual(plan.volley + plan.stepMs);
    expect(plan.ghosts.has(7)).toBe(true);
  });

  it('is not a figure on the map when it is an aircraft lost in its hangar, or a unit never seen', () => {
    const events = [{ type: 'UnitDestroyed', unit: 41, owner: 0, unit_kind: 'Bomber', at: { q: 6, r: 4 } } as Event,
      { type: 'UnitDestroyed', unit: 99, owner: 2, unit_kind: 'Spearman', at: { q: 9, r: 9 } } as Event];
    expect(buildCombatPlan(events, before, before)!.deaths).toEqual([]);
  });
});

describe('what flies', () => {
  it('scales by the shooter and its era', () => {
    expect(shotKindFor('Archer', 0, null, false)).toBe('arrows');
    expect(shotKindFor('Knight', 2, null, false)).toBe('arrows'); // Keshig
    expect(shotKindFor('Crossbowman', 2, null, false)).toBe('bolts');
    expect(shotKindFor('Arquebusier', 3, null, false)).toBe('shot');
    expect(shotKindFor('FieldCannon', 4, null, false)).toBe('ball');
    expect(shotKindFor('Howitzer', 5, null, false)).toBe('shell');
    expect(shotKindFor('Artillery', 6, null, false)).toBe('shell');
    expect(shotKindFor('RocketArtillery', 7, null, false)).toBe('rocket');
    expect(shotKindFor('CombatDrone', 8, null, false)).toBe('drone');
    expect(shotKindFor('Bomber', 6, null, false)).toBe('bombs');
    expect(shotKindFor('StealthBomber', 8, null, false)).toBe('bombs');
    expect(shotKindFor('StealthFighter', 8, null, false)).toBe('bombs');
    // A siege crew throws stones at a city, or shot from a bombard.
    expect(shotKindFor('Archer', 0, 'catapult', true)).toBe('stone');
    expect(shotKindFor('Crossbowman', 2, 'trebuchet', true)).toBe('stone');
    expect(shotKindFor('Arquebusier', 3, 'bombard', true)).toBe('ball');
    expect(shotKindFor('Archer', 0, 'catapult', false)).toBe('arrows');
  });

  it("a city's walls answer by its owner's era", () => {
    expect([0, 1, 2, 3, 4, 6].map(cityShotKind)).toEqual(['arrows', 'arrows', 'bolts', 'ball', 'shell', 'shell']);
  });
});

it('a step glides with easing and holds its ends', () => {
  const steps = [{ t0: 100, t1: 200, path: [{ x: 0, y: 0 }, { x: 10, y: 0 }], from: { x: 0, y: 0 }, to: { x: 10, y: 0 } }];
  expect(stepPos(steps, 0)).toEqual({ x: 0, y: 0 });
  expect(stepPos(steps, 150).x).toBeCloseTo(5);
  expect(stepPos(steps, 300)).toEqual({ x: 10, y: 0 });
});

it('a multi-hex move with nothing in its way is one smooth glide at an even pace', () => {
  const events = [
    moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }),
    moved(8, { q: 4, r: 4 }, { q: 5, r: 4 }),
    moved(8, { q: 5, r: 4 }, { q: 6, r: 4 }),
    battle({ attacker: 8, ranged: false, attacker_at: { q: 6, r: 4 }, at: { q: 7, r: 4 } }),
  ];
  const plan = buildCombatPlan(events, before, before)!;
  const glides = plan.moves.get(8)!;
  expect(glides).toHaveLength(1);
  expect(glides[0].path).toHaveLength(4);
  // Mid-glide it keeps moving (no stop at each hex): equal time slices cover about equal ground.
  const g = glides[0], span = g.t1 - g.t0;
  const x = (k: number) => stepPos(glides, g.t0 + span * k).x;
  expect(x(0.5) - x(0.4)).toBeCloseTo(x(0.6) - x(0.5), 0);
  // It still arrives on time for its round, and the clash lands in the round after.
  expect(stepPos(glides, g.t1)).toEqual(world({ q: 6, r: 4 }));
  expect(plan.clashes[0].t).toBeGreaterThan(g.t1 - plan.stepMs);
});

it('a unit that waits a round starts a new glide', () => {
  const events = [
    moved(8, { q: 3, r: 4 }, { q: 4, r: 4 }),
    moved(7, { q: 3, r: 3 }, { q: 4, r: 3 }),
    moved(7, { q: 4, r: 3 }, { q: 5, r: 3 }),
    moved(7, { q: 5, r: 3 }, { q: 6, r: 3 }),
    moved(8, { q: 4, r: 4 }, { q: 5, r: 4 }),
  ];
  const plan = buildCombatPlan([...events, battle({ attacker: 7, ranged: false })], before, before)!;
  expect(plan.moves.get(7)).toHaveLength(1);
  expect(plan.moves.get(8)).toHaveLength(2);
});

it('a lunge reaches out at contact and returns to rest', () => {
  for (const times of [lungeTimes(300), lungeTimes(500, true)]) {
    expect(lungeAmount(-1000, times, false)).toBe(0);
    expect(lungeAmount(0, times, false)).toBeCloseTo(0.4);
    expect(lungeAmount(0, times, true)).toBeCloseTo(0.5);
    expect(lungeAmount(1000, times, false)).toBe(0);
  }
});

it('keeps the 2D map at its own pace, with and without a fight', () => {
  expect([1, 2, 5, 7].map((n) => hexMs(n, FLAT_PACE))).toEqual([280, 280, 280, 200]);
  expect(lungeTimes(280)).toEqual({ out: 280 * 0.42, stay: 0, back: 280 * 0.9 });
  expect([1, 2, 5].map((n) => plainMoves(n, FLAT_PACE))).toEqual([{ duration: 490 }, { duration: 720 }, { duration: 1400 }]);
  // Everyone takes the whole of it, whatever his way.
  for (const hexes of [1, 5]) expect(plainGlide(hexes, 350, 1400)).toEqual({ k: 0.25, e: 0.125 });
  const plan = buildCombatPlan([battle({ ranged: false })], before, before)!;
  expect([plan.stepMs, plan.solid]).toEqual([280, undefined]);
});

it('gives the 3D map one pace, with and without a fight, that never outruns the feet', () => {
  for (let hexes = 1; hexes <= 12; hexes++) {
    const { duration, stepMs } = plainMoves(hexes, SOLID_PACE);
    expect(stepMs).toBe(hexMs(hexes, SOLID_PACE));
    expect(duration).toBe(hexes * stepMs!);
    expect(stepMs).toBeGreaterThanOrEqual(SOLID_PACE.least);
    expect(stepMs).toBeLessThanOrEqual(SOLID_PACE.step);
    const path = Array.from({ length: hexes }, (_, i) => moved(8, { q: 3 + i, r: 4 }, { q: 4 + i, r: 4 }));
    for (const queue of [false, true]) {
      const plan = buildCombatPlan([...path, battle({ attacker: 8, ranged: false })], before, before, { queue, pace: SOLID_PACE })!;
      // Only the march to your own fight is a little quicker, to leave time for the blow.
      expect(plan.clashes[0].stepMs ?? plan.stepMs).toBe(queue ? Math.min(433, stepMs!) : stepMs);
    }
  }
  // One hex takes a hex's time beside a march of four, and then he stands.
  const { duration, stepMs } = plainMoves(4, SOLID_PACE);
  expect(plainGlide(1, stepMs!, duration, stepMs)).toEqual({ k: 1, e: 1 });
  expect(plainGlide(4, stepMs! * 2, duration, stepMs)).toEqual({ k: 0.5, e: 0.5 });
});

describe.each([['3D', SOLID_PACE], ['2D', FLAT_PACE]] as const)('a unit that marches and then fights, on the %s map', (_name, pace) => {
  const A = { q: 2, r: 3 }, B = { q: 3, r: 3 }, C = { q: 4, r: 3 }, D = { q: 5, r: 3 };
  const you = view([{ id: 8, owner: 0, kind: 'Spearman', pos: A }, { id: 9, owner: 2, kind: 'Spearman', pos: C }, { id: 7, owner: 0, kind: 'Archer', pos: { q: 4, r: 5 } }]);
  const hits = (over = {}) => battle({ attacker: 8, attacker_at: B, at: C, ranged: false, ...over });
  const kills = [moved(8, A, B), hits(), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at: C } as Event, moved(8, B, C)];
  const beat = (events: Event[]) => { const plan = buildCombatPlan(events, you, you, { queue: true, pace })!; return { plan, b: plan.queue!.beats[0], one: plan.queue!.beats[0].plan }; };
  const at = (p: ReturnType<typeof beat>['one'], id: number, t: number) => stepPos(p.moves.get(id)!, t);
  const ms = Math.min(433, pace.step);

  it('arrives beside his enemy first, and then strikes', () => {
    const { b, one } = beat([moved(8, A, B), hits()]), blow = one.clashes[0];
    expect(blow.lunge).toBe(true);
    expect(at(one, 8, blow.t)).toEqual(world(B));
    expect(one.moves.get(8)![0].t1).toBeLessThan(blow.t);
    expect(blow.t).toBeCloseTo(ms * 1.5);
    // The march begins while the camera is on its way: the blow lands no later than when both shared a round.
    expect(b.lead + blow.t).toBeCloseTo(BEAT_LEAD_MS + Math.max(0, blow.t - b.early));
    expect(b.lead).toBeLessThan(BEAT_LEAD_MS);
  });

  it('makes a step of its own out of the way in, once he has killed', () => {
    const { one } = beat(kills), blow = one.clashes[0];
    expect(blow.lunge).toBe(false);
    expect(one.moves.get(8)!.map((s) => s.path)).toEqual([[world(A), world(B)], [world(B), world(C)]]);
    // Half-way in.
    expect(Math.abs(at(one, 8, blow.t).x - (world(B).x + world(C).x) / 2)).toBeLessThan(5);
  });

  it('may march while others shoot, but not before a shot at him has landed', () => {
    const free = beat([battle({ attacker: 7, attacker_at: { q: 4, r: 5 }, at: D, defender: { kind: 'City', city: 1, owner: 2 } as never }), moved(8, A, B), hits()]).one;
    expect(free.moves.get(8)![0].t0).toBeLessThan(free.shots[0].launch + free.shots[0].flight);
    expect(at(free, 8, free.clashes[0].t)).toEqual(world(B));
    const shot = beat([battle({ attacker: 9, attacker_owner: 2, attacker_at: C, at: A, defender: { kind: 'Unit', unit: 8, owner: 0, unit_kind: 'Spearman' } }), moved(8, A, B), hits()]).one;
    expect(shot.moves.get(8)![0].t0).toBeGreaterThanOrEqual(shot.shots[0].launch + shot.shots[0].flight - 1e-6);
    expect(at(shot, 8, shot.clashes[0].t)).toEqual(world(B));
  });

  it('keeps the slot of every fight, so that a full queue gets no longer', () => {
    const units: Parameters<typeof view>[0] = [{ id: 10, owner: 0, kind: 'Spearman', pos: { q: 2, r: 10 } }, { id: 11, owner: 0, kind: 'Spearman', pos: { q: 12, r: 10 } }, { id: 40, owner: 2, kind: 'Spearman', pos: { q: 14, r: 10 } }];
    const events: Event[] = [];
    for (let i = 0; i < 5; i++) {
      const from = { q: 4 + i * 6, r: 20 }, at = { q: 4 + i * 6, r: 2 };
      units.push({ id: 30 + i, owner: 2, kind: 'Spearman', pos: at });
      events.push(battle({ attacker: 1 + i, attacker_at: from, at, defender: { kind: 'Unit', unit: 30 + i, owner: 2, unit_kind: 'Spearman' }, air_strike: true } as never));
    }
    const go = (unit: number, q: number) => moved(unit, { q, r: 10 }, { q: q + 1, r: 10 });
    events.push(go(10, 2), battle({ attacker: 10, attacker_at: { q: 3, r: 10 }, at: { q: 4, r: 10 }, defender: { kind: 'City', city: 1, owner: 2 }, ranged: false } as never), { type: 'CityCaptured', city: 1, from: 2, to: 0 } as Event, go(10, 3),
      go(11, 12), battle({ attacker: 11, attacker_at: { q: 13, r: 10 }, at: { q: 14, r: 10 }, defender: { kind: 'Unit', unit: 40, owner: 2, unit_kind: 'Spearman' }, ranged: false }));
    const all = { ...view(units, [{ id: 1, owner: 2, pos: { q: 4, r: 10 } }]), width: 60, aircraft: [1, 2, 3, 4, 5].map((id) => ({ id, kind: 'Bomber' })) } as unknown as PlayerView;
    all.players.forEach((p) => { p.era = 6; });
    const plan = buildCombatPlan(events, all, all, { queue: true, pace })!;
    // How long it took when a blow shared the round of the march before it.
    const [end, total] = pace.solid ? [8865.45, 9470.81] : [8916.13, 9416.13];
    expect(plan.queue!.beats).toHaveLength(7);
    expect(plan.queue!.end).toBeLessThan(end + 0.01);
    expect(plan.total).toBeLessThan(total + 0.01);
  });

  it('keeps the order when the fights are skipped or replayed', () => {
    const { plan, b } = beat(kills);
    for (const p of [replayPlan(b), ...[0, 50, 300, 700].map((t) => skipQueue(plan, b.start + t))]) {
      expect(Math.abs(at(p, 8, p.clashes[0].t).x - (world(B).x + world(C).x) / 2)).toBeLessThan(5);
    }
    expect(replayPlan(b).queue!.end).toBeGreaterThan(b.plan.clashes[0].t + CUE_MIN_MS - 1);
  });
});

it('keeps its pace when the fights are skipped or replayed', () => {
  const plan = buildCombatPlan([battle({ attacker: 8, attacker_at: { q: 4, r: 3 }, ranged: false })], before, before, { queue: true, pace: SOLID_PACE })!;
  for (const p of [skipQueue(plan, 100), replayPlan(plan.queue!.beats[0])]) expect([p.solid, p.stepMs]).toEqual([true, SOLID_PACE.step]);
});

it('cues wait for their blow and pop in', () => {
  const cues = battleCues([battle({ ranged: false })], before);
  const delay = () => 800;
  expect(cuesAt(cues, 500, false, delay).map((c) => c.alpha)).toEqual([0]);
  expect(cuesAt(cues, 900, false, delay)[0].alpha).toBe(1);
  expect(cuesAt(cues, 500, false)[0].alpha).toBe(1);
});


describe('Walls playback', () => {
  const pos = { q: 6, r: 4 };
  const walled = () => ({ ...before, tiles: Array.from({ length: 1200 }, () => ({ visible: true })),
    cities: [{ ...before.cities[0], visible: true, walls_hp: 60, walls_max_hp: 100 }] }) as PlayerView;
  const hit = (damage: number) => battle({ defender: { kind: 'City', city: 1, owner: 2 }, at: pos,
    damage_to_defender: damage, defender_hp_after: 90 });

  it('drains Walls on successive impacts, then switches to HP without using the destroyed Walls maximum', () => {
    const old = walled();
    const after = { ...old, cities: [{ ...old.cities[0], hp: 90, walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0 }] };
    const plan = buildCombatPlan([hit(25), hit(45), { type: 'WallsBreached', city: 1, owner: 2 }], old, after)!;
    const times = plan.shots.map((x) => x.launch + x.flight);
    expect(hpAt(plan, 'w1', 0)).toBe(60);
    expect(plan.hp.get('w1')!.map((x) => x.hp)).toEqual([60, 35, 0]);
    const midway = hpAt(plan, 'w1', times[0] + 90)!;
    expect(midway).toBeGreaterThan(35); expect(midway).toBeLessThan(60);
    expect(bannerBarOf(after.cities[0], 90, midway, plan.wallBars.get(1)!.max)).toEqual({ value: midway, max: 100, walls: true });
    expect(hpAt(plan, 'w1', times[1] + HP_DRAIN_MS)).toBe(0);
    expect(bannerBarOf(after.cities[0], 90, 0, 100)).toEqual({ value: 90, max: 100, walls: false });
    expect(plan.breaches).toEqual([{ city: 1, at: world(pos), t: times[1] }]);
    // Damage to Walls must not also be subtracted from the city: use the core's HP result.
    expect(hpAt(plan, 'c1', times[1] + HP_DRAIN_MS)).toBe(90);
    // With animation absent, the final view is shown immediately.
    expect(bannerBarOf(after.cities[0], after.cities[0].hp).walls).toBe(false);
  });

  it.each([false, true])('keeps mixed-speed volley Walls damage monotonic (breach: %s)', (breach) => {
    const old = walled();
    old.players = old.players.map((p) => ({ ...p, era: 2 }));
    old.units = old.units.map((u) => ({ ...u, owner: 2, siege: u.id === 7, kind: u.id === 7 ? 'Archer' : 'Crossbowman' }));
    const slow = hit(breach ? 40 : 20), fast = { ...hit(25), attacker: 8 } as Event;
    const after = { ...old, cities: [{ ...old.cities[0], walls_hp: breach ? 0 : 15, walls_max_hp: breach ? 0 : 100 }] };
    const events: Event[] = [slow, fast];
    if (breach) events.push({ type: 'WallsBreached', city: 1, owner: 2 });
    const plan = buildCombatPlan(events, old, after)!;
    const [slowTime, fastTime] = plan.shots.map((s) => s.launch + s.flight);
    expect(fastTime).toBeLessThan(slowTime);
    expect(plan.hp.get('w1')).toEqual([{ t: -Infinity, hp: 60 }, { t: fastTime, hp: 35 }, { t: slowTime, hp: breach ? 0 : 15 }]);
    let previous = 60;
    for (let t = 0; t <= slowTime + HP_DRAIN_MS; t += 10) {
      const current = hpAt(plan, 'w1', t)!;
      expect(current).toBeLessThanOrEqual(previous); previous = current;
    }
    expect(plan.breaches).toEqual(breach ? [{ city: 1, at: world(pos), t: slowTime }] : []);
  });

  it('never reconstructs Walls damage or breach effects from a hidden city', () => {
    const old = walled(); old.cities[0].visible = false;
    const events: Event[] = [hit(80), { type: 'WallsBreached', city: 1, owner: 2 }];
    expect(buildCombatPlan(events, old, old)!.wallBars.size).toBe(0);
    const shown = walled();
    expect(buildCombatPlan(events, shown, old)!.breaches).toHaveLength(0);
    old.cities[0].visible = true; old.tiles.forEach((t) => t.visible = false);
    const plan = buildCombatPlan(events, old, old)!;
    expect(plan.breaches).toHaveLength(0); expect(hpAt(plan, 'w1', 0)).toBeUndefined();
  });

  it('the Observer clock follows a 4x speed and does not jump when the rate changes', () => {
    expect(observerAnimElapsedMs({ start: 1000, offset: 0, rate: 4 }, 1125)).toBe(500);
    const before = observerAnimElapsedMs({ start: 1000, offset: 0, rate: 1 }, 1250), changed = { start: 1250, offset: before, rate: 4 };
    expect([before, observerAnimElapsedMs(changed, 1250), observerAnimElapsedMs(changed, 1312.5)]).toEqual([250, 250, 500]);
  });
});

// The engagement queue (#2097 Part 2): your team's fights one at a time, losses first; other fights in the background.
describe('engagement queue', () => {
  const far = view([
    { id: 7, owner: 0, kind: 'Archer', pos: { q: 3, r: 3 } },
    { id: 9, owner: 2, kind: 'Spearman', pos: { q: 5, r: 3 } },
    { id: 20, owner: 0, kind: 'Spearman', pos: { q: 20, r: 10 } },
    { id: 21, owner: 2, kind: 'Archer', pos: { q: 22, r: 10 } },
    { id: 30, owner: 2, kind: 'Archer', pos: { q: 30, r: 20 } },
    { id: 31, owner: 3, kind: 'Spearman', pos: { q: 31, r: 20 } },
  ]);
  far.players.push({ id: 3, team: 2, era: 1 } as PlayerView['players'][number]);
  const after = { ...far, units: far.units.filter((u) => u.id !== 20) } as PlayerView;
  const events = [
    // Your win at (5,3), then your Spearman lost at (20,10), and a rivals' fight far away.
    battle({}),
    battle({ attacker: 21, attacker_owner: 2, attacker_at: { q: 22, r: 10 }, defender: { kind: 'Unit', unit: 20, owner: 0, unit_kind: 'Spearman' }, at: { q: 20, r: 10 }, damage_to_defender: 100, defender_hp_after: 0 }),
    { type: 'UnitDestroyed', unit: 20, owner: 0, unit_kind: 'Spearman', at: { q: 20, r: 10 } } as Event,
    battle({ attacker: 30, attacker_owner: 2, attacker_at: { q: 30, r: 20 }, defender: { kind: 'Unit', unit: 31, owner: 3, unit_kind: 'Spearman' }, at: { q: 31, r: 20 } }),
  ];

  it('plays your losses first, then your wins; other fights in the background with no beat', () => {
    const plan = buildCombatPlan(events, far, after, { queue: true })!;
    const q = plan.queue!;
    expect(q.beats.map((b) => [b.at, b.loss])).toEqual([[{ q: 20, r: 10 }, true], [{ q: 5, r: 3 }, false]]);
    expect(q.beats[1].start).toBe(q.beats[0].start + q.beats[0].gap);
    // The rivals' fight is not queued: it plays from the start.
    const rival = plan.shots.find((s) => s.shooter === 30)!;
    expect(rival.launch).toBeLessThan(q.beats[0].start + 1);
    // Each beat's shot is shifted to its beat.
    expect(plan.shots.find((s) => s.shooter === 21)!.launch).toBeGreaterThanOrEqual(q.beats[0].start);
    expect(plan.shots.find((s) => s.shooter === 7)!.launch).toBeGreaterThanOrEqual(q.beats[1].start);
    expect(beatAt(q, q.beats[1].start + 1)).toBe(1);
    expect(beatAt(q, q.end)).toBe(-1);
  });

  it('a damage figure goes when the next fight takes the stage; the last fight\'s stays its full time', () => {
    const plan = buildCombatPlan(events, far, after, { queue: true })!;
    const [first, second] = plan.queue!.beats;
    const cues = battleCues(events, after);
    const lost = cues.findIndex((c) => c.hex.q === 20), won = cues.findIndex((c) => c.hex.q !== 20 && plan.queue!.beats[1].plan.cueDelay.has(`${c.hex.q},${c.hex.r}`));
    expect(lost).toBeGreaterThanOrEqual(0);
    expect(won).toBeGreaterThanOrEqual(0);
    expect(cueLeave(plan, cues[lost].hex)).toBe(second.start);
    expect(cueLeave(plan, cues[won].hex)).toBeUndefined();
    expect(cueLeave(plan, { q: 31, r: 20 })).toBeUndefined();
    const delay = (h: Hex) => plan.cueDelay.get(`${h.q},${h.r}`) ?? 0;
    const shown = (t: number, leave = true) => cuesAt(cues, t, false, delay, leave ? (h) => cueLeave(plan, h) : undefined).map((c) => c.alpha);
    const landed = delay(cues[lost].hex), out = Math.max(second.start, landed + CUE_MIN_MS);
    expect(landed).toBeGreaterThanOrEqual(first.start);
    expect(shown(landed + 1)[lost]).toBe(1);
    // However late its blow landed, it shows long enough to read.
    expect(shown(landed + CUE_MIN_MS - 1)[lost]).toBe(1);
    expect(shown(out + CUE_LEAVE_FADE_MS / 2)[lost]).toBeCloseTo(0.5);
    expect(shown(out + CUE_LEAVE_FADE_MS + 1)[lost]).toBe(0);
    // Before this change it stayed up behind the next fight.
    expect(shown(out + CUE_LEAVE_FADE_MS + 1, false)[lost]).toBe(1);
    const last = delay(cues[won].hex);
    expect(shown(last + CUE_HOLD_MS)[won]).toBe(1);
    // Skipped: what is left plays together, so nothing goes early.
    expect(cueLeave(skipQueue(plan, first.start + 10), cues[lost].hex)).toBeUndefined();
    // Skipped after it went: it does not come back.
    expect(cueLeave(skipQueue(plan, second.start + 10), cues[lost].hex)).toBe(second.start);
  });

  it('acceptance: a unit that falls in a later beat stands, at its health then, until its beat plays', () => {
    // Two losses: your Spearman (first beat), then your Archer (second beat).
    const twoLosses = [events[1], events[2],
      battle({ attacker: 9, attacker_owner: 2, attacker_at: { q: 5, r: 3 }, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' }, at: { q: 3, r: 3 }, damage_to_defender: 100, defender_hp_after: 0 }),
      { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Archer', at: { q: 3, r: 3 } } as Event];
    const lost = { ...after, units: after.units.filter((u) => u.id !== 7) } as PlayerView;
    const plan = buildCombatPlan(twoLosses, far, lost, { queue: true })!;
    const [first, second] = plan.queue!.beats;
    expect(second.at).toEqual({ q: 3, r: 3 });
    const death = plan.deaths.find((d) => d.unit.id === 7)!;
    expect(death.t).toBeGreaterThan(second.start);
    // All through the first beat: still on the map where it stood, upright, at its health before the turn.
    for (const t of [first.start, first.start + first.gap / 2, second.start - 1]) {
      const g = fxUnits(plan, t).ghosts.find((x) => x.unit.id === 7)!;
      expect(g).toBeDefined();
      expect([g.alpha, g.tilt, g.x, g.y]).toEqual([1, 0, world({ q: 3, r: 3 }).x, world({ q: 3, r: 3 }).y]);
      expect(hpAt(plan, 'u7', t)).toBe(100);
    }
    // Its own beat lands the blow and it falls.
    expect(hpAt(plan, 'u7', death.t + HP_DRAIN_MS)).toBe(0);
    expect(fxUnits(plan, death.t + DEATH_MS).ghosts.find((g) => g.unit.id === 7)).toBeUndefined();
  });

  it('never drops a fight: beats shorten to the floor to fit the budget, and longer if the floor needs it', () => {
    expect(beatGaps([3000, 3000])).toEqual([BEAT_LEAD_MS + BEAT_MAX_MS, BEAT_LEAD_MS + BEAT_MAX_MS]);
    expect(beatGaps([100])).toEqual([BEAT_LEAD_MS + BEAT_FLOOR_MS]);
    const many = beatGaps(Array(6).fill(2500));
    expect(many.reduce((a, b) => a + b, 0)).toBeCloseTo(QUEUE_BUDGET_MS);
    const lots = beatGaps(Array(20).fill(2500));
    expect(lots).toHaveLength(20);
    expect(Math.min(...lots)).toBe(BEAT_LEAD_MS + BEAT_FLOOR_MS);
  });

  it('a fight stays until its last damage figure has been seen, while the budget has room', () => {
    expect(beatGaps([1000, 1000], [1500, 1500])).toEqual([BEAT_LEAD_MS + 1500, BEAT_LEAD_MS + 1500]);
    // Five fights of 1.0 s leave 1.0 s of the budget, shared by waits of 0.5 s each.
    expect(beatGaps(Array(5).fill(1000), Array(5).fill(1500))).toEqual(Array(5).fill(BEAT_LEAD_MS + 1200));
    // A figure seen before the fight is over adds nothing, and with no room to spare the fights shorten as before.
    expect(beatGaps([1000], [900])).toEqual([BEAT_LEAD_MS + 1000]);
    expect(beatGaps(Array(6).fill(2500), Array(6).fill(3000))).toEqual(beatGaps(Array(6).fill(2500)));
    // In a real plan, the camera leaves for the next fight only once this one's figure has had its time.
    const shot = [battle({ defender_hp_after: 70 }), battle({ attacker: 21, attacker_owner: 2, attacker_at: { q: 22, r: 10 }, defender: { kind: 'Unit', unit: 20, owner: 0, unit_kind: 'Spearman' }, at: { q: 20, r: 10 } })];
    const plan = buildCombatPlan(shot, far, far, { queue: true })!, [first, second] = plan.queue!.beats;
    const landed = plan.cueDelay.get(`${first.at.q},${first.at.r}`)!;
    expect(second.start).toBeGreaterThanOrEqual(landed + CUE_MIN_MS);
    // The queue ends, and the turn's cards come up, only once the last fight's figure has had its time too.
    expect(plan.queue!.end).toBeGreaterThanOrEqual(plan.cueDelay.get(`${second.at.q},${second.at.r}`)! + CUE_MIN_MS);
  });

  it('is off without the option (an observer) and keeps one clock', () => {
    expect(buildCombatPlan(events, far, after)!.queue).toBeUndefined();
  });

  it('skip starts every beat not yet begun at once; a replay plays one engagement from 0', () => {
    const plan = buildCombatPlan(events, far, after, { queue: true })!;
    const t = plan.queue!.beats[0].start + 10;
    const skipped = skipQueue(plan, t);
    expect(skipped.queue!.skipped).toBe(true);
    expect(skipped.queue!.end + skipped.queue!.jump!).toBe(plan.queue!.end);
    expect(skipped.shots.find((s) => s.shooter === 7)!.launch).toBeLessThan(plan.shots.find((s) => s.shooter === 7)!.launch);
    const replay = replayPlan(plan.queue!.beats[0]);
    expect(replay.queue!.replay).toBe(true);
    expect(replay.shots.map((s) => s.shooter)).toEqual([21]);
  });
});

describe('a tile that changes hands', () => {
  // You are 0. Egypt (2) marches past a Barbarian (255) and falls to your Horseman, as on turn 63 of a real game.
  const A = { q: 3, r: 21 }, B = { q: 3, r: 22 }, C = { q: 3, r: 23 }, D = { q: 4, r: 23 };
  const you = view([{ id: 8, owner: 0, kind: 'Horseman', pos: { q: 2, r: 23 } }, { id: 9, owner: 2, kind: 'Archer', pos: A }, { id: 64, owner: 255, kind: 'Spearman', pos: { q: 1, r: 21 } }]);
  const far = (p: { x: number; y: number }, h: Hex) => Math.hypot(p.x - world(h).x, p.y - world(h).y) / Math.hypot(world(B).x - world(A).x, world(B).y - world(A).y);
  const fight = [battle({ attacker: 8, attacker_at: C, at: D, ranged: false, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Archer' }, defender_hp_after: 0 }), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Archer', at: D } as Event];

  it('is left before the next one walks in, though he who leaves it fights later', () => {
    const plan = buildCombatPlan([moved(9, A, B), moved(64, { q: 1, r: 21 }, { q: 2, r: 21 }), moved(9, B, C), moved(64, { q: 2, r: 21 }, A), moved(9, C, D), moved(8, { q: 2, r: 23 }, C), ...fight], you, you, { queue: true, pace: SOLID_PACE })!;
    const arrives = plan.moves.get(64)!.at(-1)!.t1;
    expect(arrives).toBeLessThan(plan.queue!.start + 1);
    for (let t = 0; t <= plan.total; t += 50) {
      const pos = fxUnits(plan, t).pos;
      expect(Math.hypot(pos.get(9)!.x - pos.get(64)!.x, pos.get(9)!.y - pos.get(64)!.y) / HEX_SIZE, `${t} ms`).toBeGreaterThan(1);
    }
    // He goes the whole way he went, and no more.
    expect(plan.moves.get(9)!.flatMap((s) => s.path.slice(1))).toEqual([B, C, D].map(world));
  });

  it.each([['3D', SOLID_PACE], ['2D', FLAT_PACE]] as const)('keeps each march whole when the fights are skipped, on the %s map', (_name, pace) => {
    const plan = buildCombatPlan([moved(9, A, B), moved(64, { q: 1, r: 21 }, { q: 2, r: 21 }), moved(9, B, C), moved(64, { q: 2, r: 21 }, A), moved(9, C, D), moved(8, { q: 2, r: 23 }, C), ...fight], you, you, { queue: true, pace })!;
    const first = plan.queue!.background.moves.get(9)!.at(-1)!, hex = Math.hypot(world(B).x - world(A).x, world(B).y - world(A).y);
    for (const at of [0, first.t0 + 1, (first.t0 + first.t1) / 2, first.t1, plan.queue!.start, plan.queue!.start + 1]) {
      const p = skipQueue(plan, at), steps = p.moves.get(9)!;
      steps.slice(1).forEach((s, i) => expect(s.t0, `skipped at ${at}`).toBeGreaterThanOrEqual(steps[i]!.t1));
      for (let t = at; t < p.total; t += 10) for (const id of [8, 9, 64]) {
        const [was, now] = [t, t + 10].map((ms) => stepPos(p.moves.get(id)!, ms));
        expect(Math.hypot(now!.x - was!.x, now!.y - was!.y) / hex, `skipped at ${at}, unit ${id} at ${t}`).toBeLessThan(0.15);
      }
      // The blow waits with them, and he falls after it.
      const blow = p.clashes[0]!, ends = Math.max(...[8, 9].map((id) => p.moves.get(id)!.filter((s) => s.t0 < blow.t).at(-1)!.t1));
      expect(blow.t, `skipped at ${at}`).toBeGreaterThanOrEqual(ends - 1);
      expect(p.deaths[0]!.t).toBeGreaterThanOrEqual(blow.t);
      expect(p.total).toBeLessThanOrEqual(plan.total + 0.1);
    }
  });

  it('is entered only after the fight, when he who stood there fell in it', () => {
    const E = { q: 5, r: 23 }, F = { q: 6, r: 23 };
    const there = { ...you, units: you.units.map((u) => u.id === 9 ? { ...u, pos: D } : u.id === 64 ? { ...u, pos: F } : { ...u, pos: C }) } as PlayerView;
    const plan = buildCombatPlan([...fight, moved(64, F, E), moved(64, E, D)], there, there, { queue: true, pace: SOLID_PACE })!;
    const fell = plan.deaths.find((d) => d.unit.id === 9)!.t;
    // Up to the tile he walks with everyone else, and there he waits.
    expect(far(stepPos(plan.moves.get(64)!, plan.queue!.start), E)).toBeLessThan(0.01);
    expect(far(stepPos(plan.moves.get(64)!, fell), D)).toBeGreaterThan(0.4);
    expect(stepPos(plan.moves.get(64)!, plan.total)).toEqual(world(D));
  });
});

describe('Field Cannon release on the 3D table', () => {
  const guns = view([...before.units.map(u => u.id === 7 ? { ...u, kind: 'FieldCannon' } : u),
    { id: 11, owner: 2, kind: 'Arquebusier', pos: { q: 5, r: 3 } }]);
  const make = (events: Event[], solid: boolean, queue = false) => buildCombatPlan(events, guns, guns, { pace: solid ? SOLID_PACE : FLAT_PACE, queue })!;
  const impact = (p: ReturnType<typeof make>) => p.shots.map(s => s.launch + s.flight);

  it('halves flight without moving a hit, damage, death or the end of the turn', () => {
    for (const queue of [true, false]) {
      const events = [battle({ damage_to_defender: 100 }), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at: { q: 5, r: 3 } } as Event];
      const flat = make(events, false, queue), solid = make(events, true, queue);
      expect(flat.shots[0]!.fieldCannon).toBeUndefined();
      expect(solid.shots[0]!.fieldCannon).toBe(true);
      expect(solid.shots[0]!.flight).toBeCloseTo(flat.shots[0]!.flight / 2);
      expect(impact(solid)).toEqual(impact(flat));
      expect(solid.cueDelay).toEqual(flat.cueDelay);
      expect(solid.hp).toEqual(flat.hp);
      expect(solid.deaths).toEqual(flat.deaths);
      expect(solid.total).toBe(flat.total);
    }
  });

  it('leaves city guns, siege bombards and unidentified shooters on their usual flight', () => {
    const v = view(guns.units, before.cities);
    v.players[0]!.era = 4;
    v.players[1]!.era = 4;
    v.units[0]!.owner = 2;
    v.units[0]!.kind = 'Arquebusier';
    v.units[0]!.siege = true;
    const events = [battle({ attacker: { city: 1 } }), battle({ at: v.cities[0]!.pos, defender: { kind: 'City', city: 1, owner: 2 } }), battle({ attacker: 99 })];
    const shots = buildCombatPlan(events, v, v, { pace: SOLID_PACE })!.shots;
    expect(shots.map(s => s.kind)).toEqual(['ball', 'ball', 'ball']);
    expect(shots).toEqual(buildCombatPlan(events, v, v)!.shots);
  });

  it('allows longer flights in a crowded volley and releases before the crew falls', () => {
    const mixed = [battle({}), battle({ attacker: 11 })];
    const p = make(mixed, true);
    expect(p.shots[1]!.launch - p.shots[0]!.launch).toBeGreaterThanOrEqual(150);
    expect(impact(p)).toEqual(impact(make(mixed, false)));
    const counter = [battle({ attacker: 11, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'FieldCannon' }, damage_to_defender: 100 }),
      { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'FieldCannon', at: { q: 3, r: 3 } } as Event, battle({})];
    const volley = make(counter, true);
    expect(volley.shots[1]!.launch).toBe(volley.deaths[0]!.t - 1);
  });
});
