import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';

type P = [number, number, number];
const pack = resolve(__dirname, '../../../assets/tabletop/unit-keshig');
const { bones, clips } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8')) as { bones: number; clips: Record<string, { first: number; count: number }> };
const raw = readFileSync(resolve(pack, 'poses.f32')), poses = new Float32Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength));

const CHEST = 19, UPPER_ARM = 25, FOREARM = 26, STRING = 27, ARROW = 30, HORSE_HEAD = 3, REINS = 31;
/** Where he rests, as `tools/art/keshig/build.py` seats him: S_R, E_R and N, the last being hand, string and arrow in one. */
const SHOULDER: P = [-2.2103, -5.4959, 37.8], ELBOW: P = [-5.8353, -2.193, 40], HAND: P = [0.6682, 1.3572, 38.7];
/** The middle of that fist, the loose ends of the reins and the bit: FIST, REIN_ENDS and BIT there. */
const FIST: P = [-0.899, 1.1, 38.556], REIN_ENDS: P = [0.55, 5.2, 28.6], BIT: P = [0.74, 16.14, 31.84];
const at = (row: number, bone: number, p: P) => [0, 1, 2].map((r) => { const k = (row * bones + bone) * 12 + r * 4; return poses[k]! * p[0] + poses[k + 1]! * p[1] + poses[k + 2]! * p[2] + poses[k + 3]!; }) as P;
const apart = (a: P, b: P) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const gap = (row: number, a: number, b: number, p: P) => apart(at(row, a, p), at(row, b, p));
/** How large the arrow is drawn: away from the string it goes, and grows out of his hand again. */
const size = (row: number) => Math.hypot(...[0, 4, 8].map((k) => poses[(row * bones + ARROW) * 12 + k]!));
const rows = Object.entries(clips).flatMap(([clip, { first, count }]) => Array.from({ length: count }, (_, i) => ({ clip, i, row: first + i })));
const NEAR = 0.01;

it('keeps the Keshig\'s right arm in one piece, and within its reach, in every row', () => {
  const arm = apart(SHOULDER, ELBOW) + apart(ELBOW, HAND);
  for (const { clip, i, row } of rows) {
    expect(gap(row, CHEST, UPPER_ARM, SHOULDER), `shoulder, ${clip} ${i}`).toBeLessThan(NEAR);
    expect(gap(row, UPPER_ARM, FOREARM, ELBOW), `elbow, ${clip} ${i}`).toBeLessThan(NEAR);
    // Nearer than this to his shoulder the arm folds shut and the elbow turns over.
    const reach = apart(at(row, CHEST, SHOULDER), at(row, FOREARM, HAND));
    expect(reach, `reach, ${clip} ${i}`).toBeGreaterThan(6);
    expect(reach, `reach, ${clip} ${i}`).toBeLessThan(arm);
  }
});

it('keeps his arrow in his hand, also while it grows, and the string wherever he holds it', () => {
  let grows = 0;
  for (const { clip, i, row } of rows) {
    if (size(row) > NEAR) expect(gap(row, FOREARM, ARROW, HAND), `arrow, ${clip} ${i}`).toBeLessThan(NEAR);
    if (clip === 'strike' && size(row) > 0.02 && size(row) < 0.98) grows++;
    // He looses after row 26 of the strike and has the next arrow on the string by row 60. He rides with that hand on the reins, and lets go as he falls.
    if (clip === 'idle' || clip === 'strike' && (i <= 26 || i >= 60)) expect(gap(row, FOREARM, STRING, HAND), `string, ${clip} ${i}`).toBeLessThan(NEAR);
  }
  expect(grows).toBeGreaterThan(8);
});

it('holds the reins in that hand on the march, and by the bit', () => {
  for (const { clip, i, row } of rows) {
    if (clip !== 'march') continue;
    expect(apart(at(row, REINS, REIN_ENDS), at(row, FOREARM, FIST)), `ends, march ${i}`).toBeLessThan(NEAR);
    expect(gap(row, HORSE_HEAD, REINS, BIT), `bit, march ${i}`).toBeLessThan(NEAR);
  }
});

it('turns no part of that arm by more than a good fast blow does', () => {
  for (const { clip, i, row } of rows) for (const bone of [UPPER_ARM, FOREARM]) {
    if (i === 0) continue;
    const a = (row * bones + bone) * 12, b = a - bones * 12;
    const trace = [0, 1, 2, 4, 5, 6, 8, 9, 10].reduce((n, k) => n + poses[a + k]! * poses[b + k]!, 0);
    expect(Math.acos(Math.min(1, Math.max(-1, (trace - 1) / 2))) * 180 / Math.PI, `bone ${bone}, ${clip} ${i}`).toBeLessThan(45);
  }
});
