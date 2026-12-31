// Parity of the Rust combat timeline (`crates/client/src/combat_fx`, which the Rust map plays) with the web's own
// (`map/combatFx.ts`, `map/cues.ts`): the same plan, and the same positions, falls, health bars, aircraft and damage
// cues at every moment, on hand-built turns that cover each kind of event and on real turns of the fixture saves.
import { currentGame } from './test/currentSave.mjs';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { WasmClient } from './wasmClient';
import { beatAt, buildCombatPlan, cueLeave, fxUnits, hpAt, interceptImpacts, interceptPoses, skipQueue, type CombatPlan } from './map/combatFx';
import { battleCues, cuesAt } from './map/cues';
import { crossingsOf } from './map/edgeOfSight';
import type { Event, Hex, PlayerView } from './types';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
type GameStatics = { client_call(view: string, request: string): string };
let Game: GameStatics;
let client: WasmClient;
const savesDir = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);

/** The web's plan and frames in the shape `combat_fx` answers (crates/wasm/src/client.rs). */
function web(events: Event[], before: PlayerView | null, after: PlayerView, queue: boolean, skipAt: number | null, times: number[]) {
  const cues = battleCues(events, after);
  let plan = buildCombatPlan(events, before, after, { queue });
  const cueOut = (list: typeof cues) => list.map((c) => ({ ...c, air: !!c.air }));
  if (!plan) return { plan: null, cues: cueOut(cues) };
  if (skipAt != null) plan = skipQueue(plan, skipAt);
  const p: CombatPlan = plan;
  const fallen = (u: { id: number; owner: number; kind: string; pos: Hex; military: boolean }) => ({ id: u.id, owner: u.owner, kind: u.kind, pos: u.pos, military: u.military });
  return {
    cues: cueOut(cues),
    plan: {
      volley: p.volley, stepMs: p.stepMs, total: p.total,
      // Only the web's 3D map asks whose aircraft it is, and whom it strikes, and only the web draws no shot whose shooter is out of sight.
      shots: p.shots.map(({ atCity, craft, owner: _o, struck: _s, unseen: _u, ...s }) => ({ ...s, at_city: atCity, craft: craft ?? null })),
      clashes: p.clashes.map((c) => ({ attacker: c.attacker, defender: c.defender, from: c.from, to: c.to, t: c.t, lunge: c.lunge, mounted: c.mounted, guns: c.guns, rifles: c.rifles, armour: c.armour, at_city: c.atCity, hit: c.hit, seed: c.seed, step_ms: c.stepMs ?? p.stepMs })),
      deaths: p.deaths.map((d) => ({ ...d, unit: fallen(d.unit) })),
      captures: p.captures.map(({ orderedRaze, ...c }) => ({ ...c, ordered_raze: orderedRaze })),
      loots: p.loots,
      intercepts: p.intercepts.map((x) => ({ striker: x.striker, fighter: x.fighter, striker_from: x.strikerFrom, base: x.base, meet: x.meet, meet_hex: x.meetHex, t0: x.t0, t_meet: x.tMeet, t_out: x.tOut,
        striker_hit: x.strikerHit, fighter_hit: x.fighterHit, dogfight: x.dogfight, striker_down: x.strikerDown, fighter_down: x.fighterDown, striker_mine: x.strikerMine, fighter_mine: x.fighterMine, seed: x.seed })),
      impacts: p.intercepts.map((x) => interceptImpacts(x).map((i) => [i.at, i.t])),
      breaches: p.breaches,
      wallMax: Object.fromEntries([...p.wallBars].map(([id, w]) => [id, w.max])),
      cueDelay: Object.fromEntries(p.cueDelay),
      queue: p.queue ? { start: p.queue.start, end: p.queue.end, beats: p.queue.beats.map((b) => ({ start: b.start, gap: b.gap, at: b.at, loss: b.loss })) } : null,
    },
    frames: times.map((t) => {
      const u = fxUnits(p, t);
      const beat = p.queue && !p.queue.skipped ? beatAt(p.queue, t) : -1;
      return {
        pos: Object.fromEntries(u.pos), shift: Object.fromEntries(u.shift), ghosts: u.ghosts.map((g) => ({ ...g, unit: fallen(g.unit) })),
        hp: Object.fromEntries([...p.hp.keys()].map((k) => [k, hpAt(p, k, t)])),
        poses: p.intercepts.map((x) => { const s = interceptPoses(x, t); return [s.striker, s.fighter]; }),
        cues: cueOut(cuesAt(cues, t, false, (h) => p.cueDelay.get(`${h.q},${h.r}`) ?? 0, (h) => cueLeave(p, h))),
        beat: beat < 0 ? null : beat,
      };
    }),
  };
}

/** Equal but for the last digits of a float (sines and roots may round differently). */
function same(rust: unknown, ts: unknown, at: string): void {
  if (typeof ts === 'number' && typeof rust === 'number') {
    if (Math.abs(rust - ts) > 1e-6 * Math.max(1, Math.abs(ts))) throw new Error(`${at}: Rust ${rust}, TypeScript ${ts}`);
  } else if (Array.isArray(ts) && Array.isArray(rust)) {
    if (ts.length !== rust.length) throw new Error(`${at}: Rust has ${rust.length}, TypeScript ${ts.length}`);
    ts.forEach((x, i) => same(rust[i], x, `${at}[${i}]`));
  } else if (ts && rust && typeof ts === 'object' && typeof rust === 'object') {
    const a = ts as Record<string, unknown>, b = rust as Record<string, unknown>;
    expect(Object.keys(b).sort(), at).toEqual(Object.keys(a).sort());
    for (const k of Object.keys(a)) same(b[k], a[k], `${at}.${k}`);
  } else expect(rust, at).toEqual(ts);
}

/** Compare one turn: all at once, queued, and skipped part way. Returns whether anything was fought. */
function compare(label: string, events: Event[], before: PlayerView | null, after: PlayerView): boolean {
  for (const [queue, skip] of [[false, null], [true, null], [true, 0.4]] as const) {
    const total = buildCombatPlan(events, before, after, { queue })?.total ?? 0;
    const times = Array.from({ length: 30 }, (_, i) => (i * total) / 27);
    const skipAt = skip == null ? null : skip * total;
    const rust = JSON.parse(Game.client_call(JSON.stringify(after), JSON.stringify({ m: 'combat_fx', events, before, queue, skip_at: skipAt, times })));
    same(rust, web(events, before, after, queue, skipAt, times), `${label}${queue ? ', queued' : ''}${skip == null ? '' : ', skipped'}`);
    if (!total) return false;
  }
  return true;
}

describe.skipIf(!available)('the Rust combat timeline agrees with the web map', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game as GameStatics;
    client = new WasmClient(mod.Game);
  });

  const names = available ? readdirSync(fileURLToPath(savesDir)).filter((f) => f.endsWith('.current.legatum')) : [];
  const load = (name: string) => client.load(currentGame((JSON.parse(readFileSync(fileURLToPath(new URL(name, savesDir)), 'utf8')) as { game: string }).game));

  it('on turns the saves go on to play, for every empire', () => {
    let fought = 0;
    for (const name of names) {
      load(name);
      if (client.view(0).finished) continue; // a finished game has no turn to play
      const seats = client.view(0).players.filter((p) => p.alive && p.id < 64).map((p) => p.id);
      for (let turn = 0; turn < 8; turn++) {
        const before = new Map(seats.map((p) => [p, client.view(p)]));
        const result = client.endTurn({});
        for (const p of seats) {
          // Only the web fades a unit at the edge of sight, on a clock of its own (`map/edgeOfSight.ts`). Its moves, and any move or
          // blocked move with one end out of sight, are left out here for both, which keeps the event numbers the noise is seeded from the same.
          const all = result.events_by_player?.[p] ?? [], after = client.view(p), edge = crossingsOf(all, before.get(p)!, after);
          const events = all.filter((e) => e.type === 'MoveBlocked' ? e.at && e.toward : e.type !== 'UnitMoved' || (e.from && e.to && !edge.has(e.unit)));
          if (compare(`${name} +${turn}, player ${p}`, events, before.get(p)!, after)) fought++;
        }
        if (result.finished) break; // the game was won: no turn follows
      }
    }
    expect(fought, 'turns with a fight').toBeGreaterThan(20);
  }, 240_000);

  it('on a turn with one of everything', () => {
    load('p892-sea-rect-t141.current.legatum');
    const base = client.view(0);
    const me = base.me;
    const rival = base.players.find((p) => p.team !== base.team && p.id < 64)!.id;
    const [a, b, c] = base.units.filter((u) => u.owner === me && u.military);
    const city = base.cities[0], mine = base.cities.find((x) => x.owner === me)!;
    const step = (h: Hex, q: number, r = 0): Hex => ({ q: h.q + q, r: h.r + r });
    const sides = { attacker_strength: { base: 10, total: 10, parts: [] }, defender_strength: { base: 10, total: 10, parts: [] }, attacker_roll: 100, defender_roll: 100 };
    const battle = (over: object) => ({ type: 'Battle', attacker: a.id, attacker_owner: me, defender: { kind: 'Unit', unit: 7001, owner: rival, unit_kind: 'Spearman' }, at: step(a.pos, 2),
      attacker_at: a.pos, damage_to_attacker: 0, damage_to_defender: 30, attacker_hp_after: 100, defender_hp_after: 70, ranged: true, meeting: false, ...sides, ...over }) as unknown as Event;
    const air = { ranged: false, air_strike: true, defender: { kind: 'Unit', unit: 7100, owner: me, unit_kind: 'Fighter' } };
    const events = [
      battle({}),
      battle({ attacker: { city: city.id }, attacker_owner: city.owner, attacker_at: city.pos, defender: { kind: 'Unit', unit: b.id, owner: me, unit_kind: b.kind }, at: b.pos, damage_to_defender: 12, defender_hp_after: 50 }),
      battle({ attacker: 7002, attacker_owner: rival, attacker_at: undefined, air_strike: true, defender: { kind: 'City', city: mine.id, owner: me }, at: mine.pos, damage_to_defender: 0, defender_hp_after: 100 }),
      { type: 'CityBombarded', city: mine.id, owner: me, by: rival, at: mine.pos, population_lost: 2, population_left: 3 },
      battle({ ...air, attacker: 7003, attacker_owner: rival, attacker_at: step(mine.pos, 5), at: mine.pos, damage_to_attacker: 100, attacker_hp_after: 0, damage_to_defender: 20, defender_hp_after: 80 }),
      battle({ ...air, meeting: true, attacker: 7004, attacker_owner: rival, attacker_at: undefined, at: mine.pos, damage_to_attacker: 10, attacker_hp_after: 90, damage_to_defender: 100, defender_hp_after: 0 }),
      { type: 'UnitDestroyed', unit: 7003, owner: rival, unit_kind: 'Bomber', at: mine.pos },
      { type: 'UnitMoved', unit: c.id, owner: me, from: c.pos, to: step(c.pos, 1) },
      { type: 'UnitMoved', unit: b.id, owner: me, from: b.pos, to: step(b.pos, 0, 1) },
      { type: 'UnitMoved', unit: c.id, owner: me, from: step(c.pos, 1), to: step(c.pos, 2) },
      battle({ attacker: c.id, ranged: false, attacker_at: step(c.pos, 2), at: step(c.pos, 3), damage_to_attacker: 8, attacker_hp_after: 92, defender_hp_after: 0 }),
      { type: 'UnitDestroyed', unit: 7001, owner: rival, unit_kind: 'Spearman', at: step(c.pos, 3) },
      { type: 'UnitMoved', unit: c.id, owner: me, from: step(c.pos, 2), to: step(c.pos, 3) },
      { type: 'UnitDestroyed', unit: a.id, owner: me, unit_kind: a.kind, at: a.pos },
      { type: 'CityCaptured', city: mine.id, from: me, to: rival },
      { type: 'CityRazed', city: 9999, from: rival, by: me, at: step(c.pos, 6), ordered: true },
      battle({ attacker: 7005, attacker_owner: 255, ranged: false, attacker_at: step(city.pos, 1), at: city.pos, defender: { kind: 'City', city: city.id, owner: city.owner }, damage_to_defender: 500, defender_hp_after: 0 }),
      { type: 'WallsBreached', city: city.id, owner: city.owner },
      { type: 'CityLooted', city: city.id, owner: city.owner, at: city.pos, gold: 40, population_lost: 1 },
    ] as unknown as Event[];
    const plan = buildCombatPlan(events, base, base, { queue: true })!;
    for (const [what, n] of Object.entries({ shots: 3, clashes: 2, deaths: 2, captures: 2, loots: 1, intercepts: 2 })) expect(plan[what as 'shots'], what).toHaveLength(n);
    expect(plan.intercepts.map((x) => x.dogfight)).toEqual([false, true]);
    expect(compare('one of everything', events, base, base)).toBe(true);
    expect(compare('with no view from before', events, null, base)).toBe(true);
  });
});
