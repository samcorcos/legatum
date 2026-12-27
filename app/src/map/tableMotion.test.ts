import { describe, expect, it } from 'vitest';
import { approach, Drifting, glideShare, Turning, Zooming } from './tableMotion';

describe('the moves of the 3D table', () => {
  it('a number on its way never passes its goal, however its goal moves and however fast it goes', () => {
    for (const rate of [12, 32, 50]) for (const speed of [-900, 0, 40, 900]) {
      let m = { at: 0, speed }, to = 10;
      for (let i = 0; i < 200; i++) {
        if (i === 7) to = 4;
        if (i === 12) to = 30;
        const before = m.at;
        m = approach(m, to, rate, [0.004, 0.016, 0.05][i % 3]);
        expect(Math.sign(to - before) * (to - m.at)).toBeGreaterThanOrEqual(-1e-9);
        expect(Math.abs(to - m.at)).toBeLessThanOrEqual(Math.abs(to - before) + 1e-9);
      }
      expect(m.at).toBeCloseTo(30, 6);
    }
  });
  it('gets as far in the same time at any frame rate', () => {
    const after = (fps: number) => { let m = { at: 0, speed: 0 }; for (let i = 0; i < fps / 5; i++) m = approach(m, 1, 12, 1 / fps); return m.at; };
    expect(after(60)).toBeCloseTo(after(120), 9);
    expect(after(60)).toBeCloseTo(after(30), 9);
    const drift = (fps: number) => { const d = new Drifting(0); let far = 0; for (let i = 1; i <= fps / 5; i++) far += d.step([{ x: 1, y: 0, from: 0, until: Infinity }], i * 1000 / fps).x; return far; };
    expect(drift(60)).toBeCloseTo(drift(120), 6);
  });
  it('a key counts for as long as it was held, however long the frames are', () => {
    const far = (ms: number) => { const d = new Drifting(0), keys = [{ x: 1, y: 0, from: 5, until: 45 }, { x: 0, y: -1, from: 20, until: 60 }], sum = { x: 0, y: 0 }; for (let t = ms; t <= 400; t += ms) { const by = d.step(keys, t); sum.x += by.x; sum.y += by.y; } return sum; };
    for (const ms of [8, 50, 100]) { expect(far(ms).x).toBeCloseTo(far(1).x, 6); expect(far(ms).y).toBeCloseTo(far(1).y, 6); }
    expect(far(100).x).toBeCloseTo(-far(100).y, 2);
  });
  it('a glide sets off softly on the table and at full speed on the flat map, and both arrive', () => {
    for (const table of [true, false]) { expect(glideShare(0, table)).toBe(0); expect(glideShare(1, table)).toBe(1); }
    expect(glideShare(0.02, true)).toBeLessThan(glideShare(0.02, false) / 5);
    for (let k = 0; k < 1; k += 0.01) expect(glideShare(k + 0.01, true)).toBeGreaterThan(glideShare(k, true));
    // As far by half time, so that nothing takes longer.
    expect(glideShare(0.5, true)).toBeGreaterThan(0.84);
  });
  it('turns the shorter way round and ends on the very stance asked for', () => {
    const to = { lean: 50, turn: -170 }, way = new Turning({ lean: 50, turn: 170 }, 0);
    way.toward(false);
    const first = way.step(to, 50);
    expect(first.turn).toBeGreaterThan(170); expect(first.turn).toBeLessThan(190);
    expect(way.step(to, 3000)).toBe(to);
  });
  it('keeps its speed when the pointer moves on during a zoom', () => {
    const at = { x: 0, y: 0 }, ground = { x: 0, y: 0, z: 0 }, a = new Zooming(1, ground, at, 0);
    a.toward(2, false);
    const zoom = a.step(40), b = new Zooming(zoom, ground, { x: 9, y: 0 }, 40, a);
    b.toward(2, false);
    expect(b.step(56)).toBeCloseTo(a.step(56), 9);
  });
});
