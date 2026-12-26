import { expect, it, vi } from 'vitest';
import { burntBy } from './cityOrigin';
import { drawTownFires, townFiresBox } from './combatFxDraw';

const brush = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
vi.stubGlobal('document', { createElement: () => ({ getContext: () => brush }) });

/** Where on the map, from the town's middle, a damaged town asks for its smoke and its fires. */
function places(damage: number) {
  const asked: [number, number][] = [];
  const ctx = new Proxy({}, { get: () => () => {}, set: () => true });
  drawTownFires(ctx as unknown as CanvasRenderingContext2D, damage, 4 * 97 + 5, 0, 40, (dx, dy) => { asked.push([dx, dy]); return { x: 500 - dy, y: 300 + dx }; });
  // A place's own spot comes first, then its fires close round it.
  return asked.reduce<[number, number][][]>((all, p) => {
    if (all.length && Math.hypot(p[0] - all.at(-1)![0][0], p[1] - all.at(-1)![0][1]) < 4.6) all.at(-1)!.push(p); else all.push([p]);
    return all;
  }, []);
}

it('sets its fires on the places the 3D board blackens', () => {
  const all = places(1);
  expect(all).toHaveLength(3);
  for (const [[dx, dy], ...fires] of all) {
    expect(Math.abs(dx)).toBeLessThanOrEqual(14.4); expect(dy).toBeGreaterThanOrEqual(-0.3 * 16.4); expect(dy).toBeLessThanOrEqual(0.7 * 16.4);
    expect(fires.length).toBeGreaterThan(0);
  }
});

it('burns at as many places as the board is told of', () => {
  for (const damage of [0, 0.01, 0.1, 0.36, 0.45, 0.6, 0.99, 1]) {
    const burnt = burntBy(200 - 200 * damage, 200), all = places(damage);
    expect(all.filter((p) => p.length > 1)).toHaveLength(Math.max(0, burnt - 1));
    if (burnt === 1) expect(all).toHaveLength(1);
  }
});

it('keeps inside the box that a clipped frame repaints', () => {
  for (const zoom of [0.4, 0.62, 1.25, 2.4]) for (let city = 0; city < 40; city++) for (let t = 0; t < 9000; t += 450) {
    const at = { x: 500, y: 400 }, box = townFiresBox(at, 36 * zoom), drawn: number[][] = [];
    const ctx = new Proxy({}, { get: (_, name) => (_sprite: unknown, ...to: number[]) => { if (name === 'drawImage') drawn.push(to); }, set: () => true });
    drawTownFires(ctx as unknown as CanvasRenderingContext2D, 1, city * 97 + 5, t, 36 * zoom, (dx, dy) => ({ x: at.x + dx * zoom, y: at.y + dy * zoom * 0.77 }));
    expect(drawn.length).toBeGreaterThan(20);
    const out = drawn.filter(([x, y, w, h]) => x < box.x || y < box.y || x + w > box.x + box.w || y + h > box.y + box.h);
    expect(out, `city ${city} at ${zoom}x`).toEqual([]);
  }
});
