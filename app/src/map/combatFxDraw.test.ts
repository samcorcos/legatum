import { expect, it, vi } from 'vitest';
import type { CombatPlan, FxShot, Pt, ShotKind } from './combatFx';

const brush = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
vi.stubGlobal('document', { createElement: () => ({ getContext: () => brush }) });
vi.mock('../unitArt', async (real) => ({ ...await real<object>(), airPlanImage: () => ({ naturalWidth: 100, naturalHeight: 60 }) }));
/** Every line laid into the strokes that missiles in flight share. */
let laid = 0;
vi.stubGlobal('Path2D', class { moveTo() { laid++; } lineTo() { laid++; } quadraticCurveTo() { laid++; } closePath() {} });
const { drawCombatFx } = await import('./combatFxDraw');

const GROUND: ShotKind[] = ['arrows', 'bolts', 'shot', 'stone', 'ball', 'shell', 'rocket', 'drone'];
const LAUNCH = 1000, HIT = 1700;
const shot = (kind: ShotKind, over: Partial<FxShot> = {}): FxShot => ({ kind, from: { x: 100, y: 200 }, to: { x: 260, y: 200 }, launch: LAUNCH, flight: HIT - LAUNCH, hit: true, city: false, atCity: false, target: 2, shooter: 1, seed: 7, ...over });

/** What the 2D map draws of one shot at `t`: each mark with its place. The strokes that missiles share are counted by what is in them. */
function marks(s: FxShot, t: number, far: boolean): string[] {
  const out: string[] = [];
  laid = 0;
  const ctx = new Proxy({}, {
    get: (_, name: string) => (...args: unknown[]) => { if (['arc', 'ellipse', 'moveTo', 'lineTo', 'drawImage'].includes(name)) out.push(`${name} ${args.filter((a) => typeof a === 'number').join(' ')}`); },
    set: () => true,
  });
  const plan = { shots: [s], clashes: [], deaths: [], captures: [], loots: [], intercepts: [], breaches: [], stepMs: 400 } as unknown as CombatPlan;
  drawCombatFx(ctx as unknown as CanvasRenderingContext2D, plan, t, { toScreen: (p: Pt) => p, hexPx: far ? 12 : 45, far, w: 1440, h: 900, colorOf: () => '#123456' }, () => s.to);
  return laid ? [...out, `in flight ${laid}`] : out;
}
const times = (from: number, to: number) => Array.from({ length: Math.ceil((to - from) / 20) }, (_, i) => from + i * 20);

for (const far of [false, true]) {
  const where = far ? 'zoomed out' : 'near';

  it.each(GROUND)(`%s from an unseen shooter shows nothing before it lands, and then the hit (${where})`, (kind) => {
    for (const atCity of [false, true]) {
      const s = shot(kind, { atCity, unseen: true });
      for (const t of times(LAUNCH - 50, HIT)) expect(marks(s, t, far), `${t}`).toEqual([]);
      expect(marks(s, HIT + 60, far).length).toBeGreaterThan(0);
      // The hit is the one a seen shot has, without the shafts left standing or the smoke still in the air.
      for (const t of times(HIT, HIT + 1000)) {
        const seen = marks(shot(kind, { atCity }), t, far);
        for (const mark of marks(s, t, far)) expect(seen, `${t}`).toContain(mark);
      }
    }
  });

  it.each([...GROUND, 'bombs' as const])(`%s from a unit, a city or an aircraft in sight shows on its way (${where})`, (kind) => {
    for (const city of [false, true]) for (const t of [LAUNCH + 200, LAUNCH + 400]) expect(marks(shot(kind, { city }), t, far).length, `${t}`).toBeGreaterThan(0);
  });
}
