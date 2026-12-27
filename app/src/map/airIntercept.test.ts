import { describe, expect, it } from 'vitest';
import { buildCombatPlan, interceptionHex, interceptImpacts, interceptPoses, INTERCEPT_FALL_MS, type FxIntercept } from './combatFx';
import { interceptBad, interceptCaption } from './combatFxDraw';
import { pixelToHex } from '../hex';
import { HEX_SIZE } from './grid';
import { battleCues } from './cues';
import { battleSoundCues } from '../feel/battleSound';
import { contextFromViews, formatEvents } from '../format';
import type { Event, Hex, PlayerView } from '../types';

// Your Jet Bomber (40) based at (3,3) is met by a rival Fighter (77) based in a city at (9,3).
const view = (over: Partial<{ air: boolean; hasAirDefence: boolean }> = {}) => ({
  me: 0, team: 0, width: 40, height: 30,
  players: [{ id: 0, team: 0, era: 7 }, { id: 2, team: 1, era: 7 }],
  units: [],
  cities: [{ id: 1, owner: 0, pos: { q: 3, r: 3 }, hp: 200, max_hp: 200, name: 'Bern' }, { id: 2, owner: 2, pos: { q: 9, r: 3 }, hp: 200, max_hp: 200, name: 'Khanbaliq', has_air_defence: !!over.hasAirDefence }],
  aircraft: over.air === false ? [] : [{ id: 40, owner: 0, kind: 'JetBomber', city: 1, hp: 100 }],
}) as unknown as PlayerView;

const intercept = (over: Partial<Extract<Event, { type: 'Battle' }>> = {}) => ({
  type: 'Battle', attacker: 40, attacker_owner: 0, defender: { kind: 'Unit', unit: 77, owner: 2, unit_kind: 'Fighter' },
  at: { q: 9, r: 3 }, attacker_at: { q: 3, r: 3 }, damage_to_attacker: 100, damage_to_defender: 20,
  attacker_hp_after: 0, defender_hp_after: 80, ranged: false, air_strike: true, meeting: false,
  attacker_strength: { total: 70, parts: [] }, defender_strength: { total: 40, parts: [] }, ...over,
}) as Event;
const destroyed = (unit: number, owner: number, kind: string, at: Hex) => ({ type: 'UnitDestroyed', unit, owner, unit_kind: kind, at }) as Event;

describe('an air strike met in the air', () => {
  it('meets out from the Fighter’s base toward the striker, or over the base when the striker’s base is unseen', () => {
    expect(interceptionHex(intercept() as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 7, r: 3 });
    expect(interceptionHex(intercept({ attacker_at: { q: 6, r: 3 } }) as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 8, r: 3 });
    expect(interceptionHex(intercept({ attacker_at: undefined }) as Extract<Event, { type: 'Battle' }>)).toEqual({ q: 9, r: 3 });
  });

  it('is an interception, never a melee clash, and the shot-down bomber never topples like a soldier at its base', () => {
    const plan = buildCombatPlan([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], view(), view({ air: false }))!;
    expect(plan.clashes).toEqual([]);
    expect(plan.deaths).toEqual([]);
    expect(plan.ghosts.size).toBe(0);
    expect(plan.intercepts).toHaveLength(1);
    const x = plan.intercepts[0];
    expect([x.striker, x.fighter, x.strikerDown, x.fighterDown]).toEqual(['JetBomber', 'Fighter', true, false]);
    expect(plan.total).toBeGreaterThan(x.tOut + INTERCEPT_FALL_MS);
    // The movement rounds wait for the exchange of fire, not for the fall.
    expect(plan.volley).toBeGreaterThan(x.tOut);
    expect(plan.volley).toBeLessThan(x.tOut + INTERCEPT_FALL_MS);
  });

  it('flies the striker in, sends the Fighter up from its base to sit behind it, and brings the loser down', () => {
    const x = buildCombatPlan([intercept()], view(), view())!.intercepts[0];
    const at = (t: number) => interceptPoses(x, t);
    expect(at(x.t0 - 1).striker).toBeNull();
    expect(at(x.tMeet - 1200).fighter).toBeNull();
    // The Fighter leaves from its base, low, and climbs.
    const climb = at(x.tMeet - 1000).fighter!;
    expect(Math.hypot(climb.x - x.base.x, climb.y - x.base.y)).toBeLessThan(40);
    expect(climb.alt).toBeLessThan(0.6);
    // In the exchange it sits behind the striker (the striker flies west to east here).
    const mid = at(x.tMeet + 400);
    expect(mid.fighter!.x).toBeLessThan(mid.striker!.x);
    expect(mid.striker!.alt).toBe(1);
    // The bomber falls, trailing smoke, and is gone once it hits the ground; the Fighter breaks off for home.
    const falling = at(x.tOut + INTERCEPT_FALL_MS / 2).striker!;
    expect(falling.alt).toBeLessThan(1);
    expect(falling.smoke).toBe(1);
    expect(at(x.tOut + INTERCEPT_FALL_MS + 10).striker).toBeNull();
    // The Fighter took a few hits: it smokes a little but flies on.
    expect(at(x.tOut + 300).fighter!.smoke).toBeGreaterThan(0);
    expect(at(x.tOut + 300).fighter!.alt).toBeGreaterThan(0.9);
    expect(interceptImpacts(x)).toHaveLength(1);
    // It comes down short of the target, on open ground: never on the Fighter's city it was striking.
    const crash = pixelToHex(interceptImpacts(x)[0].at.x, interceptImpacts(x)[0].at.y, HEX_SIZE);
    expect(crash).not.toEqual({ q: 9, r: 3 });
    expect(Math.abs(crash.q - 9) + Math.abs(crash.r - 3) + Math.abs(crash.q + crash.r - 12)).toBeGreaterThanOrEqual(4);
    // The Fighter flies home to its own city.
    const home = at(x.tOut + 1400).fighter!;
    expect(Math.hypot(home.x - x.base.x, home.y - x.base.y)).toBeLessThan(HEX_SIZE * 0.5);
    expect(interceptCaption(x)).toBe('Your Jet Bomber shot down');
    expect(interceptBad(x)).toBe(true);
  });

  it('turns a surviving striker back, its strike not landed', () => {
    const x = buildCombatPlan([intercept({ attacker_hp_after: 40, damage_to_attacker: 60 })], view(), view())!.intercepts[0];
    expect(x.strikerDown).toBe(false);
    const late = interceptPoses(x, x.tOut + 900).striker!;
    expect(late.alt).toBe(1);
    // Heading back the way it came, smoking from its wounds.
    expect(Math.cos(late.ang)).toBeLessThan(0);
    expect(late.smoke).toBeGreaterThan(0);
    expect(interceptImpacts(x)).toEqual([]);
    expect(interceptCaption(x)).toBe('The strike did not land');
    expect(interceptBad(x)).toBe(true);
  });

  it('shows the Fighter going down when it loses, and a city’s Air Defence as guns from the ground', () => {
    const lost = buildCombatPlan([intercept({ attacker_hp_after: 60, defender_hp_after: 0, damage_to_defender: 100 })], view(), view())!.intercepts[0];
    expect([lost.strikerDown, lost.fighterDown]).toEqual([false, true]);
    expect(interceptCaption(lost)).toBe('Fighter shot down');
    // The rival's Fighter lost is good news for you.
    expect(interceptBad(lost)).toBe(false);
    const aa = buildCombatPlan([intercept({ defender: { kind: 'Unit', unit: 90, owner: 2, unit_kind: 'JetFighter' }, damage_to_defender: 0, defender_hp_after: 100 })], view({ hasAirDefence: true }), view({ hasAirDefence: true }))!.intercepts[0];
    expect(aa.fighter).toBeNull();
    expect(interceptPoses(aa, aa.tMeet).fighter).toBeNull();
  });

  it('places a dogfight over the raid and leaves its Bomber result open', () => {
    const v = view();
    v.aircraft![0].kind = 'Fighter';
    const duel = intercept({ meeting: true, attacker_hp_after: 50, defender_hp_after: 50, damage_to_attacker: 50, damage_to_defender: 50 });
    const scene = buildCombatPlan([duel], v, v)!.intercepts[0];
    expect(scene.meetHex).toEqual({ q: 9, r: 3 });
    expect(interceptCaption(scene)).toBe('Both Fighters engaged');
    expect(interceptBad(scene)).toBe(false);
    expect(battleCues([duel], v)).toMatchObject([{ text: 'Dogfight', tone: 'neutral' }]);
  });

  it('sounds engines, machine guns and a blast, never a sword clash or a soldier’s fall', () => {
    const plan = buildCombatPlan([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], view(), view({ air: false }))!;
    const sounds = battleSoundCues(plan).map((c) => c.sound);
    expect(sounds).toEqual(['jet', 'aircraft', 'airGuns', 'airGuns', 'airGuns', 'explosion']);
    const x: FxIntercept = { ...plan.intercepts[0], fighter: null };
    expect(battleSoundCues({ ...plan, intercepts: [x] }).map((c) => c.sound)).toContain('shellFire');
  });

  it('marks the map where they met, not the bases: "Shot down" for the bomber, "Intercepted" when it survived', () => {
    const me = view();
    expect(battleCues([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], me).map((c) => [c.hex, c.text, c.tone, c.air]))
      .toEqual([[{ q: 7, r: 3 }, 'Shot down', 'bad', true]]);
    expect(battleCues([intercept({ attacker_hp_after: 40 })], me).map((c) => [c.text, c.tone])).toEqual([['Intercepted', 'bad']]);
  });

  it('reports the loss once, as shot down in the interception, not as "destroyed at" the bomber’s base', () => {
    const v = { ...view(), players: [{ id: 0, team: 0, era: 7, faction: 'Switzerland' }, { id: 2, team: 1, era: 7, faction: 'Byzantium' }] } as unknown as PlayerView;
    const lines = formatEvents([intercept(), destroyed(40, 0, 'JetBomber', { q: 3, r: 3 })], contextFromViews(v, v)).map((l) => l.text);
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatch(/intercepted by .*The Jet Bomber was shot down\.$/);
  });
});
