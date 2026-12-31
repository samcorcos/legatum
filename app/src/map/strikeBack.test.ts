import { expect, it } from 'vitest';
import { hexAt } from '../hex';
import type { Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan, cueShownAt, fightsOver, FLAT_PACE, fxUnits, hpAt, lossLabelAt, SOLID_FALL, SOLID_PACE, type Pace } from './combatFx';
import { battleCues, cuesAt } from './cues';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';

const REST = 0, STRIKE = 2, HIT = 3, FALL = 4;
const hex = (i: number) => hexAt(i, 16);
const unit = (id: number, owner: number, tile: number, kind = 'Spearman') => ({ id, kind, owner, pos: hex(tile), hp: 100, military: true }) as unknown as UnitView;
/** 1 (ours) and 2 (theirs) stand side by side; 3 is ours too, on the other side of 2. */
const scene = (units = [unit(1, 0, 33), unit(2, 1, 34), unit(3, 0, 35)]) => ({ width: 16, height: 5, me: 0, team: 0, turn: 4, tiles: Array.from({ length: 80 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
  players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Athens', era: 2 }], cities: [], aircraft: [], barbarian_camps: [], units }) as unknown as PlayerView;
const where: Record<number, number> = { 1: 33, 2: 34, 3: 35 };
const owner = (id: number) => id === 2 ? 1 : 0;
const melee = (by: number, on: number, back: number, left: { by?: number; on?: number } = {}, more: object = {}) => ({ type: 'Battle', attacker: by, attacker_owner: owner(by), defender: { kind: 'Unit', unit: on, owner: owner(on), unit_kind: 'Spearman' },
  at: hex(where[on]!), attacker_at: hex(where[by]!), damage_to_attacker: back, damage_to_defender: 30, attacker_hp_after: left.by ?? 100 - back, defender_hp_after: left.on ?? 70, ranged: false, meeting: false, ...more }) as unknown as Event;
const lost = (id: number) => ({ type: 'UnitDestroyed', unit: id, owner: owner(id), unit_kind: 'Spearman', at: hex(where[id]!) }) as unknown as Event;
const without = (...gone: number[]) => scene(scene().units.filter(u => !gone.includes(u.id)));

function played(events: Event[], after = scene(), before = scene(), pace: Pace = SOLID_PACE) {
  const plan = buildCombatPlan(events, before, after, { pace, queue: true })!, poser = unitPoser();
  let clock = 0, ids: number[] = [];
  const at = (t: number, ms = 5) => {
    const fx = fxUnits(plan, t), input = { view: after, cam: { zoom: 2 }, fx: { plan, t }, unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
    ids = poser.cast(input)?.map(m => m.id) ?? ids;
    const { rows } = poser.pose(input, clock += ms);
    return new Map(Array.from({ length: rows.length / POSE_WIDTH }, (_, i) => {
      const r = rows.subarray(i * POSE_WIDTH);
      return [ids[r[0]!]!, { x: r[2]!, facing: r[4]!, clip: r[6]!, progress: r[7]!, lean: r[15]! }] as const;
    }));
  };
  return { plan, at, blow: plan.clashes[0]!.t };
}

it('has the defender strike back right after the blow, and the attacker reel from it without breaking off his own', () => {
  const { plan, at, blow } = played([melee(1, 2, 20)]), calm = played([melee(1, 2, 0)]);
  expect(plan.answers!.map(a => [a.attacker, a.defender, a.t - blow])).toEqual([[2, 1, 200]]);
  // The attacker's panel and the bar over him keep his old health until then.
  expect(fightsOver(plan, 1)).toBe(blow + 200);
  expect([hpAt(plan, 'u1', blow + 199), hpAt(plan, 'u1', blow + 800)]).toEqual([100, 80]);
  let landed = -1;
  for (let dt = -400; dt < 900; dt += 5) {
    const now = at(blow + dt), was = calm.at(blow + dt), a = now.get(1)!, b = now.get(2)!;
    // The attacker's own strike, place and turn are as they were until he is struck.
    expect([a.clip, a.progress, a.facing], `${dt}`).toEqual([was.get(1)!.clip, was.get(1)!.progress, was.get(1)!.facing]);
    if (dt <= 200) expect([a.x, a.lean], `${dt}`).toEqual([was.get(1)!.x, was.get(1)!.lean]);
    if (dt >= -150 && dt < 850) expect(b.clip, `${dt}`).toBe(STRIKE);
    if (landed < 0 && b.clip === STRIKE && b.progress >= 0.3499) landed = dt;
    else expect(a.x, `${dt}`).toBeLessThanOrEqual(was.get(1)!.x + 1e-4);
    if (dt === 300) { expect(a.x).toBeLessThan(was.get(1)!.x - 4); expect(a.lean).toBeLessThan(-0.1); }
  }
  expect(landed).toBe(200);
  // He faces the one who struck him.
  expect(at(blow + 200).get(2)!.facing).toBeCloseTo(Math.PI / 2);
});

it('never pulls an attacker of any kind toward the one who strikes him', () => {
  for (const kind of ['Spearman', 'Horseman', 'Tank', 'HunterKiller']) for (const terrain of ['Grassland', 'Ocean']) {
    const ground = () => { const v = scene([unit(1, 0, 33, kind), unit(2, 1, 34), unit(3, 0, 35)]); v.tiles.forEach(t => { t.terrain = terrain as typeof t.terrain; }); return v; };
    const { at, blow } = played([melee(1, 2, 20)], ground(), ground()), calm = played([melee(1, 2, 0)], ground(), ground());
    let least = 0;
    for (let dt = 205; dt < 800; dt += 5) {
      const by = at(blow + dt).get(1)!.x - calm.at(blow + dt).get(1)!.x;
      expect(by, `${kind} ${terrain} ${dt}`).toBeLessThanOrEqual(1e-4);
      least = Math.min(least, by);
    }
    expect(least, `${kind} ${terrain}`).toBeLessThan(-1);
  }
});

it('never lets his bar rise again when another enemy strikes him in the same round', () => {
  const other = melee(4, 1, 0, { on: 50 }, { attacker_owner: 1, attacker_at: hex(32) });
  const { plan, blow } = played([melee(1, 2, 20), other]);
  expect(plan.answers![0]!.t).toBe(blow + 200);
  expect(plan.hp.get('u1')).toEqual([{ t: -Infinity, hp: 100 }, { t: blow, hp: 80 }, { t: blow, hp: 50 }]);
});

/** The numbers on the map at `t`. */
const numbers = (events: Event[], after: PlayerView, plan: ReturnType<typeof played>['plan'], t: number) =>
  cuesAt(battleCues(events, after, '3d'), t, false, (h, by) => cueShownAt(plan, h, by)).filter(c => c.alpha > 0).map(c => [c.unit, c.text]);

it('shows what a blow cost him as he is struck back for it, even if another enemy strikes him first', () => {
  const events = [melee(1, 2, 20), melee(4, 1, 0, { on: 50 }, { attacker_owner: 1, attacker_at: hex(32) })];
  for (const e of [events, events.slice(0, 1)]) {
    const { plan, blow } = played(e);
    expect(numbers(e, scene(), plan, blow + 199)).toEqual([[2, '−30']]);
    expect(numbers(e, scene(), plan, blow + 200)).toEqual([[2, '−30'], [1, '−20']]);
  }
  // Struck first by the other, he shows what that cost him, at once.
  const first = [...events].reverse(), { plan, blow } = played(first);
  expect(numbers(first, scene(), plan, blow)).toEqual([[1, '−30'], [2, '−30']]);
});

it('shows it as he is struck back to one who sees him for the first time', () => {
  const e = [melee(1, 2, 20)], { plan, blow } = played(e, scene(), without(1));
  expect(plan.hp.has('u1')).toBe(false);
  expect(numbers(e, scene(), plan, blow + 199)).toEqual([[2, '−30']]);
  expect(numbers(e, scene(), plan, blow + 200)).toEqual([[2, '−30'], [1, '−20']]);
});

it('lets a defender strike before he falls to someone out of sight, at the time his own fall already shows', () => {
  const unseen = (more: object) => melee(77, 2, 0, { on: 0 }, { attacker_owner: 0, attacker_at: undefined, ...more });
  const { plan, at, blow } = played([melee(1, 2, 20), unseen({}), lost(2)], without(2));
  expect([plan.answers!.length, plan.answers![0]!.t, plan.deaths[0]!.t]).toEqual([1, blow, blow]);
  expect(at(blow - 5).get(2)!.clip).toBe(STRIKE);
  expect(at(blow - 5).get(2)!.progress).toBeGreaterThan(0.34);
  // Seen or not, the one who killed him changes no time.
  expect(played([melee(1, 2, 20), unseen({ attacker_at: hex(35) }), lost(2)], without(2)).plan.answers![0]!.t).toBe(plan.answers![0]!.t);
});

it('brings the attacker down only after the blow that kills him', () => {
  const { plan, at, blow } = played([melee(1, 2, 100), lost(1)], without(1)), answer = plan.answers![0]!.t;
  for (let t = blow; t < blow + 1200; t += 5) {
    const a = at(t).get(1);
    if (t < answer + 60) expect(a!.clip, `${t - blow}`).toBe(STRIKE);
    else if (a) expect(a.clip).toBe(FALL);
    if (t === answer + 55) expect(a!.lean).toBeLessThan(-0.05);
  }
  expect(plan.deaths[0]!.t).toBe(answer + 60);
});

it('lets a defender who falls to the blow strike with it, and keeps the winner’s times', () => {
  const step = { type: 'UnitMoved', unit: 1, owner: 0, from: hex(33), to: hex(34) } as unknown as Event, after = scene([unit(1, 0, 34), unit(3, 0, 35)]);
  const { plan, at, blow } = played([melee(1, 2, 20, { on: 0 }), lost(2), step], after), calm = played([melee(1, 2, 0, { on: 0 }), lost(2), step], after);
  expect(plan.answers![0]!.t).toBe(blow);
  expect(plan.deaths).toEqual(calm.plan.deaths);
  for (let dt = -400; dt < 1800; dt += 5) {
    const now = at(blow + dt), was = calm.at(blow + dt), a = now.get(1)!, b = now.get(2);
    expect([a.clip, a.progress, a.facing], `${dt}`).toEqual([was.get(1)!.clip, was.get(1)!.progress, was.get(1)!.facing]);
    if (dt >= -345 && dt < 0) expect(b!.clip, `${dt}`).toBe(STRIKE);
    if (dt === -5) expect(b!.progress).toBeGreaterThan(0.34);
    if (dt >= 0 && b) expect(b.clip).toBe(FALL);
    if (dt === 100) expect(a.x).toBeLessThan(was.get(1)!.x - 4);
    if (dt > 620) expect(a.x).toBeCloseTo(was.get(1)!.x, 4);
  }
});

it('takes no more time for it, whoever falls', () => {
  // The times of each turn before there were answers.
  for (const [left, gone, total, words] of [[{}, [], 2050, []], [{ by: 0 }, [1], 2510, [710]], [{ on: 0 }, [2], 2510, [710]], [{ by: 0, on: 0 }, [1, 2], 2510, [710, 710]]] as const) {
    const { plan } = played([melee(1, 2, 20, left), ...gone.map(lost), melee(3, 2, 0)], without(...gone));
    expect(plan.answers).toHaveLength(1);
    expect([plan.total, plan.queue!.end, plan.queue!.beats.map(b => b.gap), plan.clashes.map(c => c.t), plan.deaths.map(lossLabelAt), [...plan.cueDelay.values()]])
      .toEqual([total, 1550, [1550], [650, 650], words, [650, 650]]);
  }
  // Even the last body is gone before the turn is over.
  const { plan } = played([melee(1, 2, 100), lost(1)], without(1));
  expect(plan.deaths[0]!.t + SOLID_FALL.gone).toBeLessThan(plan.total);
});

it('answers only hand to hand, only for harm done, and only where the attacker is seen', () => {
  const answers = (e: Event, pace?: Pace) => played([e, melee(3, 2, 0)], scene(), scene(), pace).plan.answers?.length ?? 0;
  expect(answers(melee(1, 2, 20))).toBe(1);
  expect(answers(melee(1, 2, 0))).toBe(0);
  expect(answers(melee(1, 2, 20, {}, { ranged: true }))).toBe(0);
  expect(answers(melee(1, 2, 20, {}, { air_strike: true }))).toBe(0);
  expect(answers(melee(1, 2, 20, {}, { defender: { kind: 'City', city: 5, owner: 1 } }))).toBe(0);
  expect(answers(melee(77, 2, 20, {}, { attacker_owner: 0, attacker_at: undefined }))).toBe(0);
  // The painted tokens of the 2D map keep their own way.
  expect(answers(melee(1, 2, 20), FLAT_PACE)).toBe(0);
});

it('makes an attack of his own that lands with the blow do for both, and pushes both who struck him as it lands', () => {
  const { plan, at, blow } = played([melee(1, 2, 20), melee(2, 3, 0), melee(3, 2, 20)]), seen: number[] = [];
  expect(plan.answers!.map(a => [a.attacker, a.defender, a.t - blow])).toEqual([[2, 1, 0], [2, 3, 0]]);
  let was = 0;
  for (let dt = -340; dt < 640; dt += 5) {
    const b = at(blow + dt).get(2)!;
    expect(b.clip, `${dt}`).toBe(STRIKE);
    expect(b.progress, `${dt}`).toBeGreaterThanOrEqual(was);
    was = b.progress;
  }
  const now = at(blow + 100);
  seen.push(now.get(1)!.lean, now.get(3)!.lean);
  expect(seen[0]).toBeLessThan(-0.1);
  expect(seen[1]).toBeGreaterThan(0.1);
});

it('strikes back sooner when he has to wind up for an attack of his own', () => {
  const step = (from: number, to: number) => ({ type: 'UnitMoved', unit: 2, owner: 1, from: hex(from), to: hex(to) }) as unknown as Event;
  // He is attacked, moves on, and attacks in the next round.
  const plan = buildCombatPlan([melee(1, 2, 20), step(34, 50), step(50, 51), melee(2, 3, 0)], scene(), scene([unit(1, 0, 33), unit(2, 1, 51), unit(3, 0, 35)]), { pace: SOLID_PACE })!;
  const own = plan.clashes.find(c => c.attacker === 2)!, answer = plan.answers![0]!;
  expect(answer.t).toBeGreaterThan(plan.clashes[0]!.t);
  expect(answer.t).toBeLessThan(plan.clashes[0]!.t + 200);
  expect(own.t - answer.t).toBe(350);
});

it('keeps the clip of the blow for whoever has no answer to it', () => {
  const { at, blow } = played([melee(1, 2, 0)]);
  expect([at(blow + 100).get(2)!.clip, at(blow + 700).get(2)!.clip]).toEqual([HIT, REST]);
});
