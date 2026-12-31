import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

type P = [number, number, number];
/** The stone's top, as `base.high` in every rider's manifest has it. */
const STONE = 2.77;
/** What each unit is held to: the last bone of each leg, his fist and what it holds (the Knight's is one with his lance), and the rows
 *  from .28 to .45 of his strike, where the blow lands, as they were before he had a rest. A new blow brings a new hash. */
const HOOVES = [8, 11, 14, 17], KNIGHTS_HOOVES = [7, 10, 13, 16];
const UNITS: [string, number[], [number, number, P][], string][] = [
  ['cavalry', HOOVES, [[27, 30, [-9.9, -7.9, 40.2]]], '83770ea8c838c891'], ['cuirassier', HOOVES, [[27, 30, [-12.5, -4.4, 38.4]]], '1a6d1ef18fd0b6b5'], ['keshig', HOOVES, [[26, 27, [0.6682, 1.3572, 38.7]], [26, 30, [0.6682, 1.3572, 38.7]]], '6effc01ac3412e19'],
  ['horseman', HOOVES, [[27, 30, [-9.7, 0.7, 36.4]]], '6c49aec86adcd989'], ['cataphract', HOOVES, [[27, 30, [-9.4, 1.7, 35.8]]], 'e9430dc2b1599f15'], ['rider', KNIGHTS_HOOVES, [], '818765c4bfecb01d'],
];
const less = (a: P, b: P) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** In how many poses of a clip, rows and half rows, a weapon went through each other bone's shape before he had a rest: a lance
 *  along his arm and leg, a string at his chest. None may grow, and none that is not here may come. */
const BEFORE: Record<string, Record<string, Record<number, number>>> = {
  cataphract: { fall: { 26: 3, 29: 7 }, idle: { 29: 48 }, march: { 29: 82 }, strike: { 1: 4, 22: 81, 25: 38, 29: 27 } },
  horseman: { strike: { 25: 9, 26: 95 } },
  keshig: { fall: { 1: 2, 2: 6, 31: 2 }, strike: { 19: 66 } },
  rider: { march: { 25: 9 }, strike: { 23: 61, 25: 12, 31: 11 } },
};
/** Whether an edge of one triangle goes through the other. */
const cuts = (one: P[], other: P[]) => [0, 1, 2].some((k) => {
  const less = (a: P, b: P): P => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a: P, b: P) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const cross = (a: P, b: P): P => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const from = one[k]!, way = less(one[(k + 1) % 3]!, from), a = less(other[1]!, other[0]!), b = less(other[2]!, other[0]!), n = cross(way, b), size = dot(a, n);
  if (Math.abs(size) < 1e-9) return false;
  const off = less(from, other[0]!), u = dot(off, n) / size, r = cross(off, a), v = dot(way, r) / size, t = dot(b, r) / size;
  return u >= 0 && v >= 0 && u + v <= 1 && t >= 0 && t <= 1;
});

describe.each(UNITS)('the %s at rest (tools/art/tabletop/rests/riders.py)', (unit, hooves, held, blow) => {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${unit}`), { bones, clips, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin, index] = ['poses.f32', 'mesh.v', 'skin.v', 'mesh.i'].map((f) => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer, Buffer];
  const row = (i: number) => poses.subarray(i * bones * 48, (i + 1) * bones * 48);
  const at = (i: number, bone: number, p: P) => [0, 1, 2].map((r) => {
    const k = ((i * bones + bone) * 12 + r * 4) * 4;
    return poses.readFloatLE(k) * p[0] + poses.readFloatLE(k + 4) * p[1] + poses.readFloatLE(k + 8) * p[2] + poses.readFloatLE(k + 12);
  }) as P;

  it('begins and ends every blow, and begins every fall, there', () => {
    const { strike } = clips;
    expect(row(strike.first).equals(row(0))).toBe(true);
    expect(row(strike.first + strike.count - 1).equals(row(0))).toBe(true);
    for (const name of Object.keys(clips).filter((n) => n.startsWith('fall'))) expect(row(clips[name].first).equals(row(0)), name).toBe(true);
  });

  it('strikes the blow as it was', () => {
    const { first, count } = clips.strike, from = first + Math.floor(0.28 * (count - 1)), to = first + Math.ceil(0.45 * (count - 1));
    expect(createHash('sha256').update(poses.subarray(from * bones * 48, (to + 1) * bones * 48)).digest('hex').slice(0, 16)).toBe(blow);
  });

  it('has all four hooves on the stone', () => {
    const { corners: [first, count] } = models[unit].levels[0];
    for (const hoof of hooves) {
      let low = Infinity;
      for (let c = first; c < first + count; c++) {
        const share = [0, 1, 2, 3].reduce((n, j) => n + (skin[c * 8 + j] === hoof ? skin[c * 8 + 4 + j]! : 0), 0);
        if (share > 150) low = Math.min(low, at(0, hoof, [0, 4, 8].map((o) => mesh.readFloatLE(c * 24 + o)) as P)[2]);
      }
      // The Knight's hooves have few corners of their own: the rest hang partly on the cloth or the leg.
      expect(Math.abs(low - STONE), `bone ${hoof}`).toBeLessThan(unit === 'rider' ? 0.5 : 0.2);
    }
  });

  it('has his hand on what he holds', () => {
    for (const [hand, thing, grip] of held) expect(less(at(0, hand, grip), at(0, thing, grip)), `bone ${thing}`).toBeLessThan(0.05);
  });

  it('turns no arm over between two rows, nor a weapon that is in his hand', () => {
    // The Keshig's arrow shrinks away when it is shot, which is no turn.
    const arm = unit === 'rider' ? [20, 21, 23, 24, 26] : unit === 'keshig' ? [21, 22, 25, 26] : [21, 22, 25, 26, 27, 30];
    for (const [name, { first, count }] of Object.entries(clips) as [string, { first: number; count: number }][]) for (const bone of arm) for (let i = first + 1; i < first + count; i++) {
      if (held.some(([hand, thing, grip]) => thing === bone && [i - 1, i].some((r) => less(at(r, hand, grip), at(r, thing, grip)) > 0.05))) continue;
      const a = (i * bones + bone) * 48, b = a - bones * 48;
      const trace = [0, 1, 2, 4, 5, 6, 8, 9, 10].reduce((n, k) => n + poses.readFloatLE(a + k * 4) * poses.readFloatLE(b + k * 4), 0);
      expect(Math.acos(Math.min(1, Math.max(-1, (trace - 1) / 2))) * 180 / Math.PI, `${name} ${i - first}, bone ${bone}`).toBeLessThan(30);
    }
  });

  it('carries his weapon through nothing that it was clear of', () => {
    // The march is looked at as the pack has it. The renderer then holds each leg that bears weight at its resting place (`plant` and
    // `prepare` in crates/render/src/board/march.rs), which nothing on this side does: his arms, his weapon and the horse's body stay as here.
    const { corners: [first, corners], indices: [from, count] } = models[unit].levels[0];
    const main = Array.from({ length: corners }, (_, c) => { const h = (first + c) * 8; let best = 0; for (let j = 1; j < 4; j++) if (skin[h + 4 + j]! > skin[h + 4 + best]!) best = j; return skin[h + best]!; });
    const [held, near] = unit === 'rider' ? [[26], [24]] : unit === 'keshig' ? [[22, 27, 30], [21, 26]] : [[30], [27]];
    const rest: P[] = Array.from({ length: corners }, (_, c) => [0, 4, 8].map((o) => mesh.readFloatLE((first + c) * 24 + o)) as P);
    const triangles = Array.from({ length: count / 3 }, (_, t) => [0, 1, 2].map((k) => index.readUInt16LE((from + t * 3 + k) * 2)) as P);
    const his = triangles.filter((t) => t.every((c) => held.includes(main[c]!))), others = triangles.filter((t) => !t.some((c) => held.includes(main[c]!) || near.includes(main[c]!)));
    for (const [name, { first: start, count: rows }] of Object.entries(clips) as [string, { first: number; count: number }][]) {
      const met = new Map<number, number>(), round = name === 'march' || name === 'idle';
      for (let half = 0; half < 2 * rows; half++) {
        const a = start + (half >> 1), z = half % 2 ? (half >> 1) + 1 < rows ? a + 1 : round ? start : a : a;
        const bone = Array.from({ length: bones * 12 }, (_, k) => (poses.readFloatLE((a * bones * 12 + k) * 4) + poses.readFloatLE((z * bones * 12 + k) * 4)) / 2);
        const at = rest.map((p, c) => {
          const q: P = [0, 0, 0];
          for (let j = 0; j < 4; j++) {
            const h = (first + c) * 8, share = skin[h + 4 + j]! / 255, m = skin[h + j]! * 12;
            if (share) for (let r = 0; r < 3; r++) q[r]! += share * (bone[m + r * 4]! * p[0] + bone[m + r * 4 + 1]! * p[1] + bone[m + r * 4 + 2]! * p[2] + bone[m + r * 4 + 3]!);
          }
          return q;
        });
        const box = (t: P) => [0, 1, 2].map((k) => { const v = t.map((c) => at[c]![k]!); return [Math.min(...v), Math.max(...v)] as const; });
        const apart = (a: ReturnType<typeof box>, b: ReturnType<typeof box>) => a.some(([low, high], k) => low > b[k]![1] || high < b[k]![0]);
        const mine = his.map((t) => ({ t, b: box(t) })), all = [0, 1, 2].map((k) => [Math.min(...mine.map(({ b }) => b[k]![0])), Math.max(...mine.map(({ b }) => b[k]![1]))] as const);
        const through = new Set<number>();
        for (const t of others) {
          if (through.has(main[t[0]]!)) continue;
          const b = box(t);
          if (apart(b, all)) continue;
          const there = t.map((c) => at[c]!);
          if (mine.some((o) => !apart(b, o.b) && (cuts(there, o.t.map((c) => at[c]!)) || cuts(o.t.map((c) => at[c]!), there)))) through.add(main[t[0]]!);
        }
        for (const k of through) met.set(k, (met.get(k) ?? 0) + 1);
      }
      for (const [k, poses_] of met) expect(poses_, `${name}, bone ${k}: poses`).toBeLessThanOrEqual(BEFORE[unit]?.[name]?.[k] ?? 0);
    }
  }, 60_000);
});
