import { readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const packs = resolve(__dirname, '../../../assets/tabletop');
// Degrees between two rows, a sixtieth of a second. The fastest turn that belongs to a movement is an archer's as he looses (69).
const LIMIT = 70;
const upTo = (count: number, from = 0) => Array.from({ length: count }, (_, i) => from + i);
/** The bones of the body. Those after them are weapons, and arrows and flashes that jump out of sight on purpose. A machine has none: the tanks have 26 bones, and the Rocket Artillery 20. */
const body = (bones: number, name: string) => (name === 'unit-rockets' ? [] : bones === 45 ? CARRIER_CREW : upTo(bones === 32 ? 28 : bones >= 20 && bones <= 25 ? 19 : 0));
/** The Mechanised Infantry is a vehicle with two soldiers beside it: 13 bones each, then a rifle and a flash. */
const CARRIER_CREW = [...upTo(13, 6), ...upTo(13, 21)];

/** The turns of the body's bones that are too fast to be a movement (tools/art/tabletop/roll.py takes them out). */
function snaps(poses: Float32Array, name: string, bones: number, first: number, count: number): string[] {
  const out: string[] = [];
  for (let row = first; row < first + count - 1; row++) {
    for (const bone of body(bones, name)) {
      const a = (row * bones + bone) * 12, b = a + bones * 12;
      let trace = 0;
      for (const k of [0, 1, 2, 4, 5, 6, 8, 9, 10]) trace += poses[a + k] * poses[b + k];
      // The carrier's soldiers are made small inside it on the march, which is no turn.
      if (bones === 45) trace /= Math.hypot(poses[a], poses[a + 4], poses[a + 8]) * Math.hypot(poses[b], poses[b + 4], poses[b + 8]);
      const turn = (Math.acos(Math.min(1, Math.max(-1, (trace - 1) / 2))) * 180) / Math.PI;
      if (turn > LIMIT) out.push(`bone ${bone} turns ${Math.round(turn)} degrees after row ${row - first}`);
    }
  }
  return out;
}

describe('people and riders on the 3D map', () => {
  // A finer copy moves by the poses of its unit.
  const units = readdirSync(packs).filter((n) => n.startsWith('unit-') && !n.endsWith('-close')).map((name) => {
    const list = JSON.parse(readFileSync(join(packs, name, 'manifest.json'), 'utf8'));
    return { name, bones: list.bones as number, clips: list.clips as Record<string, { first: number; count: number }> };
  }).filter((u) => body(u.bones, u.name).length > 0);

  it('finds them', () => expect(units.length).toBeGreaterThan(25));

  it.each(units)('$name never snaps an arm or a leg', ({ name, bones, clips }) => {
    const raw = readFileSync(join(packs, name, 'poses.f32'));
    const poses = new Float32Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength));
    for (const [clip, { first, count }] of Object.entries(clips)) {
      expect(snaps(poses, name, bones, first, count), clip).toEqual([]);
    }
  });
});

describe('an archer on the 3D map', () => {
  // Bone 24 is the arrow. The map launches its volley at 0.35 of the strike (#3561).
  it.each(['archer', 'composite-archer', 'barbarian-archer'])('%s takes one arrow from the quiver, holds it until release and rests empty-handed', (unit) => {
    const { bones, clips: { strike } } = JSON.parse(readFileSync(join(packs, `unit-${unit}`, 'manifest.json'), 'utf8'));
    const raw = readFileSync(join(packs, `unit-${unit}`, 'poses.f32'));
    const poses = new Float32Array(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength));
    const row = (i: number) => poses.subarray(((strike.first + i) * bones + 24) * 12, ((strike.first + i) * bones + 25) * 12);
    // The shaft lies nearly along y. Only the part clear of the quiver shows.
    const length = (i: number) => Math.hypot(row(i)[1], row(i)[5], row(i)[9]);
    const reach = unit === 'barbarian-archer' ? 6 : 4, nock = 12;
    const loose = Math.floor(0.35 * (strike.count - 1)) + 1;
    for (let i = 0; i < strike.count; i++) {
      if (i < reach || i > loose) expect(length(i), `row ${i}`).toBeLessThan(0.01);
      else if (i < nock) expect(length(i), `row ${i}`).toBeGreaterThan(length(i - 1));
      else expect(length(i), `row ${i}`).toBeCloseTo(1, 3);
    }
  });
});
