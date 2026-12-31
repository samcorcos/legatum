import { expect, it } from 'vitest';
import { hexAt } from '../hex';
import type { Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan, fxUnits, SOLID_PACE, world, type CombatPlan } from './combatFx';
import { POSE_WIDTH } from './poseWidth';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';
import { watches } from './watch';

type Kind = 'Spearman' | 'Tank';
const hex = (i: number) => hexAt(i, 16);
const way = (from: number, to: number) => { const a = world(hex(from)), b = world(hex(to)); return Math.atan2(a.x - b.x, b.y - a.y); };
const unit = (id: number, owner: number, tile: number, kind: Kind) => ({ id, kind, owner, pos: hex(tile), hp: 100, military: true }) as unknown as UnitView;
const view = (units: UnitView[]) => ({ width: 16, height: 9, me: 0, team: 0, turn: 4, finished: false, tiles: Array.from({ length: 144 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
  players: [{ id: 0, team: 0, faction: 'Rome', era: 2 }, { id: 1, team: 1, faction: 'Mongols', era: 2 }],
  diplomacy: { met: [0, 1], relations: [{ a: 0, b: 1, state: 'War', guarantee_until: 0 }] }, cities: [], aircraft: [], barbarian_camps: [], units }) as unknown as PlayerView;
const MARK: Record<number, number> = { 1: way(70, 71), 2: way(71, 70) };

/** 1 attacks 2, its neighbour and enemy, and is hurt. The frame before the turn, the replay and two seconds after it, for one unit. */
function film(kind: Kind, id: number, falls?: number, more: UnitView[] = []) {
  const all = [unit(1, 0, 70, kind), unit(2, 1, 71, kind)], before = view([...all, ...more]), after = view([...all.filter(u => u.id !== falls), ...more]);
  const battle = { type: 'Battle', attacker: 1, attacker_owner: 0, defender: { kind: 'Unit', unit: 2, owner: 1, unit_kind: kind }, at: hex(71), attacker_at: hex(70), damage_to_attacker: 30, damage_to_defender: 30,
    attacker_hp_after: falls === 1 ? 0 : 70, defender_hp_after: falls === 2 ? 0 : 70, ranged: false, meeting: false };
  const events = [battle, ...falls ? [{ type: 'UnitDestroyed', unit: falls, owner: falls - 1, unit_kind: kind, at: hex(69 + falls) }] : []] as unknown as Event[];
  const plan: CombatPlan = buildCombatPlan(events, before, after, { pace: SOLID_PACE, queue: true })!, poser = unitPoser(), seen: { t: number; off: number; turned: number }[] = [];
  let clock = 0, ids: number[] = [];
  const show = (v: PlayerView, at: number, t?: number) => {
    const fx = t === undefined ? undefined : fxUnits(plan, t);
    const input = { view: v, cam: { zoom: 2 }, fx: t === undefined ? null : { plan, t }, ended: fx || v === before ? null : plan, unitPos: fx?.pos ?? new Map(), unitShift: fx?.shift, ghosts: fx?.ghosts } as unknown as RenderInput;
    ids = poser.cast(input)?.map(m => m.id) ?? ids;
    const { rows } = poser.pose(input, clock += 10);
    for (let i = 0; i < rows.length; i += POSE_WIDTH) if (ids[rows[i]!] === id) {
      const d = rows[i + 4]! - MARK[id]!;
      seen.push({ t: at, off: Math.abs(Math.atan2(Math.sin(d), Math.cos(d))), turned: rows[i + 5]! });
    }
  };
  show(before, -1);
  for (let t = 0; t < plan.total; t += 10) show(after, t, t);
  for (let i = 1; i <= 200; i++) show(after, plan.total + i * 10);
  return { seen, plan, after, blow: plan.clashes[0]!.t, answer: plan.answers![0]!.t };
}
/** Off its enemy, or turned back toward its pack's own direction (`turned` below 1). */
const astray = (seen: { t: number; off: number; turned: number }[]) => seen.filter(f => f.off > 0.02 || f.turned < 1);

for (const kind of ['Spearman', 'Tank'] as const) {
  for (const id of [1, 2]) it(`keeps ${kind} ${id} on its enemy before the blow, until the answer, and after the replay`, () => {
    const { seen, plan, blow, answer } = film(kind, id);
    expect(answer - blow).toBe(200);
    for (const [from, to] of [[-1, blow], [blow, answer], [answer, plan.total], [plan.total, Infinity]] as const) {
      const part = seen.filter(f => f.t >= from && f.t < to);
      expect(part.length).toBeGreaterThan(10);
      expect(astray(part)).toEqual([]);
    }
  });

  for (const [id, falls] of [[1, 2], [2, 1]] as const) {
    it(`keeps ${kind} ${id} facing that way when the other falls and more enemies stand behind`, () => {
      const { seen } = film(kind, id, falls, [unit(3, falls - 1, id === 1 ? 73 : 68, kind)]);
      expect(astray(seen)).toEqual([]);
    });

    it(`keeps ${kind} ${id} facing where the other fell until its own part is over, then turns it back once if no enemy is left`, () => {
      const { seen, after, answer } = film(kind, id, falls);
      expect(watches(after).size).toBe(0);
      const first = astray(seen)[0]!;
      expect(first.t).toBeGreaterThan(answer);
      seen.forEach((f, i) => { if (i) expect(f.turned).toBeLessThanOrEqual(seen[i - 1]!.turned + 1e-6); });
      expect(seen.at(-1)!.turned).toBe(0);
    });
  }
}
