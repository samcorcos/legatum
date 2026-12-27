import { expect, it, vi } from 'vitest';
import type { CombatPlan, FxShot, Pt, ShotKind } from './combatFx';
import type { UnitView } from '../types';

const brush = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
vi.stubGlobal('document', { createElement: () => ({ getContext: () => brush }) });
vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} });
vi.mock('../unitArt', async (real) => ({ ...await real<object>(), airPlanImage: () => ({ naturalWidth: 100, naturalHeight: 60 }) }));
const { drawTableFx } = await import('./combatFxTable');

const KINDS: ShotKind[] = ['arrows', 'bolts', 'shot', 'stone', 'ball', 'shell', 'rocket', 'drone', 'bombs'];
const shot = (kind: ShotKind, at: Partial<FxShot> = {}): FxShot => ({ kind, from: { x: 100, y: 200 }, to: { x: 260, y: 200 }, launch: 1000, flight: 700, hit: true, city: false, atCity: false, target: 2, shooter: 1, seed: 7, ...at });
const plan = (over: Partial<CombatPlan>): CombatPlan => ({ volley: 0, stepMs: 400, total: 9000, shots: [], clashes: [], deaths: [], captures: [], loots: [], intercepts: [], wallBars: new Map(), breaches: [], moves: new Map(), ghosts: [], cueDelay: new Map(), hp: new Map(), ...over } as unknown as CombatPlan);
const everything = () => plan({
  shots: KINDS.map((k, i) => shot(k, { seed: i * 31, atCity: i % 2 === 0, city: i % 3 === 0 })),
  clashes: [{ attacker: 1, defender: 2, from: { x: 100, y: 200 }, to: { x: 160, y: 200 }, t: 1600, lunge: true, mounted: true, guns: true, atCity: false, hit: true, seed: 3 }],
  deaths: [{ unit: { id: 2 } as UnitView, t: 1700, seed: 9 }],
  captures: [{ city: 5, at: { x: 260, y: 200 }, t: 1800, owner: 1, razed: false, orderedRaze: false }],
  loots: [{ city: 5, at: { x: 260, y: 200 }, to: { x: 320, y: 200 }, t: 1900, gold: 20, seed: 4 }],
  breaches: [{ city: 5, at: { x: 260, y: 200 }, t: 1800 }],
});

/** Every call that `drawTableFx` makes at `t`, with the opacity and the line colour it is made with. */
function calls(p: CombatPlan, t: number, over: { plates?: { x: number; y: number; w: number; h: number }[]; far?: boolean; wet?: boolean } = {}) {
  const state: Record<string, unknown> = { globalAlpha: 1 }, out: { name: string; args: number[]; alpha: number; stroke: unknown }[] = [];
  const ctx = new Proxy({}, {
    get: (_, name: string) => (...args: number[]) => { out.push({ name, args, alpha: state.globalAlpha as number, stroke: state.strokeStyle }); return { width: 10 }; },
    set: (_, name: string, to) => { state[name] = to; return true; },
  });
  const flat = (q: Pt) => ({ x: q.x, y: q.y * 0.77 });
  drawTableFx(ctx as unknown as CanvasRenderingContext2D, p, t, {
    toScreen: flat, up: (q, rise) => ({ x: q.x, y: q.y * 0.77 - rise * 0.64 }), ground: () => over.wet ? 'water' : 'earth', plates: over.plates ?? [],
    hexPx: over.far ? 12 : 45, far: over.far ?? false, w: 1440, h: 900, colorOf: () => '#123456', cityGround: () => ({ x: 260, y: 170 }),
  }, () => ({ x: 260, y: 200 }));
  return out;
}

it('draws no ring, spike or outline', () => {
  for (const far of [false, true]) for (let t = 0; t < 5000; t += 40) {
    const names = new Set(calls(everything(), t, { far }).filter((c) => c.name !== 'strokeText').map((c) => c.name));
    for (const mark of ['arc', 'ellipse', 'rect']) expect(names.has(mark), `${mark} at ${t}`).toBe(false);
  }
});

it('shows every kind of missile on its way, near and far', () => {
  for (const kind of KINDS) {
    expect(calls(plan({ shots: [shot(kind)] }), 1350).some((c) => c.name === 'drawImage' || c.name === 'stroke'), kind).toBe(true);
    expect(calls(plan({ shots: [shot(kind)] }), 1350, { far: true }).some((c) => c.name === 'drawImage'), kind).toBe(true);
  }
});

it('keeps smoke, light and earth off the plates of the towns', () => {
  const plates = [{ x: 200, y: 80, w: 130, h: 34 }];
  let near = 0;
  // Without the aircraft and the missiles themselves, which may cross a plate.
  const p = { ...everything(), shots: [] as FxShot[], loots: [] };
  for (let t = 1500; t < 4000; t += 30) for (const c of calls(p, t, { plates })) {
    if (c.name !== 'drawImage') continue;
    const [, x, y, w, h] = c.args, mx = x + w / 2, my = y + h / 2;
    if (mx > 200 && mx < 330 && my > 80 && my < 114) near++;
  }
  expect(near).toBe(0);
  const free = (at: number) => calls(p, at).filter((c) => c.name === 'drawImage').length;
  expect(free(1900)).toBeGreaterThan(5);
});

it('leaves the struck piece in sight: no puff or flash is wider than its hex', () => {
  for (let t = 900; t < 4000; t += 30) for (const c of calls({ ...everything(), captures: [] }, t)) {
    // The aircraft itself is drawn turned, about its own middle.
    if (c.name === 'drawImage' && c.args[1] > 0) expect(c.args[3]).toBeLessThan(45 * Math.sqrt(3));
  }
});

it('thins the smoke when many blows land on one hex', () => {
  // The puffs alone, not the small lumps of earth.
  const thickest = (n: number) => { const all = calls(plan({ shots: Array.from({ length: n }, (_, i) => shot('stone', { seed: 7, launch: 1000 - i })) }), 1900).filter((c) => c.name === 'drawImage' && c.args[3] > 12); return all.reduce((sum, c) => sum + c.alpha, 0) / n; };
  expect(thickest(5)).toBeLessThan(thickest(1) * 0.85);
});

it('flashes only where powder goes off, also from far away', () => {
  // The flash is the one sprite that a hit adds to a miss.
  const drawn = (kind: ShotKind, hit: boolean) => calls(plan({ shots: [shot(kind, { hit })] }), 1720, { far: true }).filter((c) => c.name === 'drawImage').length;
  for (const kind of ['arrows', 'bolts'] as const) expect(drawn(kind, true), kind).toBe(drawn(kind, false));
  expect(drawn('shell', true)).toBeGreaterThan(drawn('shell', false));
});
