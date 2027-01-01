import { describe, expect, it } from 'vitest';
import { attackerUnit, type Event, type Hex, type PlayerView } from '../types';
import recorded from '../test/fixtures/recorded-fights.json';
import { buildCombatPlan, FLAT_PACE, fxUnits, hpAt, cueShownAt, replayPlan, skipQueue, SOLID_PACE, stepPos, world, type CombatPlan, type FxClash } from './combatFx';
import { battleCues } from './cues';
import type { RenderInput } from './render';
import { unitPoser } from './unitPoses';

// 32 turns with fights from full AI games (docs/sim-results/ai-quality/visible-assaults), each played once for every side that fought
// in it (20 of the 130 for the Barbarians), with all the turn's events in sight. One test below hides what a side could not see.
// `was` holds how long each view's playback and queue took before #4338, on the 3D and the 2D map. A row in `events` is a UnitMoved.
interface Turn { turn: number; seed: number; events: (Event | number[])[]; kinds: Record<string, string>; cities: unknown[]; players: { id: number }[]; was: Record<string, { solid: number[]; flat: number[] }> }
const HEX = world({ q: 1, r: 0 }).x - world({ q: 0, r: 0 }).x;
const eventsOf = (t: Turn) => t.events.map((e) => (Array.isArray(e) ? { type: 'UnitMoved', unit: e[0], owner: e[1], from: { q: e[2], r: e[3] }, to: { q: e[4], r: e[5] } } as Event : e));

function viewOf(t: Turn, events: Event[], me: number): PlayerView {
  const first = new Map<number, { owner: number; pos: Hex }>();
  const see = (id: number | null, owner: number, pos: Hex | null | undefined) => { if (id != null && pos && !first.has(id)) first.set(id, { owner, pos }); };
  for (const e of events) {
    if (e.type === 'UnitMoved') see(e.unit, e.owner, e.from);
    if (e.type === 'Battle') { see(attackerUnit(e.attacker), e.attacker_owner, e.attacker_at); if (e.defender.kind === 'Unit') see(e.defender.unit, e.defender.owner, e.at); }
  }
  return { me, team: me, turn: t.turn + 1, width: 90, height: 60, tiles: [], cities: t.cities, aircraft: [], barbarian_camps: [],
    players: t.players.map((p) => ({ ...p, team: p.id })), units: [...first].map(([id, u]) => ({ id, ...u, kind: t.kinds[id] ?? 'Spearman', hp: 100, military: true })) } as unknown as PlayerView;
}
const views = (recorded as unknown as Turn[]).flatMap((t) => { const events = eventsOf(t); return Object.entries(t.was).map(([me, was]) => ({ t, events, me: Number(me), was, view: viewOf(t, events, Number(me)) })); });

/** Whether the blow lands with the attacker on the hex he strikes from, or half-way in if he steps in, and his target on its own. Two who meet on the march fight over the hex between them. */
function beside(plan: CombatPlan, c: FxClash, events: Event[]): boolean {
  const off = (id: number | null, x: number, y: number) => {
    const steps = id == null ? undefined : plan.moves.get(id);
    if (!steps) return 0;
    const at = stepPos(steps, c.t);
    return Math.hypot(at.x - x, at.y - y) / HEX;
  };
  // Test the road against the step awarded this round, independently of its playback time.
  const share = c.lunge || c.vehicle === 'stay' ? 0 : 0.5;
  if (c.vehicle === 'advance' && (c.attacker == null || !plan.moves.get(c.attacker)?.length)) return false;
  return off(c.attacker, c.from.x + (c.to.x - c.from.x) * share, c.from.y + (c.to.y - c.from.y) * share) < 0.1 && (events.some((e) => e.type === 'Battle' && e.meeting && attackerUnit(e.attacker) === c.attacker && e.defender.kind === 'Unit' && e.defender.unit === c.defender) || off(c.defender, c.to.x, c.to.y) < 0.1);
}
const blow = (c: FxClash) => `${c.attacker}>${c.defender}`;

// Too little time without a longer turn: a neighbour strikes at once and his target leaves, or another attacker is still on his way.
const KNOWN = ['turn 291 for 0: 408>473', 'turn 291 for 0: 436>478', 'turn 291 for 0: 456>477', 'turn 291 for 0: 460>477', 'turn 291 for 0: 468>478', 'turn 293 for 0: 406>444', 'turn 293 for 5: 406>444'];
/** Turns whose last fight is followed by one who waited for its tile, and who walks on for up to half a second after the queue. */
const FOLLOWED = ['132 for 0', '284 for 2', '286 for 2'];
const OTHERS = { solid: 49, flat: 46 };

describe.each([['3D', SOLID_PACE, 'solid'], ['2D', FLAT_PACE, 'flat']] as const)('recorded fights on the %s map', (_name, pace, key) => {
  const plans = views.map((v) => ({ ...v, plan: buildCombatPlan(v.events, v.view, v.view, { queue: true, pace })! }));

  it('ends no queue of fights later than before, and no turn but three, which run on for up to half a second', () => {
    expect(plans).toHaveLength(130);
    for (const { t, me, was, plan } of plans) {
      const [total, end] = was[key];
      expect(plan.total, `turn ${t.turn} for ${me}`).toBeLessThanOrEqual(total! + (FOLLOWED.includes(`${t.turn} for ${me}`) ? 500 : 0.1));
      if (plan.queue) expect(plan.queue.end, `queue of turn ${t.turn} for ${me}`).toBeLessThanOrEqual(end! + 0.1);
    }
  });

  it('lands every blow of your own fights with both sides beside each other, also when skipped or replayed', () => {
    const early = new Set<string>(), seen = { blows: 0, lunges: 0, cities: 0, marched: 0, struckMarcher: 0 };
    for (const { t, me, events, plan } of plans) {
      const q = plan.queue;
      if (!q) continue;
      const own = new Set(q.beats.flatMap((b) => b.plan.clashes.map(blow)));
      const played = [plan, ...q.beats.map(replayPlan), ...[0, 200, 600, 1500, 3000].map((ms) => skipQueue(plan, Math.min(q.end, q.start + ms)))];
      for (const p of played) for (const c of p.clashes) if (own.has(blow(c)) && !beside(p, c, events)) early.add(`turn ${t.turn} for ${me}: ${blow(c)}`);
      for (const b of q.beats) for (const c of b.plan.clashes) {
        const came = (id: number | null) => id != null && !!b.plan.moves.get(id)?.some((s) => s.t1 < c.t);
        seen.blows++; seen.lunges += Number(c.lunge); seen.cities += Number(c.atCity); seen.marched += Number(came(c.attacker)); seen.struckMarcher += Number(came(c.defender));
      }
    }
    expect([...early].sort()).toEqual(KNOWN);
    // Every sort of blow is among them.
    for (const [sort, n] of Object.entries(seen)) expect(n, sort).toBeGreaterThan(4);
  });

  if (pace.solid) it('shows what a striker lost, number and bar, in the moment he is struck back', () => {
    let blows = 0, after = 0, earlier = 0;
    for (const { events, view, plan } of plans) {
      const cues = battleCues(events, view, '3d');
      for (const a of plan.answers ?? []) {
        const e = a.blow, id = a.defender!, cue = cues.find((c) => c.unit === id);
        if (e.type !== 'Battle' || e.attacker_hp_after <= 0 || !cue || cue.fallen) continue;
        const shown = cueShownAt(plan, cue.hex, cue.blow);
        blows++;
        if (cue.blow !== e) {
          // The number on the map is what an earlier event cost him.
          const cost = events.slice(0, events.indexOf(e)).flatMap((x) => x.type !== 'Battle' ? [] : x.defender.kind === 'Unit' && x.defender.unit === id ? [x.damage_to_defender] : attackerUnit(x.attacker) === id ? [x.damage_to_attacker] : []).find((n) => n > 0);
          expect(cue.text).toBe(`−${cost}`);
          expect(shown).toBeLessThan(a.t);
          earlier++; continue;
        }
        expect(cue.text).toBe(`−${e.damage_to_attacker}`);
        expect(shown).toBe(a.t);
        if (shown > plan.cueDelay.get(`${cue.hex.q},${cue.hex.r}`)!) after++;
        const [before, now] = [-0.1, 0.1].map((ms) => hpAt(plan, `u${id}`, shown + ms)!);
        expect(now).toBeLessThan(before!);
      }
    }
    // One who is struck by a unit that falls to his own blow is struck in that same moment.
    expect([blows, after, earlier]).toEqual([148, 39, 24]);
  });
  if (pace.solid) it('detects a late advance and checks when a vehicle actually drives in', () => {
    let advances = 0, drives = 0;
    for (const { events, view, plan } of plans) for (const c of plan.clashes) {
      if (c.vehicle !== 'advance') continue;
      const id = c.attacker!, steps = plan.moves.get(id)!, moves = new Map(plan.moves);
      moves.set(id, steps.map(s => ({ ...s, t0: s.t0 + plan.stepMs, t1: s.t1 + plan.stepMs })));
      expect(beside(plan, c, events)).toBe(true);
      expect(beside({ ...plan, moves }, c, events)).toBe(false);
      advances++;
      // For a single step, draw just the winner on clear ground, without offsets from a stack.
      if (steps.length !== 1 || steps[0]!.path.length !== 2) continue;
      const ground = { ...view, units: view.units.filter(u => u.id === id), cities: [],
        tiles: Array(view.width * view.height).fill({ visible: true, explored: true, terrain: 'Grassland' }) };
      for (const [dt, at] of [[0, c.from], [730, c.from], [1438, c.to]] as const) {
        const t = c.t + dt, fx = fxUnits(plan, t), poser = unitPoser();
        const input = { view: ground, cam: { zoom: 1.25 }, fx: { plan, t }, unitPos: fx.pos, unitShift: fx.shift } as unknown as RenderInput;
        poser.cast(input);
        const pos = poser.pose(input, 0).places.get(id)!;
        expect(Math.hypot(pos.x - at.x, pos.y - at.y)).toBeLessThan(1);
      }
      drives++;
    }
    expect([advances, drives]).toEqual([29, 19]);
  });

  it('marches quicker only in your own fights that someone marches to, at 433 ms a hex on the 3D map', () => {
    let quicker = 0;
    for (const { t, me, plan } of plans) {
      // 3D: 500 ms a hex, and 400 for a long march. 2D is never slower than its 280, nor quicker for a fight's sake.
      const usual = (p: CombatPlan) => (pace.solid ? p.stepMs === 400 || p.stepMs === 500 : p.stepMs <= 280);
      expect(usual(plan.queue?.background ?? plan), `turn ${t.turn} for ${me}`).toBe(true);
      for (const { plan: p } of plan.queue?.beats ?? []) {
        if (usual(p)) continue;
        quicker++;
        expect(p.stepMs).toBe(433);
        expect(p.clashes.some((c) => [c.attacker, c.defender].some((id) => id != null && p.moves.get(id)?.some((s) => s.t1 < c.t))), `turn ${t.turn} for ${me}`).toBe(true);
      }
    }
    expect(quicker).toBe(pace.solid ? 43 : 0);
  });

  it('keeps the old times for the fights between other empires that would take longer', () => {
    let early = 0, all = 0;
    for (const { events, plan } of plans) { const p = plan.queue?.background ?? plan; all += p.clashes.length; early += p.clashes.filter((c) => !beside(p, c, events)).length; }
    expect(all).toBe(158);
    expect(early).toBe(OTHERS[key]);
  });

  it('shows nobody anywhere but on the hexes you saw him cross, in that order', () => {
    for (const { t, me, events, plan } of plans) {
      const roads = new Map<number, Hex[]>();
      for (const e of events) if (e.type === 'UnitMoved' && e.from && e.to) { const road = roads.get(e.unit) ?? []; road.push(e.from, e.to); roads.set(e.unit, road); }
      expect([...plan.moves.keys()].sort()).toEqual([...roads.keys()].sort());
      for (const [id, steps] of plan.moves) {
        const drawn = steps.flatMap((s) => s.path.slice(1).flatMap((p, i) => [s.path[i]!, p]));
        expect(drawn, `turn ${t.turn} for ${me}, unit ${id}`).toEqual(roads.get(id)!.map(world));
      }
    }
  });

  const skips = (plan: CombatPlan) => (plan.queue ? [0, 120, 400, 900, plan.queue.start - 1, plan.queue.start, plan.queue.start + 500].filter((ms) => ms >= 0).map((ms) => [`skipped at ${Math.round(ms)}`, skipQueue(plan, ms)] as const) : []);

  it('has nobody begin a march or fight before the march he is on is over, also when skipped', () => {
    const early = new Set<string>();
    let after = 0;
    for (const { t, me, plan } of plans) for (const [how, p] of [['whole', plan] as const, ...skips(plan)]) for (const [id, steps] of p.moves) steps.forEach((s, i) => {
      const next = steps[i + 1];
      if (!next) return;
      after++;
      if (next.t0 < s.t1 - 1e-6) early.add(`turn ${t.turn} for ${me}, ${how}: ${id}`);
    });
    expect([...early]).toEqual([]);
    expect(after).toBeGreaterThan(100);
  });

  it('never has one unit on a tile, or walking onto it, while a rival stands there', () => {
    const shared = new Set<string>();
    for (const { t, me, view, plan } of plans) for (const [how, p] of [['whole', plan] as const, ...skips(plan)]) {
      const fell = new Map(p.deaths.map((d) => [d.unit.id, d.t])), met = new Set(p.clashes.map((c) => [c.attacker, c.defender].sort().join()));
      for (let ms = 0; ms < p.total; ms += 40) {
        const at = view.units.filter((u) => ms <= (fell.get(u.id) ?? Infinity)).map((u) => { const steps = p.moves.get(u.id); return { u, stands: !steps?.some((s) => ms > s.t0 && ms < s.t1), ...(steps ? stepPos(steps, ms) : world(u.pos)) }; });
        for (const a of at) if (a.stands) for (const b of at) {
          if (b.u.owner === a.u.owner || Math.hypot(a.x - b.x, a.y - b.y) > 0.4 * HEX || met.has([a.u.id, b.u.id].sort().join())) continue;
          shared.add(`turn ${t.turn} for ${me}, ${how}: ${b.u.id} on ${a.u.id}`);
        }
      }
    }
    expect([...shared]).toEqual([]);
  });

  it('draws nothing of a march out of sight', () => {
    let hidden = 0;
    for (const { t, me, events, view } of views) {
      // What a report leaves out: a rival's step, unless both its ends are within three hexes of where one of your units began.
      const own = view.units.filter((u) => u.owner === me).map((u) => u.pos), far = (a: Hex, b: Hex) => Math.max(Math.abs(a.q - b.q), Math.abs(a.r - b.r), Math.abs(a.q + a.r - b.q - b.r));
      const seen = events.filter((e) => e.type !== 'UnitMoved' || e.owner === me || !!e.from && !!e.to && [e.from, e.to].every((h) => own.some((o) => far(o, h) <= 3)));
      hidden += events.length - seen.length;
      const plan = buildCombatPlan(seen, view, view, { queue: true, pace })!;
      const steps = new Map<number, string[]>(), name = (a: { x: number; y: number }, b: { x: number; y: number }) => `${a.x},${a.y} ${b.x},${b.y}`;
      for (const e of seen) if (e.type === 'UnitMoved') steps.set(e.unit, [...steps.get(e.unit) ?? [], name(world(e.from!), world(e.to!))]);
      expect([...plan.moves.keys()].sort()).toEqual([...steps.keys()].sort());
      for (const [id, drawn] of plan.moves) expect(drawn.flatMap((s) => s.path.slice(1).map((p, i) => name(s.path[i]!, p))), `turn ${t.turn} for ${me}, unit ${id}`).toEqual(steps.get(id));
    }
    expect(hidden).toBeGreaterThan(1000);
  });

  it('lands a shot on a unit or a hex before anyone marches or strikes there', () => {
    const near = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot(a.x - b.x, a.y - b.y) < 1;
    for (const { t, me, plan } of plans) for (const p of plan.queue ? [plan.queue.background, ...plan.queue.beats.map((b) => b.plan)] : [plan]) for (const s of p.shots) {
      const lands = s.launch + s.flight - 1e-6, his = (id: number | null) => id != null && (id === s.shooter || id === s.target);
      for (const [id, steps] of p.moves) for (const step of steps) if (his(id) || step.path.some((x) => near(x, s.to))) expect(step.t0, `turn ${t.turn} for ${me}, unit ${id}`).toBeGreaterThanOrEqual(lands);
      for (const c of p.clashes) if (his(c.attacker) || his(c.defender) || near(c.to, s.to)) expect(c.t, `turn ${t.turn} for ${me}, ${blow(c)}`).toBeGreaterThanOrEqual(lands);
    }
  });

  it('lands nothing in a fight before the camera is there', () => {
    for (const { plan } of plans) for (const b of plan.queue?.beats ?? []) {
      expect(b.lead + b.early).toBe(400);
      for (const at of [...b.plan.shots.map((s) => s.launch + s.flight), ...b.plan.clashes.map((c) => c.t)]) expect(b.lead + at).toBeGreaterThanOrEqual(400 - 1e-6);
    }
  });
});
