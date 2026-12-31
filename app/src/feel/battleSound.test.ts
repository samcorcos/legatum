import { describe, expect, it } from 'vitest';
import { buildCombatPlan, FLAT_PACE, replayPlan, SOLID_PACE, world, type CombatPlan } from '../map/combatFx';
import { contextFromViews, formatEvents } from '../format';
import { hexAt } from '../hex';
import type { Event, Hex, PlayerView } from '../types';
import { battleSoundCues, CUE_MERGE_MS, MAX_BATTLE_CUES } from './battleSound';

const plan = (p: Partial<Record<'shots' | 'clashes' | 'deaths' | 'captures', unknown[]>>) =>
  ({ shots: [], clashes: [], deaths: [], captures: [], intercepts: [], ...p }) as unknown as CombatPlan;
const W = 40, H = 30;
const view = (units: { id: number; owner: number; kind: string; pos: Hex }[] = [], over: { era?: number; dark?: (h: Hex) => boolean; cities?: object[] } = {}) => ({
  me: 0, team: 0, turn: 9, width: W, height: H, players: [{ id: 0, team: 0, era: 3, faction: 'Rome' }, { id: 2, team: 1, era: over.era ?? 1, faction: 'Sparta' }, { id: 3, team: 2, era: 1, faction: 'India' }],
  tiles: Array.from({ length: W * H }, (_, i) => ({ explored: true, visible: !over.dark?.(hexAt(i, W)), terrain: 'Grassland' })),
  units: units.map((u) => ({ hp: 100, military: true, ranged: 0, ...u })), cities: over.cities ?? [], aircraft: [], diplomacy: { met: [0, 1, 2], relations: [], proposals: [] }, barbarian_camps: [],
}) as unknown as PlayerView;
const lit = view();
const names = (p: CombatPlan, v = lit) => battleSoundCues(p, v).map((c) => `${c.sound}@${c.t}`);
/** A strike on this seat's own unit: it sees the aircraft over its target. */
const run = { from: world({ q: 9, r: 3 }), to: world({ q: 5, r: 3 }), owner: 2, struck: 0 };

describe('battle sound cues', () => {
  it('has nothing to say without a battle', () => {
    expect(battleSoundCues(null, lit)).toEqual([]);
    expect(battleSoundCues(plan({}), lit)).toEqual([]);
  });

  it('sounds a volley as it leaves and as it lands, and only a hit lands', () => {
    expect(names(plan({ shots: [
      { kind: 'arrows', launch: 100, flight: 500, hit: true, seed: 1 },
      { kind: 'bolts', launch: 900, flight: 400, hit: false, seed: 2 },
      { kind: 'stone', launch: 1500, flight: 800, hit: true, seed: 3 },
    ] }))).toEqual(['bow@100', 'arrowHit@600', 'bow@900', 'siegeLaunch@1500', 'siegeHit@2300']);
  });

  it('sounds muskets, rifles, cannon, shells, rockets, drones, tanks and aircraft; a gunpowder-age soldier falls with a cry and a machine with a blast', () => {
    expect(names(plan({
      shots: ['shot', 'ball', 'shell', 'rocket', 'drone'].map((kind) => ({ kind, launch: 0, flight: 300, hit: true, seed: 1 })),
      clashes: [{ t: 500, mounted: false, guns: true, rifles: true, seed: 1 }, { t: 900, mounted: false, guns: true, seed: 2 }],
      deaths: [{ unit: { kind: 'Rifleman' }, t: 700, seed: 1 }, { unit: { kind: 'Tank' }, t: 900, seed: 1 }],
    }))).toEqual(['cannon@0', 'musket@0', 'shellFire@0', 'rocketLaunch@0', 'drone@0', 'explosion@300', 'gunshot@500', 'fall@700', 'explosion@900', 'musket@900']);
    expect(names(plan({ deaths: [{ unit: { kind: 'Settler' }, t: 100, seed: 1 }] }))).toEqual([]);
    // Rocket Artillery fires a rocket launch whoosh (not a cannon/shellFire), followed by an explosion on impact.
    expect(names(plan({ shots: [{ kind: 'rocket', launch: 100, flight: 700, hit: true, seed: 1 }] }))).toEqual(['rocketLaunch@100', 'explosion@800']);
    // A Combat Drone hums on launch and explodes on impact.
    expect(names(plan({ shots: [{ kind: 'drone', launch: 100, flight: 560, hit: true, seed: 1 }] }))).toEqual(['drone@100', 'explosion@660']);
    // Tanks and autonomous armour fire a tank gun (shellFire), never small arms or hooves.
    expect(names(plan({ clashes: [{ t: 600, mounted: true, guns: true, rifles: true, armour: true, seed: 1 }] }))).toEqual(['shellFire@600']);
    // Gunpowder horse units (Cuirassier, Cavalry) lead their charge with hooves before firing.
    expect(names(plan({ clashes: [{ t: 600, mounted: true, guns: true, rifles: false, armour: false, seed: 1 }] }))).toEqual(['hooves@150', 'musket@600']);
    expect(names(plan({ clashes: [{ t: 600, mounted: true, guns: true, rifles: true, armour: false, seed: 1 }] }))).toEqual(['hooves@150', 'gunshot@600']);
    // An aircraft is heard before its bombs land: a propeller one and a jet each by its own recording.
    expect(names(plan({ shots: [{ ...run, kind: 'bombs', craft: 'Bomber', launch: 2000, flight: 600, hit: true, seed: 1 }] }))).toEqual(['aircraft@500', 'explosion@2600']);
    expect(names(plan({ shots: [{ ...run, kind: 'bombs', craft: 'JetBomber', launch: 2000, flight: 600, hit: true, seed: 1 }] }))).toEqual(['jet@500', 'explosion@2600']);
    expect(names(plan({ shots: [{ ...run, kind: 'bombs', craft: 'Fighter', launch: 2000, flight: 600, hit: true, seed: 1 }] }))).toEqual(['aircraft@500', 'explosion@2600']);
    expect(names(plan({ shots: [{ ...run, kind: 'bombs', craft: 'StealthFighter', launch: 2000, flight: 600, hit: true, seed: 1 }] }))).toEqual(['jet@500', 'explosion@2600']);
  });

  it('leads a mounted charge with hooves, voices an old-world unit’s fall and a razed city’s collapse', () => {
    expect(names(plan({
      clashes: [{ t: 1000, mounted: true, guns: false, seed: 5 }, { t: 100, mounted: true, guns: false, seed: 6 }],
      deaths: [{ unit: { kind: 'Spearman' }, t: 1300, seed: 1 }],
      captures: [{ t: 2000, razed: true, city: 3 }, { t: 2600, razed: false, city: 4 }],
    }))).toEqual(['hooves@0', 'clash@100', 'clash@1000', 'death@1300', 'collapse@2000']);
  });

  it('merges the same sound struck together and keeps only a few of each kind', () => {
    const together = plan({ clashes: [0, 40, CUE_MERGE_MS - 1, CUE_MERGE_MS + 5].map((t) => ({ t, mounted: false, guns: false, seed: t })) });
    expect(names(together)).toEqual(['clash@0', `clash@${CUE_MERGE_MS + 5}`]);
    const crowded = plan({ clashes: Array.from({ length: 40 }, (_, i) => ({ t: i * 300, mounted: false, guns: false, seed: i })) });
    expect(names(crowded)).toEqual(['clash@0', 'clash@300']);
  });

  it('a crowded turn keeps what matters most: the volleys never silence the clash, the fall and the collapse', () => {
    const cues = battleSoundCues(plan({
      shots: Array.from({ length: 5 }, (_, i) => ({ kind: 'arrows', launch: i * 190, flight: 500, hit: true, seed: i })),
      clashes: [{ t: 2000, mounted: true, guns: false, seed: 1 }],
      deaths: [{ unit: { kind: 'Archer' }, t: 2300, seed: 1 }],
      captures: [{ t: 3000, razed: true, city: 7 }],
    }), lit);
    expect(cues.length).toBeLessThanOrEqual(MAX_BATTLE_CUES);
    expect(cues.map((c) => c.sound)).toEqual(['bow', 'bow', 'arrowHit', 'arrowHit', 'hooves', 'clash', 'death', 'collapse']);
    expect(cues.map((c) => c.t)).toEqual([...cues.map((c) => c.t)].sort((a, b) => a - b));
  });
});

it('sounds a Field Cannon hit once, leaving misses and other balls alone', () => {
  const ball = { kind: 'ball', launch: 700, flight: 278, hit: true, seed: 1 };
  expect(names(plan({ shots: [{ ...ball, fieldCannon: true }] }))).toEqual(['cannon@700', 'siegeHit@978']);
  for (const s of [ball, { ...ball, fieldCannon: true, hit: false }]) expect(names(plan({ shots: [s] }))).toEqual(['cannon@700']);
});

describe('a shooter out of sight (#4592)', () => {
  const me = { id: 8, owner: 0, kind: 'Spearman', pos: { q: 5, r: 3 } }, at = { q: 7, r: 3 };
  const fired = (over: object = {}) => ({ type: 'Battle', attacker: 77, attacker_owner: 2, attacker_at: at, defender: { kind: 'Unit', unit: 8, owner: 0, unit_kind: 'Spearman' }, at: me.pos,
    damage_to_attacker: 0, damage_to_defender: 30, attacker_hp_after: 100, defender_hp_after: 70, ranged: true, meeting: false,
    attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] }, ...over }) as unknown as Event;
  const sounds = (events: Event[], before: PlayerView, after: PlayerView, opts = {}) => battleSoundCues(buildCombatPlan(events, before, after, opts), after).map((c) => c.sound);

  it.each([
    ['arrows', 'bow', 'arrowHit'], ['bolts', 'bow', 'arrowHit'], ['stone', 'siegeLaunch', 'siegeHit'], ['shot', 'musket', null], ['ball', 'cannon', 'siegeHit'],
    ['shell', 'shellFire', 'explosion'], ['rocket', 'rocketLaunch', 'explosion'], ['drone', 'drone', 'explosion'],
  ])('%s: the launch is heard only from one in sight, the hit from both', (kind, launch, hit) => {
    const shot = { kind, launch: 100, flight: 500, hit: true, seed: 1, ...(kind === 'ball' && { fieldCannon: true }) };
    const lands = hit ? [`${hit}@600`] : [];
    expect(names(plan({ shots: [shot] }))).toEqual([`${launch}@100`, ...lands]);
    expect(names(plan({ shots: [{ ...shot, unseen: true }] }))).toEqual(lands);
  });

  it.each([
    ['Archer', 'bow'], ['Crossbowman', 'bow'], ['Arquebusier', 'musket'], ['FieldCannon', 'cannon'], ['Artillery', 'shellFire'], ['RocketArtillery', 'rocketLaunch'], ['CombatDrone', 'drone'],
  ])('a rival %s is heard in sight, and one that then falls or walks into the fog too', (kind, launch) => {
    const both = view([me, { id: 77, owner: 2, kind, pos: at }]), gone = view([me]);
    expect(sounds([fired()], both, both)).toContain(launch);
    // The report still names it and where it fired from.
    expect(sounds([fired()], both, gone)).toContain(launch);
    expect(sounds([fired(), { type: 'UnitDestroyed', unit: 77, owner: 2, unit_kind: kind, at } as Event], both, gone)).toContain(launch);
  });

  it.each([1, 3, 4, 7])('never sounds a launch from the fog, whatever its empire of era %i has: on both maps, in the queue and in a replay', (era) => {
    const v = view([me], { era }), hidden = fired({ attacker_at: undefined });
    expect(formatEvents([hidden], contextFromViews(v, v))[0]!.text).toContain('from out of sight');
    const heard = era <= 3 ? ['arrowHit'] : era === 7 ? ['explosion'] : [];
    for (const pace of [FLAT_PACE, SOLID_PACE]) {
      expect(sounds([hidden], v, v, { pace })).toEqual(heard);
      const queued = buildCombatPlan([hidden], v, v, { pace, queue: true })!;
      expect(battleSoundCues(queued, v).map((c) => c.sound)).toEqual(heard);
      expect(battleSoundCues(replayPlan(queued.queue!.beats[0]!), v).map((c) => c.sound)).toEqual(heard);
    }
  });

  it('hears a city the report names, and not one this seat has never seen', () => {
    const shot = fired({ attacker: { city: 4 } }), known = view([me], { cities: [{ id: 4, owner: 2, pos: at, name: 'Sparta', hp: 200, max_hp: 200 }] });
    expect(sounds([shot], known, known)).toEqual(['bow', 'arrowHit']);
    expect(sounds([fired({ attacker: { city: 4 }, attacker_at: undefined })], view([me]), view([me]))).toEqual(['arrowHit']);
  });

  it('hears an aircraft over your unit, whose base is unknown, and none where this seat sees nothing', () => {
    const strike = fired({ attacker_at: undefined, air_strike: true }), v = view([me], { era: 7 });
    for (const pace of [FLAT_PACE, SOLID_PACE]) {
      expect(sounds([strike], v, v, { pace })).toEqual(['aircraft', 'explosion']);
      const queued = buildCombatPlan([strike], v, v, { pace, queue: true })!;
      expect(battleSoundCues(replayPlan(queued.queue!.beats[0]!), v).map((c) => c.sound)).toEqual(['aircraft', 'explosion']);
      const others = fired({ attacker_at: undefined, air_strike: true, defender: { kind: 'Unit', unit: 9, owner: 3, unit_kind: 'Spearman' } }), dark = view([], { era: 7, dark: () => true });
      expect(sounds([others], dark, dark, { pace })).toEqual(['explosion']);
    }
  });

  it('hears the engines and guns of an air fight only in sight, and a crash either way', () => {
    const met = fired({ attacker_at: undefined, air_strike: true, ranged: false, damage_to_attacker: 100, attacker_hp_after: 0, at: { q: 9, r: 3 }, defender: { kind: 'Unit', unit: 9, owner: 3, unit_kind: 'JetFighter' } });
    const bright = view([], { era: 7 }), dark = view([], { era: 7, dark: () => true });
    for (const pace of [FLAT_PACE, SOLID_PACE]) {
      // The tile was in sight before the turn, so the report has the fight, and is not any more.
      expect(sounds([met], bright, bright, { pace })).toEqual(['aircraft', 'jet', 'airGuns', 'airGuns', 'airGuns', 'explosion']);
      expect(sounds([met], bright, dark, { pace })).toEqual(['explosion']);
    }
  });
});
