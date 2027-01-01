import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import type { PlayerView } from '../types';
import { fxUnits, SOLID_PACE, world, type CombatPlan } from './combatFx';
import { hexAt } from '../hex';
import type { RenderInput } from './render';
import { POSE_WIDTH } from './poseWidth';
import type { UnitPiece } from './unitModel';
import { homeEarly, unitPoser } from './unitPoses';

/** Who can win a melee on foot or mounted, of which people, and the figure of each (`piece` in crates/render/src/board/cast.rs). A `null` people is the barbarians. */
const WINNERS: [string, string | null, string][] = [
  ['Spearman', 'Switzerland', 'foot'], ['Spearman', null, 'barbarian-spearman'], ['Spearman', 'Sparta', 'spartan-hoplite'], ['Spearman', 'Aztecs', 'eagle-warrior'],
  ['Phalangite', 'Switzerland', 'phalangite'], ['Phalangite', 'Celts', 'gaesatae'], ['Phalangite', 'Rome', 'legionary'],
  ['Pikeman', 'Rome', 'pikeman'], ['Pikeman', 'Switzerland', 'reislaufer'], ['Pikeman', 'Byzantium', 'tagmatic-soldier'],
  ['Musketman', 'Rome', 'musketman'], ['Arquebusier', 'Rome', 'arquebusier'], ['Rifleman', 'Rome', 'rifleman'], ['TrenchInfantry', 'Rome', 'trench-infantry'], ['Infantry', 'Rome', 'infantry'],
  ['Horseman', 'Rome', 'horseman'], ['Cataphract', 'Rome', 'cataphract'], ['Cataphract', 'Mongols', 'cataphract'], ['Knight', 'Mongols', 'keshig'], ['Knight', 'Rome', 'rider'], ['Knight', 'India', 'elephant'],
  ['Cuirassier', 'Rome', 'cuirassier'], ['Cavalry', 'Rome', 'cavalry'],
];
const FRAME = 1000 / 30, BLOW = 1700, LEAVES = 982;
/** How far the shaft of a weapon may turn in one thirtieth of a second on the way back, in degrees. */
const TURN = 15;

/** How far the busiest twentieth of its corners go in each thirtieth of a second, from the end of the thrust until it sets off. */
function busy(kind: string, people: string | null, name: string): number[] {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${name}`), { bones, clips: { strike }, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin] = ['poses.f32', 'mesh.v', 'skin.v'].map(f => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer];
  const [first, count] = models[name === 'barbarian-spearman' ? name : Object.keys(models)[0]!].levels.at(-1).corners as [number, number];
  const row = (i: number) => {
    const out = new Float32Array(count * 3);
    for (let c = 0; c < count; c++) for (let j = 0; j < 4; j++) {
      const share = skin[(first + c) * 8 + 4 + j]! / 255, bone = skin[(first + c) * 8 + j]!;
      if (share) for (let r = 0; r < 3; r++) {
        const k = (((strike.first + i) * bones + bone) * 12 + r * 4) * 4, at = (first + c) * 24;
        out[c * 3 + r]! += share * (poses.readFloatLE(k) * mesh.readFloatLE(at) + poses.readFloatLE(k + 4) * mesh.readFloatLE(at + 4) + poses.readFloatLE(k + 8) * mesh.readFloatLE(at + 8) + poses.readFloatLE(k + 12));
      }
    }
    return out;
  };
  const rows = Array.from({ length: strike.count }, (_, i) => row(i));
  const pose = (share: number) => {
    const x = share * (strike.count - 1), a = Math.min(strike.count - 2, Math.floor(x));
    return rows[a]!.map((v, k) => v + (rows[a + 1]![k]! - v) * (x - a));
  };
  const poseAt = shares(kind, people).map(pose);
  return poseAt.slice(1).map((now, i) => {
    const far = Array.from({ length: count }, (_, c) => Math.hypot(now[c * 3]! - poseAt[i]![c * 3]!, now[c * 3 + 1]! - poseAt[i]![c * 3 + 1]!, now[c * 3 + 2]! - poseAt[i]![c * 3 + 2]!)).sort((a, b) => b - a);
    const top = far.slice(0, Math.max(1, Math.floor(count / 20)));
    return top.reduce((a, b) => a + b, 0) / top.length;
  });
}

/** How far his strike has run in each of those thirtieths of a second. */
function shares(kind: string, people: string | null): number[] {
  const clip = progress(kind, people);
  return Array.from({ length: Math.floor((LEAVES - 250) / FRAME) + 1 }, (_, i) => clip(LEAVES - 1 - i * FRAME)).reverse();
}

/** How many degrees the shaft of his weapon turns in each of them. The weapon is the longest thing that hangs on one bone. */
function turns(kind: string, people: string | null, name: string): number[] {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${name}`), { bones, clips: { strike }, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin] = ['poses.f32', 'mesh.v', 'skin.v'].map(f => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer];
  const [first, count] = models[name === 'barbarian-spearman' ? name : Object.keys(models)[0]!].levels[0].corners as [number, number];
  const hung = Array.from({ length: bones }, () => [] as number[][]);
  for (let c = first; c < first + count; c++) {
    let most = 0;
    for (let j = 1; j < 4; j++) if (skin[c * 8 + 4 + j]! > skin[c * 8 + 4 + most]!) most = j;
    hung[skin[c * 8 + most]!]!.push([0, 4, 8].map(o => mesh.readFloatLE(c * 24 + o)));
  }
  // From the corner furthest from one of them to the one furthest from that.
  const lines = hung.map(all => {
    const from = (p: number[]) => all.reduce((a, b) => Math.hypot(b[0]! - p[0]!, b[1]! - p[1]!, b[2]! - p[2]!) > Math.hypot(a[0]! - p[0]!, a[1]! - p[1]!, a[2]! - p[2]!) ? b : a, p);
    if (!all.length) return [0, 0, 0];
    const end = from(all[0]!), other = from(end);
    return end.map((v, k) => v - other[k]!);
  });
  const long = lines.map(l => Math.hypot(...l)), bone = long.indexOf(Math.max(...long));
  expect(bone, 'the longest thing is his weapon, not his body').toBeGreaterThan(17);
  const line = (row: number) => [0, 1, 2].map(r => [0, 1, 2].reduce((n, k) => n + poses.readFloatLE((((strike.first + row) * bones + bone) * 12 + r * 4 + k) * 4) * lines[bone]![k]!, 0));
  const way = shares(kind, people).map(share => {
    const x = share * (strike.count - 1), a = Math.min(strike.count - 2, Math.floor(x)), next = line(a + 1), v = line(a).map((n, k) => n + (next[k]! - n) * (x - a));
    return v.map(n => n / Math.hypot(...v));
  });
  return way.slice(1).map((v, i) => Math.acos(Math.min(1, v.reduce((n, k, r) => n + k * way[i]![r]!, 0))) * 180 / Math.PI);
}

/** How far the winner's strike has run, by the time since the blow. */
function progress(kind: string, people: string | null) {
  const at = (i: number) => world(hexAt(i, 16)), unit = (id: number, kind: string, owner: number, tile: number) => ({ id, kind, owner, pos: hexAt(tile, 16), hp: 100, military: true });
  const fallen = unit(2, 'Spearman', 1, 34), owner = people ? 0 : 255, t0 = BLOW - SOLID_PACE.step / 2;
  const plan = { seat: 0, turn: 4, volley: 1500, stepMs: SOLID_PACE.step, solid: true, total: BLOW + 1860, shots: [], deaths: [{ unit: fallen, t: BLOW, seed: 1, atContact: true }], ghosts: new Map([[2, fallen]]),
    clashes: [{ attacker: 1, defender: 2, from: at(33), to: at(34), t: BLOW, lunge: false, walksIn: true, mounted: false, guns: false, atCity: false, hit: true, seed: 1 }],
    captures: [], loots: [], intercepts: [], wallBars: new Map(), breaches: [], moves: new Map([[1, [{ t0, t1: t0 + 470, path: [at(33), at(34)], from: at(33), to: at(34) }]]]), cueDelay: new Map(), hp: new Map() } as unknown as CombatPlan;
  const view = { width: 16, height: 5, me: 0, turn: 4, tiles: Array.from({ length: 80 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
    players: [{ id: 0, faction: people ?? 'Rome', era: 2 }, { id: 1, faction: 'Athens', era: 2 }], cities: [], barbarian_camps: [], units: [unit(1, kind, owner, 34)] } as unknown as PlayerView;
  return (dt: number) => {
    const fx = fxUnits(plan, BLOW + dt), poser = unitPoser(), input = { view, cam: { zoom: 2 }, fx: { plan, t: BLOW + dt }, unitPos: fx.pos, unitShift: fx.shift, ghosts: fx.ghosts } as unknown as RenderInput;
    const ids = poser.cast(input)!.map(m => m.id), { rows } = poser.pose(input, 0);
    for (let i = 0; i < rows.length; i += POSE_WIDTH) if (ids[rows[i]!] === 1) return rows[i + 7]!;
    throw new Error('nobody won');
  };
}

it.each(WINNERS)('keeps the weapon of the winning %s of %s moving until he sets off (%s)', (kind, people, name) => {
  const moves = busy(kind, people, name), still = moves.map(v => v < 0.5);
  const last = still.lastIndexOf(false), longest = Math.max(...still.join().split('false').map(run => run.split('true').length - 1));
  // Never frozen as he waits to go: a seventh of a second at most, and about that long anywhere on the way.
  expect((still.length - 1 - last) * FRAME, moves.map(v => v.toFixed(1)).join(' ')).toBeLessThanOrEqual(140);
  expect(longest * FRAME, moves.map(v => v.toFixed(1)).join(' ')).toBeLessThanOrEqual(170);
});

// The slower start leaves the rest of the way to the last few frames, so a weapon that still has far to go then would snap home.
it.each(WINNERS.filter(([kind, people]) => homeEarly({ kind, faction: people, ...(!people && { raider: true }) } as UnitPiece)))('brings the weapon of the winning %s of %s back without a jerk (%s)', (kind, people, name) => {
  const way = turns(kind, people, name);
  expect(Math.max(...way), way.map(v => v.toFixed(1)).join(' ')).toBeLessThan(TURN);
});
