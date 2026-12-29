import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

type P = [number, number, number];
const HAND = 27, WEAPON = 30;
const less = (a: P, b: P): P => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: P, b: P) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: P, b: P): P => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const apart = (a: P, b: P) => Math.hypot(...less(a, b));

/** Whether an edge of one triangle goes through the other. */
const cuts = (one: P[], other: P[]) => [0, 1, 2].some((k) => {
  const from = one[k]!, way = less(one[(k + 1) % 3]!, from), a = less(other[1]!, other[0]!), b = less(other[2]!, other[0]!), n = cross(way, b), size = dot(a, n);
  if (Math.abs(size) < 1e-9) return false;
  const off = less(from, other[0]!), u = dot(off, n) / size, r = cross(off, a), v = dot(way, r) / size, t = dot(b, r) / size;
  return u >= 0 && v >= 0 && u + v <= 1 && t >= 0 && t <= 1;
});

/** What he holds and where, as `kit.Hold` in `tools/art/tabletop/units/riders_late.py` has it. */
describe.each<[string, P]>([['cavalry', [-9.9, -7.9, 40.2]], ['cuirassier', [-12.5, -4.4, 38.4]]])('as the %s falls', (unit, grip) => {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${unit}`), { bones, clips: { fall }, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin, index] = ['poses.f32', 'mesh.v', 'skin.v', 'mesh.i'].map((f) => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer, Buffer];
  const moved = (i: number, bone: number, p: P) => [0, 1, 2].map((r) => {
    const k = (((fall.first + i) * bones + bone) * 12 + r * 4) * 4;
    return poses.readFloatLE(k) * p[0] + poses.readFloatLE(k + 4) * p[1] + poses.readFloatLE(k + 8) * p[2] + poses.readFloatLE(k + 12);
  }) as P;

  it('lets his weapon go without a jump', () => {
    let freed = 0, last = 0;
    for (let i = 1; i < fall.count; i++) {
      const now = moved(i, WEAPON, grip), step = apart(now, moved(i - 1, WEAPON, grip)), gap = apart(now, moved(i, HAND, grip));
      if (!freed) {
        if (gap > 0.01) { freed = i; expect(gap, 'how far it is from his hand in the first row that it is free').toBeLessThan(1.6); }
      }
      // It gathers speed as it falls, until it lies.
      if (now[2] > 6) expect(Math.abs(step - last), `row ${i}`).toBeLessThan(0.5);
      last = step;
    }
    expect(freed).toBeGreaterThan(5);
  });

  it.each([0, 1, 2])('keeps it clear of man and horse once it is free: copy %i', (level) => {
    const { corners: [first], indices: [from, count] } = models[unit].levels[level];
    const triangles = Array.from({ length: count / 3 }, (_, t) => [0, 1, 2].map((k) => first + index.readUInt16LE((from + t * 3 + k) * 2)) as P);
    const holds = (corner: number, bone: number) => [0, 1, 2, 3].some((j) => skin[corner * 8 + j] === bone && skin[corner * 8 + 4 + j]! > 0);
    const weapon = triangles.filter((t) => t.every((c) => holds(c, WEAPON)));
    // He may still touch it with his hand, and with nothing else.
    const rest = triangles.filter((t) => !t.some((c) => holds(c, WEAPON) || holds(c, HAND)));
    expect(weapon.length).toBeGreaterThan(20);
    const row = (i: number) => {
      const known = new Map<number, P>();
      return (corner: number) => {
        let at = known.get(corner);
        if (!at) {
          const p = [0, 4, 8].map((o) => mesh.readFloatLE(corner * 24 + o)) as P;
          at = [0, 0, 0];
          for (let j = 0; j < 4; j++) {
            const share = skin[corner * 8 + 4 + j]! / 255;
            if (share) { const q = moved(i, skin[corner * 8 + j]!, p); for (let k = 0; k < 3; k++) at[k]! += share * q[k]!; }
          }
          known.set(corner, at);
        }
        return at;
      };
    };
    for (let i = 11; i < fall.count - 1; i++) for (const part of [0, 0.5]) {
      const [a, b] = [row(i), row(i + 1)], at = (c: number) => a(c).map((v, k) => v * (1 - part) + b(c)[k]! * part) as P;
      const blade = weapon.map((t) => t.map(at)), all = blade.flat();
      const low = [0, 1, 2].map((k) => Math.min(...all.map((p) => p[k]!))), high = [0, 1, 2].map((k) => Math.max(...all.map((p) => p[k]!)));
      const near = rest.map((t) => t.map(at)).filter((t) => [0, 1, 2].every((k) => t.some((p) => p[k]! >= low[k]!) && t.some((p) => p[k]! <= high[k]!)));
      expect(near.filter((t) => blade.some((w) => cuts(w, t) || cuts(t, w))).length, `row ${i + part}`).toBe(0);
    }
  });
});
