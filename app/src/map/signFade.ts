// On the 3D map a city's sign stays over its town (#3957), so it lies over whoever fights behind it. It nearly clears for
// that unit's own part of the turn's fights and comes back after (#4463). Its health bar stays: `render.ts` keeps it readable.
import { fallTimes, type CombatPlan } from './combatFx';

/** How far a sign fades over a unit that is fighting behind it. */
export const BANNER_FIGHT_ALPHA = 0.08;
/** The sign is clear this long before a blow or a shot (ms), as the arm goes back, and stays so this long after it lands. */
const BEFORE_MS = 450, AFTER_MS = 300;
const OUT_MS = 300, BACK_MS = 400;

type Span = { from: number; to: number };
const known = new WeakMap<CombatPlan, Map<number, Span[]>>();

/** When each unit fights: once in the fights that play together, and once in each fight of the queue it is part of. */
function spansOf(plan: CombatPlan): Map<number, Span[]> {
  const old = known.get(plan);
  if (old) return old;
  const all = new Map<number, Span[]>(), { queue } = plan;
  const parts = queue ? [{ p: queue.background, dt: 0 }, ...queue.beats.map((b) => ({ p: b.plan, dt: b.start + b.lead }))] : [{ p: plan, dt: 0 }];
  for (const { p, dt } of parts) {
    const own = new Map<number, Span>();
    const add = (id: number | null, from: number, to: number) => {
      if (id === null) return;
      const s = own.get(id);
      own.set(id, { from: Math.min(s?.from ?? Infinity, from + dt), to: Math.max(s?.to ?? -Infinity, to + dt) });
    };
    for (const s of p.shots) for (const id of [s.shooter, s.target]) add(id, s.launch - BEFORE_MS, s.launch + s.flight + AFTER_MS);
    for (const c of [...p.clashes, ...p.answers ?? []]) for (const id of [c.attacker, c.defender]) add(id, c.t - BEFORE_MS, c.t + AFTER_MS);
    // The fallen are in sight until they are gone.
    for (const d of p.deaths) add(d.unit.id, d.t, d.t + fallTimes(p).gone);
    for (const [id, s] of own) all.set(id, [...all.get(id) ?? [], s]);
  }
  known.set(plan, all);
  return all;
}

const smooth = (k: number) => { const c = Math.max(0, Math.min(1, k)); return c * c * (3 - 2 * c); };

/** Whether this unit fights in these fights. */
export const fightsIn = (plan: CombatPlan, unit: number): boolean => spansOf(plan).has(unit);

/** How far a sign over this unit has cleared for its fight at `t`: 0 not at all, 1 fully. */
export const fightShare = (plan: CombatPlan, unit: number, t: number): number =>
  Math.max(0, ...(spansOf(plan).get(unit) ?? []).map(({ from, to }) => smooth(Math.min((t - from + OUT_MS) / OUT_MS, (to + BACK_MS - t) / BACK_MS))));
