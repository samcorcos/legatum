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

/** What he holds and where, as `kit.Hold` in `tools/art/tabletop/units/riders_late.py` has it, and the Horseman's `grip` in `riders-early.py`. */
describe.each<[string, string, P]>([['cavalry', 'fall-left', [-9.9, -7.9, 40.2]], ['cavalry', 'fall-up', [-9.9, -7.9, 40.2]], ['cuirassier', 'fall', [-12.5, -4.4, 38.4]], ['cuirassier', 'fall-left', [-12.5, -4.4, 38.4]], ['horseman', 'fall-left', [-9.7, 0.8, 36.6]]])('as the %s falls: %s', (unit, clip, grip) => {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${unit}`), { bones, clips: { [clip]: fall }, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin, index] = ['poses.f32', 'mesh.v', 'skin.v', 'mesh.i'].map((f) => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer, Buffer];
  const moved = (i: number, bone: number, p: P) => [0, 1, 2].map((r) => {
    const k = (((fall.first + i) * bones + bone) * 12 + r * 4) * 4;
    return poses.readFloatLE(k) * p[0] + poses.readFloatLE(k + 4) * p[1] + poses.readFloatLE(k + 8) * p[2] + poses.readFloatLE(k + 12);
  }) as P;

  it.skipIf(clip === 'fall-up')('lets his weapon go without a jump', () => { // There he keeps hold of it.
    let freed = 0, last = 0;
    for (let i = 1; i < fall.count; i++) {
      const now = moved(i, WEAPON, grip), step = apart(now, moved(i - 1, WEAPON, grip)), gap = apart(now, moved(i, HAND, grip));
      if (!freed) {
        if (gap > 0.01) { freed = i; expect(gap, 'how far it is from his hand in the first row that it is free').toBeLessThan(1.6); }
      }
      // It gathers speed as it falls, until it lies. The Horseman takes his over with him, and until he lets go it moves as his arm does.
      if (now[2] > 6 && (freed || unit !== 'horseman')) expect(Math.abs(step - last), `row ${i}`).toBeLessThan(0.5);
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
    for (let i = 7; i < fall.count - 1; i++) for (const part of [0, 0.5]) {
      const [a, b] = [row(i), row(i + 1)], at = (c: number) => a(c).map((v, k) => v * (1 - part) + b(c)[k]! * part) as P;
      const blade = weapon.map((t) => t.map(at)), all = blade.flat();
      const low = [0, 1, 2].map((k) => Math.min(...all.map((p) => p[k]!))), high = [0, 1, 2].map((k) => Math.max(...all.map((p) => p[k]!)));
      const near = rest.map((t) => t.map(at)).filter((t) => [0, 1, 2].every((k) => t.some((p) => p[k]! >= low[k]!) && t.some((p) => p[k]! <= high[k]!)));
      expect(near.filter((t) => blade.some((w) => cuts(w, t) || cuts(t, w))).length, `row ${i + part}`).toBe(0);
    }
  });
});

/** The horse has the bones from `HORSE` to the rider's hips, and the Knight's horse its cloth: `MOST` and `KNIGHT` in `tools/art/tabletop/units/riding.py`. */
const HORSE = 1, KNIGHTS = 17, OTHERS = 18, KNIGHTS_CLOTH = [27, 28, 29, 30];
describe.each(['horseman', 'cataphract', 'rider', 'cavalry', 'cuirassier', 'keshig'])('horse, straps and rider of the %s', (unit) => {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${unit}`), { bones, clips, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin, index] = ['poses.f32', 'mesh.v', 'skin.v', 'mesh.i'].map((f) => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer, Buffer];
  const hips = unit === 'rider' ? KNIGHTS : OTHERS;
  const rides = (bone: number) => bone >= hips && !(unit === 'rider' && KNIGHTS_CLOTH.includes(bone));
  const held = (corner: number) => [0, 1, 2, 3].filter((j) => skin[corner * 8 + 4 + j]! > 0).map((j) => [skin[corner * 8 + j]!, skin[corner * 8 + 4 + j]! / 255] as const);
  const rest = (corner: number) => [0, 4, 8].map((o) => mesh.readFloatLE(corner * 24 + o)) as P;
  const place = (corner: number, row: number) => {
    const p = rest(corner), at: P = [0, 0, 0];
    for (const [bone, share] of held(corner)) for (let r = 0; r < 3; r++) {
      const k = ((row * bones + bone) * 12 + r * 4) * 4;
      at[r]! += share * (poses.readFloatLE(k) * p[0] + poses.readFloatLE(k + 4) * p[1] + poses.readFloatLE(k + 8) * p[2] + poses.readFloatLE(k + 12));
    }
    return at;
  };

  // A strap that the horse and his leg both held was drawn out to four times its length when he fell clear of the horse.
  it.each([0, 1, 2])('are never drawn out between him and his horse: copy %i', (level) => {
    const { corners: [first], indices: [from, count] } = models[unit].levels[level], edges = new Map<string, [number, number]>();
    for (let t = from; t < from + count; t += 3) for (const k of [0, 1, 2]) {
      const a = first + index.readUInt16LE((t + k) * 2), b = first + index.readUInt16LE((t + (k + 1) % 3) * 2), both = [...held(a), ...held(b)].map(([bone]) => bone);
      if (both.some((bone) => bone >= HORSE && !rides(bone)) && both.some(rides)) edges.set(`${Math.min(a, b)} ${Math.max(a, b)}`, [a, b]);
    }
    for (const [name, clip] of Object.entries(clips as Record<string, { first: number; count: number }>)) for (let row = clip.first; row < clip.first + clip.count; row++) {
      if (unit === 'keshig' && !name.startsWith('fall')) continue; // On the march his reins are drawn out to his hand on purpose: `drawn_up` in `tools/art/keshig/build.py`.
      const drawn = [...edges.values()].map(([a, b]) => apart(place(a, row), place(b, row)) - apart(rest(a), rest(b)));
      expect(Math.max(0, ...drawn), `${name}, row ${row - clip.first}: units longer than made`).toBeLessThan(1.5);
    }
  });

  // The horse comes down low in `fall`; in the older `fall-up-left` its tail stays up.
  it.runIf(clips['fall-up-left'])('have three falls, each the one its name says', () => {
    const last = (name: string) => clips[name].first + clips[name].count - 1;
    const him = (name: string) => poses.readFloatLE(((last(name) * bones + hips) * 12 + 3) * 4);
    const tail = (name: string) => [0, 1, 2, 3].reduce((sum, c) => sum + poses.readFloatLE(((last(name) * bones + 5) * 12 + 8 + c) * 4) * [0, -30, 20, 1][c]!, 0);
    expect(him('fall')).toBeLessThan(0);
    expect(him('fall-left')).toBeGreaterThan(0);
    expect(him('fall-up-left')).toBeLessThan(0);
    expect(tail('fall')).toBeLessThan(tail('fall-up-left') - 5);
  });

  // Facing up the screen he once lay along it, his head nine units off the ground, and seemed to stand there or to crouch.
  it.runIf(clips['fall-up'])('have him lie flat and straight out from his horse in `fall-up`', () => {
    const last = clips['fall-up'].first + clips['fall-up'].count - 1, { corners: [first, count] } = models[unit].levels[0];
    const part = (bones: number[]) => Array.from({ length: count }, (_, i) => first + i).filter((corner) => held(corner).every(([bone]) => bones.includes(bone))).map((corner) => place(corner, last));
    const middle = (all: P[], k: number) => all.reduce((sum, p) => sum + p[k]!, 0) / all.length;
    const head = part([hips + 2]), feet = part([hips + 6, hips + 11]);
    expect(Math.min(...head.map((p) => p[2]))).toBeLessThan(1);
    expect(Math.max(...head.map((p) => p[2]))).toBeLessThan(9);
    const [out, along] = [0, 1].map((k) => middle(head, k) - middle(feet, k)) as [number, number];
    expect(out).toBeLessThan(-15);
    expect(Math.abs(along / out)).toBeLessThan(0.3);
  });

  it.runIf(clips['fall-left'])('go over to either side from the same start', () => {
    const [right, left] = [clips.fall, clips['fall-left']] as { first: number; count: number }[], middle: P = [0, 0, 30];
    const at = (row: number, bone: number) => [0, 1, 2].map((r) => [0, 1, 2, 3].reduce((sum, c) => sum + poses.readFloatLE(((row * bones + bone) * 12 + r * 4 + c) * 4) * (middle[c] ?? 1), 0)) as P;
    for (let bone = 0; bone < bones; bone++) expect(apart(at(right!.first, bone), at(left!.first, bone)), `bone ${bone}`).toBeLessThan(0.01);
    expect(at(right!.first + 39, hips)[0]).toBeLessThan(-15);
    expect(at(left!.first + 39, hips)[0]).toBeGreaterThan(15);
  });

  // The Keshig's bow once ended a third of a horse's height under the ground.
  it.each([0, 1, 2])('leave no part of him under the ground as he lies: copy %i', (level) => {
    const { corners: [first, count] } = models[unit].levels[level];
    const his = Array.from({ length: count }, (_, i) => first + i).filter((corner) => held(corner).every(([bone]) => rides(bone)));
    for (const name of ['fall', 'fall-left', 'fall-up-left', 'fall-up']) {
      const fall = clips[name] as { first: number; count: number } | undefined;
      if (fall) for (let row = fall.first + 26; row < fall.first + fall.count; row++) expect(Math.min(...his.map((corner) => place(corner, row)[2])), `${name}, row ${row - fall.first}`).toBeGreaterThan(0);
    }
  });
});
