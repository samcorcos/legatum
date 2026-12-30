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

describe.each(UNITS)('the %s at rest (tools/art/tabletop/rests/riders.py)', (unit, hooves, held, blow) => {
  const pack = resolve(__dirname, `../../../assets/tabletop/unit-${unit}`), { bones, clips, models } = JSON.parse(readFileSync(resolve(pack, 'manifest.json'), 'utf8'));
  const [poses, mesh, skin] = ['poses.f32', 'mesh.v', 'skin.v'].map((f) => readFileSync(resolve(pack, f))) as [Buffer, Buffer, Buffer];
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
});
