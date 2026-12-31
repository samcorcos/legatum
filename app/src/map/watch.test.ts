import { describe, expect, it } from 'vitest';
import { BARBARIAN } from '../barbarians';
import { hexAt } from '../hex';
import type { CityView, PlayerView, UnitView } from '../types';
import { SOLID_PACE, world, type CombatPlan } from './combatFx';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';
import { watches } from './watch';

const hex = (i: number) => hexAt(i, 16);
const unit = (id: number, owner: number, tile: number, more: Partial<UnitView> = {}) =>
  ({ id, kind: 'Spearman', owner, pos: hex(tile), hp: 100, military: true, ...more }) as unknown as UnitView;
const war = (a: number, b: number) => ({ a, b, state: 'War', guarantee_until: 0 });
function view(units: UnitView[], more: object = {}): PlayerView {
  return {
    width: 16, height: 9, me: 0, team: 0, turn: 4, finished: false,
    tiles: Array.from({ length: 144 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
    players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Mongols', era: 2 }, { id: 2, team: 2, faction: 'Celts', era: 2 }],
    diplomacy: { met: [0, 1, 2], relations: [war(0, 1)] }, cities: [], barbarian_camps: [], units, ...more,
  } as unknown as PlayerView;
}
const way = (from: number, to: number) => { const a = world(hex(from)), b = world(hex(to)); return Math.atan2(a.x - b.x, b.y - a.y); };
const of = (v: PlayerView, id = 1) => watches(v).get(id);

it('turns two enemies beside each other face to face', () => {
  const v = view([unit(1, 0, 70), unit(2, 1, 71)]);
  expect(of(v)).toBeCloseTo(way(70, 71));
  expect(of(v, 2)).toBeCloseTo(way(71, 70));
});

it('leaves a unit at Peace as its pack has it', () => {
  const v = view([unit(1, 0, 70), unit(2, 2, 71)]);
  expect(watches(v).size).toBe(0);
});

it('looks at the nearest enemy, a soldier before a Settler, and the middle one of three', () => {
  expect(of(view([unit(1, 0, 70), unit(2, 1, 73), unit(3, 1, 68)]))).toBeCloseTo(way(70, 68));
  expect(of(view([unit(1, 0, 70), unit(2, 1, 71, { military: false }), unit(3, 1, 69)]))).toBeCloseTo(way(70, 69));
  // 70 is on an even row: 54 is to its north-east, 71 to its east, 86 to its south-east.
  expect(of(view([unit(1, 0, 70), unit(2, 1, 54), unit(3, 1, 86), unit(4, 1, 71)]))).toBeCloseTo(way(70, 71));
});

it('faces an enemy city, and the front from up to eight tiles', () => {
  const city = (tile: number) => ({ cities: [{ id: 1, owner: 1, pos: hex(tile) } as CityView] });
  expect(of(view([unit(1, 0, 65)], city(73)))).toBeCloseTo(way(65, 73));
  expect(of(view([unit(1, 0, 65)], city(74)))).toBeUndefined();
});

it('looks along its march unless an enemy is near', () => {
  const march = { path: [hex(54)], goto: hex(38) };
  expect(of(view([unit(1, 0, 70, march), unit(2, 1, 76)]))).toBeCloseTo(way(70, 54));
  expect(of(view([unit(1, 0, 70, march), unit(2, 1, 73)]))).toBeCloseTo(way(70, 73));
  const settler = { ...march, military: false };
  expect(of(view([unit(1, 0, 70, settler), unit(2, 1, 71)]))).toBeCloseTo(way(70, 54));
});

it('has barbarians and everyone but the Celts watch each other', () => {
  expect(of(view([unit(1, 0, 70), unit(2, BARBARIAN, 71)]))).toBeCloseTo(way(70, 71));
  expect(watches(view([unit(1, 2, 70), unit(2, BARBARIAN, 71)])).size).toBe(0);
});

it('does not give away a war with an empire this seat has not met', () => {
  const units = () => [unit(1, 1, 70), unit(2, 2, 71)];
  const relations = [war(1, 2)];
  expect(of(view(units(), { diplomacy: { met: [0, 1, 2], relations } }))).toBeCloseTo(way(70, 71));
  expect(watches(view(units(), { diplomacy: { met: [0, 1], relations } })).size).toBe(0);
});

for (const kind of ['Spearman', 'Tank']) it(`stands a ${kind} toward its enemy at once, turns it smoothly to the next, and then rests`, () => {
  const poser = unitPoser();
  let clock = 0;
  const show = (v: PlayerView, reducedMotion = false) => {
    const input = { view: v, cam: { zoom: 2 }, unitPos: new Map(), reducedMotion } as unknown as RenderInput;
    poser.cast(input);
    const { rows, settling } = poser.pose(input, clock += 16);
    return { facing: rows[4]!, turned: rows[5]!, settling };
  };
  const east = view([unit(1, 0, 70, { kind } as Partial<UnitView>), unit(2, 1, 71)]);
  const west = view([unit(1, 0, 70, { kind } as Partial<UnitView>), unit(2, 1, 69)]);
  const peace = view([unit(1, 0, 70, { kind } as Partial<UnitView>)]);
  const first = show(east);
  expect(first.facing).toBeCloseTo(way(70, 71));
  expect(first.turned).toBe(1);
  for (let i = 0; i < 100; i++) show(east);
  expect(show(east).settling).toBe(false);
  let last = show(east).facing, frames = 0;
  for (let on = true; on && frames < 200; frames++) {
    const { facing, settling, turned } = show(west);
    expect(Math.abs(Math.sin((facing - last) / 2))).toBeLessThan(0.2);
    expect(turned).toBe(1);
    last = facing; on = settling;
  }
  expect(frames).toBeLessThan(80);
  expect(Math.cos(last - way(70, 69))).toBeCloseTo(1, 4);
  for (let i = 0; i < 100; i++) show(peace);
  expect(show(peace)).toMatchObject({ turned: 0, settling: false });
  expect(Math.cos(show(east, true).facing - way(70, 71))).toBeCloseTo(1, 4);
});

it('does not give away who an unmet empire is by how it treats barbarians', () => {
  const units = [unit(1, 1, 70), unit(2, 2, 74), unit(3, BARBARIAN, 72)];
  const seen = watches(view(units, { diplomacy: { met: [0], relations: [] } }));
  expect(seen.size).toBe(0);
  // Once the game is over every empire is named.
  expect(of(view(units, { finished: true, diplomacy: { met: [0], relations: [] } }))).toBeCloseTo(way(70, 72));
});

it('has the Celts fight barbarians where that rule is off', () => {
  expect(of(view([unit(1, 2, 70), unit(2, BARBARIAN, 71)], { rule_experiments: { faction_rules_off: ['celts_barbarian_peace'] } }))).toBeCloseTo(way(70, 71));
});

it('knows every War in a save from before treaties, and leaves allies and teammates be', () => {
  const units = [unit(1, 1, 70), unit(2, 2, 71)];
  for (const diplomacy of [undefined, { legacy: true, met: [], relations: [] }]) expect(of(view(units, { diplomacy }))).toBeCloseTo(way(70, 71));
  expect(watches(view(units, { diplomacy: { met: [0, 1, 2], relations: [{ ...war(1, 2), state: 'Alliance' }] } })).size).toBe(0);
  const team = [{ id: 0, team: 0, faction: 'Rome' }, { id: 1, team: 0, faction: 'Mongols' }, { id: 2, team: 2, faction: 'Celts' }];
  expect(watches(view([unit(1, 0, 70), unit(2, 1, 71)], { players: team })).size).toBe(0);
  expect(of(view(units, { players: team, diplomacy: { met: [0, 2], relations: [war(0, 2)] } }))).toBeCloseTo(way(70, 71));
});

it('leaves aircraft to their own drawing, and does not turn anyone toward the hex it stands on', () => {
  expect(of(view([unit(1, 0, 70, { kind: 'Fighter' } as Partial<UnitView>), unit(2, 1, 71)]))).toBeUndefined();
  expect(of(view([unit(1, 0, 70, { goto: hex(70) } as Partial<UnitView>)]))).toBeUndefined();
});

describe('while a turn plays', () => {
  const plan = (more: Partial<CombatPlan>) => ({ seat: 0, turn: 4, volley: 0, stepMs: SOLID_PACE.step, solid: true, total: 5000, shots: [], clashes: [], deaths: [], ghosts: new Map(),
    captures: [], loots: [], intercepts: [], wallBars: new Map(), breaches: [], moves: new Map(), cueDelay: new Map(), hp: new Map(), ...more }) as unknown as CombatPlan;
  /** One quiet frame of the turn before, the whole replay, and two seconds after it: how far each unit stood off `mark`, frame by frame. */
  function film(before: PlayerView, after: PlayerView, p: CombatPlan, id: number, mark: number) {
    const poser = unitPoser(), off: { t: number; by: number; turned: number }[] = [];
    let clock = 0, ids: number[] = [];
    const show = (v: PlayerView, t?: number) => {
      const input = { view: v, cam: { zoom: 2 }, unitPos: new Map(), fx: t === undefined ? null : { plan: p, t }, ended: t === undefined && v === after ? p : null } as unknown as RenderInput;
      ids = poser.cast(input)?.map(m => m.id) ?? ids;
      const { rows } = poser.pose(input, clock += 16);
      for (let i = 0; i < rows.length; i += POSE_WIDTH) if (ids[rows[i]!] === id)
        off.push({ t: t ?? (v === before ? -1 : 9999), by: Math.abs(Math.atan2(Math.sin(rows[i + 4]! - mark), Math.cos(rows[i + 4]! - mark))), turned: rows[i + 5]! });
    };
    show(before);
    for (let t = 0; t < p.total; t += 16) show(after, t);
    for (let i = 0; i < 125; i++) show(after);
    return off;
  }
  const clash = { attacker: 1, defender: 2, from: world(hex(70)), to: world(hex(71)), t: 1500, lunge: true, mounted: false, guns: false, atCity: false, hit: true, seed: 1 };

  for (const kind of ['Spearman', 'Tank'] as const) it(`keeps two ${kind}s face to face before, during and after their fight`, () => {
    const v = () => view([unit(1, 0, 70, { kind }), unit(2, 1, 71, { kind })]);
    const p = plan({ clashes: [clash] as unknown as CombatPlan['clashes'] });
    for (const [id, mark] of [[1, way(70, 71)], [2, way(71, 70)]] as const) for (const frame of film(v(), v(), p, id, mark)) {
      expect(frame.by).toBeLessThan(0.02);
      expect(frame.turned).toBe(1);
    }
  });

  it('holds its eye on an enemy who leaves until the turn has played, then turns to the next', () => {
    const before = view([unit(1, 0, 70), unit(2, 1, 71), unit(3, 1, 67)]), after = view([unit(1, 0, 70), unit(2, 1, 75), unit(3, 1, 67)]);
    const p = plan({ moves: new Map([[2, [{ path: [71, 72, 73, 74, 75].map(i => world(hex(i))), from: world(hex(71)), to: world(hex(75)), t0: 0, t1: 3000 }]]]) as unknown as CombatPlan['moves'] });
    const seen = film(before, after, p, 1, way(70, 71));
    for (const f of seen.filter(f => f.t < 9999)) expect(f.by).toBeLessThan(0.02);
    expect(seen.at(-1)!.by).toBeCloseTo(Math.PI, 3);
  });

  it('turns once as it stops from its march to the enemy it has reached', () => {
    const before = view([unit(1, 0, 86), unit(2, 1, 71)]), after = view([unit(1, 0, 70), unit(2, 1, 71)]);
    const p = plan({ moves: new Map([[1, [{ path: [86, 70].map(i => world(hex(i))), from: world(hex(86)), to: world(hex(70)), t0: 0, t1: 600 }]]]) as unknown as CombatPlan['moves'] });
    const stopped = film(before, after, p, 1, way(70, 71)).filter(f => f.t > 616);
    stopped.forEach((f, i) => { if (i) expect(f.by).toBeLessThanOrEqual(stopped[i - 1]!.by + 1e-6); });
    expect(stopped.at(-1)!.by).toBeLessThan(1e-3);
    expect(stopped.at(-1)!.turned).toBe(1);
  });

  for (const kind of ['Spearman', 'Tank'] as const) for (const met of [true, false]) it(`keeps a ${kind} ${met ? 'at War' : 'new to the War'} the way it marched until its fight`, () => {
    // It comes from the south-west to stand beside an enemy in the east, who strikes it well after it has stopped.
    const enemy = unit(2, 1, 71, { kind }), before = view([unit(1, 0, 69, { kind }), enemy], met ? {} : { diplomacy: { met: [0, 1, 2], relations: [] } });
    const after = view([unit(1, 0, 70, { kind }), enemy]);
    const p = plan({
      moves: new Map([[1, [{ path: [69, 70].map(i => world(hex(i))), from: world(hex(69)), to: world(hex(70)), t0: 0, t1: 600 }]]]) as unknown as CombatPlan['moves'],
      clashes: [{ ...clash, attacker: 2, defender: 1, from: world(hex(71)), to: world(hex(70)), t: 3000 }] as unknown as CombatPlan['clashes'],
    });
    for (const f of film(before, after, p, 1, way(70, 71)).filter(f => f.t > 600)) {
      expect(f.by).toBeLessThan(0.02);
      expect(f.turned).toBe(1);
    }
  });

  for (const kind of ['Spearman', 'Tank'] as const) it(`never turns a ${kind} about between a march and a later one`, () => {
    // North-east, a long rest, then east. The enemy it ends up watching is in the west.
    const before = view([unit(1, 0, 86, { kind }), unit(2, 1, 89)]), after = view([unit(1, 0, 71, { kind }), unit(2, 1, 69)]);
    const leg = (a: number, b: number, t0: number) => ({ path: [a, b].map(i => world(hex(i))), from: world(hex(a)), to: world(hex(b)), t0, t1: t0 + 600 });
    const p = plan({ moves: new Map([[1, [leg(86, 70, 0), leg(70, 71, 3000)]]]) as unknown as CombatPlan['moves'] });
    const seen = film(before, after, p, 1, way(86, 70)), rest = seen.filter(f => f.t > 616 && f.t < 2990);
    for (const f of rest) { expect(Math.abs(f.by - rest[0]!.by)).toBeLessThan(0.02); expect(f.by).toBeLessThan(0.2); }
    const last = film(before, after, p, 1, way(71, 69)).at(-1)!;
    expect(last.by).toBeLessThan(1e-3);
  });
});
