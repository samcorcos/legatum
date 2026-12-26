import { expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { worldOf, type MomentPlan } from './momentFx';
import { drawMomentGround, type MomentView } from './momentFxDraw';

type Pt = { x: number; y: number };
const flat = (p: Pt) => ({ x: 3 * p.x - 40, y: 3 * p.y + 25 });
/** Leaned and turned: a map unit north and one east are neither upright nor equally long on screen, and height goes up. */
const leaned = (p: Pt, rise = 0) => ({ x: 2.6 * p.x - 1.5 * p.y + 90, y: p.x + 1.8 * p.y - 2 * rise - 30 });

/** The outline of whatever is filled for these moments, in screen space. */
function drawn(plan: Partial<MomentPlan>, t: number, table: boolean): Pt[] {
  const at: Pt[] = [], put = (x: number, y: number) => at.push({ x, y });
  const ctx = new Proxy({ moveTo: put, lineTo: put, createLinearGradient: () => ({ addColorStop() {} }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
  const view = { toScreen: table ? leaned : flat, table, hexPx: 3 * HEX_SIZE, zoom: 3, dpr: 1, colorOf: () => '#345', city: () => ({ population: 5, owner: 0, ring: 'medieval-walls' }) };
  drawMomentGround(ctx as unknown as CanvasRenderingContext2D, { tiles: [], walls: [], ...plan } as unknown as MomentPlan, t, view as unknown as MomentView);
  return at;
}

it.each([true, false])('fills just the hex that changes hands, on the table: %s', (table) => {
  const hex = { q: 4, r: 3 }, c = worldOf(hex), to = table ? leaned : flat;
  const at = drawn({ tiles: [{ tile: 0, hex, from: null, to: 1, t: 1000, origin: { q: 5, r: 3 }, seed: 1 }] }, 1200, table);
  expect(at).toHaveLength(6);
  at.forEach((p, i) => {
    const a = Math.PI * (2 * i - 1) / 6, corner = to({ x: c.x + Math.cos(a) * HEX_SIZE, y: c.y + Math.sin(a) * HEX_SIZE });
    expect(p.x).toBeCloseTo(corner.x, 6); expect(p.y).toBeCloseTo(corner.y, 6);
  });
});

it('runs the light of new Walls round the solid ring, from its foot to its top', () => {
  const hex = { q: 4, r: 3 }, c = worldOf(hex);
  const at = drawn({ walls: [{ city: 1, at: hex, fromHp: 0, toHp: 50, tile: 0, t: 1000 }] }, 1750, true);
  expect(at).toHaveLength(144);
  for (const p of at) {
    // Undone for each height: somewhere between the foot and the top, the point lies on the ring.
    const off = [0, 2.2].map((rise) => { const x = p.x - 90, y = p.y + 30 + 2 * rise, d = 2.6 * 1.8 + 1.5; return Math.hypot((1.8 * x + 1.5 * y) / d - c.x, (2.6 * y - x) / d - c.y) - 20.2; });
    expect(Math.min(...off.map(Math.abs), off[0]! * off[1]! < 0 ? 0 : 9)).toBeLessThan(0.9);
  }
});
