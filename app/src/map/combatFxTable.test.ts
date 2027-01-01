import sizes from '../../../crates/render/unitScale.json';
import { expect, it, vi } from 'vitest';
import type { CombatPlan, FxIntercept, FxShot, Pt, ShotKind } from './combatFx';
import type { Ground, TableView } from './combatFxTable';
import type { PlayerView, UnitKind, UnitView } from '../types';
import { attacksInMelee, landMilitary, unitEraTier, UNIT_KINDS } from '../data';
import { clashStart, shotStart, weaponSpot, type HandStrike, type Missile } from './tableMarks';

const brush = new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true });
vi.stubGlobal('document', { createElement: () => ({ getContext: () => brush }) });
/** Every sprite drawn, by the key it is kept under. */
const keys = new Map<unknown, string>();
vi.mock('./combatFxDraw', async (real) => {
  const all = await real<typeof import('./combatFxDraw')>();
  return { ...all, cachedSprite: (key: string, paint: (g: CanvasRenderingContext2D) => void) => { const made = all.cachedSprite(key, paint); keys.set(made, key); return made; } };
});
vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} rect() {} });
vi.mock('../unitArt', async (real) => ({ ...await real<object>(), airPlanImage: () => ({ naturalWidth: 100, naturalHeight: 60 }) }));
const { drawTableFx } = await import('./combatFxTable');
const { rnd, INTERCEPT_FALL_MS } = await import('./combatFx');
const { MACHINES } = await import('./unitPoses');
const { AFLOAT, STONE } = await import('./gunKind');

const hull = (high: number, pack: keyof typeof sizes) => high * sizes[pack] - 2.772 * (sizes[pack] - 1) - (pack === 'unit-drones' ? 0 : 2.772);
/** The middle of a shield on screen, for whoever stands at y = 200. */
const SHIELD_AT = 200 * 0.77 - (20 - STONE) * 0.64;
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

type Plane = { solid: boolean; share: number; at: Pt | null };
/** Every call that `drawTableFx` makes at `t`, with the opacity and the line colour it is made with. */
function calls(p: CombatPlan, t: number, over: { visibleShooter?: TableView['visibleShooter']; defender?: Pt & { kind?: UnitKind }; previousT?: number; reducedMotion?: boolean; badges?: TableView['badges']; plates?: { x: number; y: number; w: number; h: number }[]; far?: boolean; wet?: boolean; hexPx?: number; ground?: (p: Pt) => Ground; muzzle?: Pt & { tail?: boolean; strike?: HandStrike; turn?: number; rear?: Pt; missile?: Missile }; plane?: Plane | TableView['plane'] } = {}) {
  const state: Record<string, unknown> = { globalAlpha: 1 }, out: { name: string; args: number[]; alpha: number; stroke: unknown }[] = [];
  const ctx = new Proxy({}, {
    get: (_, name: string) => (...args: number[]) => { out.push({ name, args, alpha: state.globalAlpha as number, stroke: state.strokeStyle }); return { width: 10 }; },
    set: (_, name: string, to) => { state[name] = to; return true; },
  });
  const flat = (q: Pt) => ({ x: q.x, y: q.y * 0.77 });
  drawTableFx(ctx as unknown as CanvasRenderingContext2D, p, t, {
    visibleShooter: over.visibleShooter, defender: () => over.defender ?? null, previousT: over.previousT, reducedMotion: over.reducedMotion, badges: over.badges, toScreen: flat, up: (q, rise) => ({ x: q.x, y: q.y * 0.77 - rise * 0.64 }), ground: over.ground ?? (() => over.wet ? 'water' : 'earth'), plates: over.plates ?? [],
    hexPx: over.hexPx ?? (over.far ? 12 : 45), far: over.far ?? false, w: 1440, h: 900, colorOf: () => '#123456', cityGround: () => ({ x: 260, y: 170 }), muzzle: () => over.muzzle ?? null, ...(over.plane && { plane: typeof over.plane === 'function' ? over.plane : () => over.plane as Plane }),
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

/** The kinds of sprite drawn between two moments. */
function sprites(p: CombatPlan, t0: number, t1: number, over: Parameters<typeof calls>[2] = {}) {
  const out = new Set<string>();
  for (let t = t0; t <= t1; t += 15) for (const c of calls(p, t, over)) if (c.name === 'drawImage') out.add((keys.get(c.args[0]) ?? '').replace(/^table-/, '').replace(/\d$/, ''));
  return out;
}
const clash = (at: Partial<CombatPlan['clashes'][number]> = {}) => plan({ clashes: [{ ...everything().clashes[0]!, guns: false, ...at }] });

it('keeps its sprites apart from those of the 2D map', () => {
  for (const wet of [false, true]) for (const far of [false, true]) for (let t = 900; t < 5000; t += 60) calls(everything(), t, { wet, far });
  expect(keys.size).toBeGreaterThan(20);
  for (const key of keys.values()) expect(key).toMatch(/^table-/);
});

it('flashes only where powder goes off, near and far', () => {
  for (const far of [false, true]) {
    for (const kind of KINDS) expect(sprites(plan({ shots: [shot(kind)] }), 1690, 1900, { far }).has('glow'), `${kind}, far ${far}`).toBe(['shell', 'rocket', 'drone', 'bombs'].includes(kind));
    expect(sprites(clash(), 1600, 1800, { far }).has('glow'), `swords, far ${far}`).toBe(false);
    expect(sprites(clash({ armour: true }), 1600, 1800, { far }).has('glow'), `tanks, far ${far}`).toBe(true);
  }
});

it('stays within a hex from far away, down to the whole world in one view', () => {
  for (const hexPx of [4, 10, 21]) for (const wet of [false, true]) for (let t = 900; t < 4000; t += 30) for (const c of calls(everything(), t, { far: true, hexPx, wet })) {
    if (c.name === 'drawImage' && keys.get(c.args[0]) !== 'table-ball') expect(c.args[3], `${keys.get(c.args[0])} at ${hexPx}`).toBeLessThan(hexPx * Math.sqrt(3));
  }
});

it('shows a blow from far away in a wave of dust wider than its hex is high, and leaves the piece in sight', () => {
  // 0.3 s after it lands. The piece stands on (260, 154) on the screen.
  const hexPx = 21, dust = calls(plan({ shots: [shot('arrows')] }), 2000, { far: true, hexPx }).filter((c) => c.name === 'drawImage' && keys.get(c.args[0])!.startsWith('table-air'));
  expect(new Set(dust.map((c) => keys.get(c.args[0])!.replace(/\d$/, '')))).toEqual(new Set(['table-air-sunlit']));
  const left = Math.min(...dust.map((c) => c.args[1]!)), right = Math.max(...dust.map((c) => c.args[1]! + c.args[3]!));
  expect(right - left).toBeGreaterThan(hexPx * 1.4);
  for (const c of dust) if (Math.abs(c.args[1]! + c.args[3]! / 2 - 260) < hexPx * 0.3) expect(c.args[2]).toBeGreaterThan(154 - hexPx * 0.6);
});

/** Both ends of every arrow or bolt seen from far away at `t`, out of a weapon beside the middle of its hex. */
const farShafts = (kind: 'arrows' | 'bolts', t: number, hexPx: number, to: number, muzzle?: Pt & { tail?: boolean }) => {
  const all = calls(plan({ shots: [shot(kind, { to: { x: to, y: 200 } })] }), t, { far: true, hexPx, muzzle });
  return all.flatMap((c, i) => {
    if (c.name !== 'drawImage' || keys.get(c.args[0]) !== `table-${kind}`) return [];
    const back = (name: string) => all.slice(0, i).reverse().find((o) => o.name === name)!.args as number[], [x, y] = back('translate') as [number, number], turn = back('rotate')[0]!, long = c.args[3]!;
    const at = (share: number) => ({ x: x + Math.cos(turn) * long * share, y: y + Math.sin(turn) * long * share });
    return [{ feathers: at(-0.5), point: at(0.45) }];
  });
};

it('lets each arrow and bolt go from the weapon itself from far away too, by its point or its feathers', () => {
  for (const kind of ['arrows', 'bolts'] as const) for (const hexPx of [11, 21.6]) for (const to of [260, -60]) for (const tail of [false, true]) for (const j of [0, 1, 2]) {
    const muzzle = { x: 113, y: 131, tail }, what = `${kind} ${j} at ${hexPx}, to ${to}, by its ${tail ? 'feathers' : 'point'}`;
    // Each has a release of its own: one more is in the air at every one.
    const shafts = farShafts(kind, 1000 + j * 0.07 * 700 + 1e-6, hexPx, to, muzzle), end = shafts.at(-1)![tail ? 'feathers' : 'point'];
    expect(shafts.length, what).toBe(j + 1);
    expect(Math.abs(end.x - muzzle.x), `${what}, across`).toBeLessThan(hexPx * 0.05);
    expect(Math.abs(end.y - muzzle.y), `${what}, up and down`).toBeLessThan(hexPx * 0.05);
  }
});

it('spreads a far volley on its way, and lands it in the same places however it was let go', () => {
  const apart = (t: number, muzzle?: Pt & { tail?: boolean }) => { const at = farShafts('arrows', t, 21.6, 260, muzzle); return at.map((s) => s.point); };
  const [held, tail, none] = [{ x: 113, y: 131, tail: false }, { x: 113, y: 131, tail: true }, undefined].map((m) => apart(1698, m));
  expect(held!.length).toBe(3);
  for (const [i, p] of held!.entries()) {
    // The two behind still have a seventh of the way to go at most.
    expect(Math.hypot(p.x - tail![i]!.x, p.y - tail![i]!.y)).toBeLessThan(21.6 * 0.15);
    if (i === 0) expect(Math.hypot(p.x - none![i]!.x, p.y - none![i]!.y)).toBeLessThan(21.6 * 0.05);
  }
});

it('sends a ball off from the weapon from far away too', () => {
  const ball = (t: number, muzzle?: Pt) => calls(plan({ shots: [shot('ball')] }), t, { far: true, hexPx: 21.6, muzzle }).filter((c) => keys.get(c.args[0]) === 'table-ball').map((c) => ({ x: c.args[1]! + c.args[3]! / 2, y: c.args[2]! + c.args[4]! / 2 }));
  expect(ball(1000, { x: 113, y: 131 })).toEqual([{ x: expect.closeTo(113, 6), y: expect.closeTo(131, 6) }]);
});

it('throws up the ground of what is struck, and the dust of the approach from the ground it crosses', () => {
  const ground = (p: Pt): Ground => p.x < 130 ? 'sand' : 'snow';
  const tank = sprites(clash({ armour: true, mounted: false }), 1600, 1700, { ground });
  expect(tank.has('air-snow')).toBe(true);
  expect(tank.has('air-sand') || tank.has('lump-sand')).toBe(false);
  expect(sprites(clash(), 1450, 1560, { ground })).toEqual(new Set(['air-sand']));
  expect(sprites(clash(), 1600, 1700, { ground, far: true })).toEqual(new Set(['air-snow', 'shadow']));
});

it('raises dust at the landing pose on both fall clocks', () => {
  for (const kind of ['Spearman', 'Cuirassier', 'Tank']) {
    for (const atContact of [true, undefined] as const) {
      const p = plan({ solid: true, deaths: [{ unit: { id: 2, kind } as UnitView, t: 1700, seed: 9, atContact }] });
      const delay = kind === 'Tank' ? (atContact ? 164 : 260) : (atContact ? 340 : 430);
      const dust = (dt: number) => sprites(p, 1700 + dt, 1700 + dt).has('air-earth');
      expect(dust(delay - 1)).toBe(false);
      expect(dust(delay + 1)).toBe(true);
    }
  }
});

it('tells a fallen man, a burning machine and a sinking boat apart, near and far', () => {
  const lost = (kind: string, over: Parameters<typeof calls>[2]) => sprites(plan({ deaths: [{ unit: { id: 2, kind } as UnitView, t: 1700, seed: 9 }] }), 1700, 2600, over);
  for (const far of [false, true]) {
    for (const kind of ['FieldCannon', 'Tank']) expect(lost(kind, { far }).has('air-soot'), kind).toBe(true);
    expect([...lost('Spearman', { far })].filter((k) => k.startsWith('air'))).toEqual([far ? 'air-smoke' : 'air-earth']);
    for (const kind of ['Spearman', 'FieldCannon', 'Tank']) expect([...lost(kind, { far, wet: true })].filter((k) => k.startsWith('air')), kind).toEqual(['air-water']);
  }
});

/** What is drawn `ms` after a machine is lost at (260, 154) on screen. */
const pyre = (kind: string, ms: number, lost = 1, seed = 9) => calls(plan({ solid: true, deaths: Array.from({ length: lost }, (_, i) => ({ unit: { id: 2 + i, kind } as UnitView, t: 1700, seed: seed + i * 31 })) }), 1700 + ms).filter((c) => c.name === 'drawImage');
const puffs = (of: ReturnType<typeof pyre>, tone: string) => of.filter((c) => keys.get(c.args[0])?.startsWith(tone) && c.alpha > 0.15).map((c) => ({ left: c.args[1]!, right: c.args[1]! + c.args[3]!, y: c.args[2]! + c.args[4]! / 2 }));

it('blows a machine up past its base with torn metal, and raises a column of smoke over its own hex', () => {
  // A hex is 78 wide here, its base about 52, at 154 down.
  for (const seed of [1, 9, 40, 77]) {
    const fire = puffs(pyre('Tank', 150, 1, seed), 'table-air-fire');
    expect(Math.min(...fire.map((p) => p.left)), `${seed}`).toBeLessThan(260 - 32);
    expect(Math.max(...fire.map((p) => p.right)), `${seed}`).toBeGreaterThan(260 + 32);
    for (const kind of MACHINES) {
      const at = `${kind} ${seed}`;
      expect(pyre(kind, 100, 1, seed).some((c) => keys.get(c.args[0])?.includes('metal')), at).toBe(true);
      // The smoke is all over the middle of the base, which leaves the usual place of "Destroyed" below it free. Even a gun's is wider than the base.
      const dark = puffs(pyre(kind, 800, 1, seed), 'table-air-soot');
      expect(Math.max(...dark.map((p) => p.y)), at).toBeLessThan(154);
      const middles = dark.map((p) => (p.left + p.right) / 2), wide = Math.max(...dark.map((p) => p.right)) - Math.min(...dark.map((p) => p.left));
      expect(wide, at).toBeGreaterThan(52);
      // It stays over its own hex.
      for (const x of middles) expect(Math.abs(x - 260), at).toBeLessThan(39 + 6);
    }
  }
});

it('burns every machine from its loss on, and has cleared the air soon after the word is gone', () => {
  // A turn never waits for the smoke: combatFxPacing.test.ts holds a real plan to this.
  for (const kind of MACHINES) {
    expect(pyre(kind, 1), kind).not.toEqual([]);
    for (const ms of [200, 400, 600]) expect(puffs(pyre(kind, ms), 'table-air-fire'), `${kind} at ${ms}`).not.toEqual([]);
    expect(puffs(pyre(kind, 900), 'table-air-soot'), kind).not.toEqual([]);
    // The word "Destroyed" is gone 1140 ms after the loss, and the smoke with it but for a trace.
    for (const c of pyre(kind, 1140).filter((c) => keys.get(c.args[0])?.startsWith('table-air-soot'))) expect(c.alpha, kind).toBeLessThan(0.15);
    for (let ms = 1260; ms < 2000; ms += 20) expect(pyre(kind, ms), `${kind} at ${ms}`).toEqual([]);
  }
});

it('burns a rocket truck hardest, then leaves a flame small enough to see its wreck past', () => {
  const wide = (kind: string, ms: number) => { const fire = puffs(pyre(kind, ms), 'table-air-fire'); return Math.max(...fire.map((p) => p.right)) - Math.min(...fire.map((p) => p.left)); };
  expect(wide('RocketArtillery', 100)).toBeGreaterThan(wide('Tank', 100));
  // Its base is about 52 wide. The burst is over by 430 ms.
  for (const ms of [450, 550, 650]) expect(wide('RocketArtillery', ms), `${ms}`).toBeLessThan(26);
});

it('keeps the badge of a neighbour readable through the smoke of a lost machine', () => {
  const p = plan({ solid: true, deaths: [{ unit: { id: 2, kind: 'RocketArtillery' } as UnitView, t: 1700, seed: 9 }] });
  // On the hex behind, right in the column.
  const rect = { x: 250, y: 100, w: 20, h: 18 }, mid = { x: 260, y: 109 };
  /** How much of the badge's middle still shows, if each picture were solid out to two thirds of its half-width. */
  const shows = (t: number, badges: TableView['badges']) => calls(p, t, { badges }).filter((c) => c.name === 'drawImage' && c.args.length === 5)
    .filter(({ args: [, x, y, w, h] }) => Math.hypot(x! + w! / 2 - mid.x, y! + h! / 2 - mid.y) < Math.min(w!, h!) / 3).reduce((left, c) => left * (1 - c.alpha), 1);
  const times = Array.from({ length: 110 }, (_, i) => 1700 + i * 16);
  expect(Math.min(...times.map((t) => shows(t, [])))).toBeLessThan(0.2);
  expect(times.filter((t) => shows(t, [{ rect }]) < 0.6).length * 16).toBeLessThan(300);
});

it('thins the smoke when many machines are lost at once, and draws a bounded number of pictures for each', () => {
  const thick = (lost: number) => Math.max(...pyre('Tank', 700, lost).filter((c) => keys.get(c.args[0])?.startsWith('table-air-soot')).map((c) => c.alpha));
  expect(thick(6)).toBeLessThan(thick(1) * 0.7);
  for (let ms = 0; ms < 1800; ms += 25) expect(pyre('RocketArtillery', ms).length, `${ms}`).toBeLessThanOrEqual(75);
});

it('brings a gun shell to the visible stand, leaving city fire, rockets and unseen targets alone', () => {
  const x = (over: Partial<FxShot>, defender?: Pt) => {
    const all = calls(plan({ shots: [shot('shell', over)] }), 1699.999, { defender });
    const i = all.findIndex(c => keys.get(c.args[0]) === 'table-' + (over.kind ?? 'shell'));
    return all.slice(0, i).findLast(c => c.name === 'translate')!.args[0];
  };
  const stand = { x: 274, y: 200 };
  expect(x({}, stand)).toBeCloseTo(274 - 11.25);
  for (const keep of [{ city: true }, { hit: false }, { atCity: true }, { kind: 'rocket' as const }]) {
    expect(x(keep, stand)).toEqual(x(keep));
  }
  expect(x({})).toBeCloseTo(260 - 16.2);
});

it('draws a bounded number of small pictures for one blow, on a unit or on a town', () => {
  const most: Partial<Record<ShotKind, number>> = { bombs: 175, rocket: 100, shell: 72, drone: 55 };
  for (const kind of KINDS) for (const atCity of [false, true]) for (let seed = 0; seed < 6; seed++) for (let t = 1700; t < 1960; t += 25)
    expect(calls(plan({ shots: [shot(kind, { atCity, seed })] }), t).filter((c) => c.name === 'drawImage').length, `${kind}, town ${atCity}`).toBeLessThanOrEqual(most[kind] ?? 50);
});

it('keeps dark smoke for what burst or was lost, not for a tank that attacks', () => {
  const tank = sprites(clash({ armour: true }), 1300, 3000);
  expect(tank.has('air-smoke')).toBe(true);
  expect(tank.has('air-soot')).toBe(false);
});

it('starts each shaft along the held aim and lands the first on the hit clock', () => {
  for (const [kind, n, delay, gap, ink] of [['arrows', 9, 14, 16, 20], ['bolts', 5, 17, 25, 14]] as const) {
    const p = plan({ shots: [shot(kind)] }), muzzle = { x: 120, y: 120, rear: { x: 110, y: 125 } };
    const flight = (t: number) => calls(p, t, { muzzle }).filter(c => keys.get(c.args[0]) === 'table-' + kind);
    for (let j = 0; j < n; j++) {
      const t = 1000 + delay + j * gap, all = calls(p, t, { muzzle });
      expect(flight(t - 0.01)).toHaveLength(j);
      const sprite = flight(t);
      expect(sprite).toHaveLength(j + 1);
      const len = sprite[j]!.args[3]!;
      expect(len * 93 / 96).toBeCloseTo(ink);
      const [x, y] = all.findLast(c => c.name === 'translate')!.args, angle = all.findLast(c => c.name === 'rotate')!.args[0]!;
      expect(Math.abs(angle - Math.atan2(-5, 10))).toBeLessThan(5 * Math.PI / 180);
      expect(x! + Math.cos(angle) * len * 0.45).toBeCloseTo(muzzle.x);
      expect(y! + Math.sin(angle) * len * 0.45).toBeCloseTo(muzzle.y);
    }
    expect(flight(1679.999)).toHaveLength(n);
    expect(flight(1699.999)).toHaveLength(n === 9 ? 7 : 4);
    expect(flight(1700)).toHaveLength(n === 9 ? 6 : 3);
    expect(flight(1752)).toHaveLength(0);
    const badges = [{ rect: { x: 150, y: 100, w: 12, h: 12 } }];
    expect(calls(p, 1350, { muzzle, badges }).filter(c => c.name === 'clip')).toHaveLength(1);
  }
});

it('bends every shaft down and lands the volley within a frame before to two frames after the hit', () => {
  const view = { tiles: [{ terrain: 'Grassland' }] } as unknown as PlayerView;
  for (const kind of ['Archer', 'CompositeArcher', 'Crossbowman'] as const) {
    const start = shotStart(view, { kind, owner: 0 } as UnitView, 'Rome', 0, true);
    const bolt = kind === 'Crossbowman', sprite = bolt ? 'table-bolts' : 'table-arrows';
    for (const distance of [36, 72]) for (let i = 0; i < 6; i++) {
      const h = i * Math.PI / 3, length = distance * Math.sqrt(3), from = { x: 400, y: 300 };
      const to = { x: from.x + length * Math.cos(h), y: from.y + length * Math.sin(h) };
      const s = shot(bolt ? 'bolts' : 'arrows', { from, to, flight: bolt ? 440 : 680 }), p = plan({ shots: [s] });
      const project = (point: typeof start) => {
        const { x, y } = weaponSpot(from, s, point);
        return { x, y: y * 0.77 - point.high * 0.64 };
      };
      const muzzle = { ...project(start), rear: project(start.rear!) };
      // Recover the point from each painted shaft's centre and angle, in firing order.
      const heights = (dt: number) => {
        let y = 0, angle = 0;
        const result: number[] = [];
        for (const { name, args } of calls(p, s.launch + dt, { muzzle, hexPx: 36 })) {
          if (name === 'translate') y = args[1]!;
          if (name === 'rotate') angle = args[0]!;
          if (name === 'drawImage' && keys.get(args[0]) === sprite) result.push(y + Math.sin(angle) * args[3]! * 0.45);
        }
        return result;
      };
      const first = heights(150), middle = heights(250), last = heights(350);
      expect(first).toHaveLength(bolt ? 5 : 9);
      for (let j = 0; j < first.length; j++) expect(last[j]! - 2 * middle[j]! + first[j]!).toBeGreaterThanOrEqual(-1e-6);
      expect(heights(s.flight - 1000 / 30)).toHaveLength(first.length);
      expect(heights(s.flight + 2000 / 30)).toHaveLength(0);
    }
  }
});

it('flashes at the drone’s last position on a unit and leaves the debris on the ground', () => {
  const p = plan({ shots: [shot('drone')] });
  const centre = ({ args: [, x, y, w, h] }: ReturnType<typeof calls>[number]) => [x! + w! / 2, y! + h! / 2];
  const tip = centre(calls(p, 1699.999).findLast(c => c.name === 'drawImage')!);
  const flash = (p: CombatPlan) => centre(calls(p, 1700).find(c => keys.get(c.args[0])?.startsWith('table-glow'))!);
  const ground = plan({ shots: [shot('drone', { hit: false })] });
  for (const i of [0, 1]) expect(flash(p)[i]).toBeCloseTo(tip[i]!, 2);
  expect(flash(ground)).toEqual([260, expect.closeTo(154 - 45 * 0.12, 6)]);
  expect(flash(plan({ shots: [shot('drone', { atCity: true })] }))).toEqual(flash(ground));
  const debris = (p: CombatPlan) => calls(p, 1770).filter(c => c.name === 'drawImage' && !/fire|glow/.test(keys.get(c.args[0])!));
  expect(debris(p).length).toBeGreaterThan(10);
  expect(debris(p)).toEqual(debris(ground));
});

/** Both ends of the first arrow, its feathers and its point, and the way it points. */
function ends(t: number, hexPx: number, tail: boolean, to = 260) {
  const all = calls(plan({ shots: [shot('arrows', { to: { x: to, y: 200 } })] }), t, { hexPx, muzzle: { x: 120, y: 110, tail } });
  const i = all.findIndex((c) => c.name === 'drawImage' && keys.get(c.args[0]) === 'table-arrows'), long = all[i]!.args[3]!;
  const back = (name: string) => all.slice(0, i).reverse().find((c) => c.name === name)!.args;
  const [x, y] = back('translate') as [number, number], [turn] = back('rotate') as [number];
  const at = (share: number) => ({ x: x + Math.cos(turn) * long * share, y: y + Math.sin(turn) * long * share });
  return { feathers: at(-0.5), point: at(0.45), turn };
}

it('lets an arrow leave a raised bow by its feathers, at every size, and lands it where any other lands', () => {
  const from = (p: Pt) => Math.hypot(p.x - 120, p.y - 110);
  // The first of the volley is let go within 40 ms, and is in flight for 658 to 742.
  for (const hexPx of [30, 45, 86, 122, 173]) {
    const t = Array.from({ length: 41 }, (_, i) => 1000 + i).find((ms) => calls(plan({ shots: [shot('arrows')] }), ms, { hexPx }).some((c) => keys.get(c.args[0]) === 'table-arrows'))!;
    expect(from(ends(t + 1, hexPx, true).feathers)).toBeLessThan(hexPx * 0.06);
    expect(from(ends(t + 1, hexPx, false).point)).toBeLessThan(hexPx * 0.06);
    const late = [true, false].map((tail) => ends(t + 640, hexPx, tail).point);
    expect(Math.hypot(late[0]!.x - late[1]!.x, late[0]!.y - late[1]!.y)).toBeLessThan(hexPx * 0.06);
  }
});

it('points an arrow along its path at the very moment it leaves a raised bow, to the right and to the left', () => {
  const launch = 1000 + rnd(7, 10) * 40;
  for (const hexPx of [30, 86, 173]) for (const side of [1, -1]) {
    // Two hexes off, at every size.
    const to = 100 + side * hexPx * 2 * Math.sqrt(3);
    const now = ends(launch, hexPx, true, to), soon = ends(launch + 0.01, hexPx, true, to);
    expect(Math.hypot(now.feathers.x - 120, now.feathers.y - 110), `feathers ${side} ${hexPx}`).toBeLessThan(hexPx * 0.03);
    expect(Math.sign(now.point.x - now.feathers.x), `side ${side} ${hexPx}`).toBe(side);
    expect(now.point.y, `climbs ${side} ${hexPx}`).toBeLessThan(now.feathers.y);
    expect(Math.hypot(now.point.x - soon.point.x, now.point.y - soon.point.y), `steady ${side} ${hexPx}`).toBeLessThan(hexPx * 0.01);
  }
});

it('paints no sprite of an aircraft that is solid, and drops one set of bombs from it', () => {
  const images = (t: number, plane?: { solid: boolean; share: number; at: Pt | null }) => calls(plan({ shots: [shot('bombs', { craft: 'Bomber' })] }), t, { plane }).filter((c) => c.name === 'drawImage').length;
  const solid = { solid: true, share: 1, at: { x: 200, y: 90 } }, painted = { solid: false, share: 1, at: null };
  // Before the launch only the sprite and its shadow are there.
  expect([images(900), images(900, painted), images(900, solid)]).toEqual([2, 2, 0]);
  expect(images(1350, solid)).toBe(images(1350) - 2);
  expect(images(1350, solid)).toBeGreaterThan(0);
});

it('lets the bombs of a solid aircraft go where it is, and brings them down on the target', () => {
  const at = { x: 330, y: 20 }, p = plan({ shots: [shot('bombs', { craft: 'Bomber' })] }), s = p.shots[0];
  const bombs = (t: number, plane?: { solid: boolean; share: number; at: Pt }) => {
    const all = calls(p, t, { plane });
    return all.flatMap((c, i) => c.name === 'drawImage' && keys.get(c.args[0]) === 'table-bombs' ? [all.slice(0, i).findLast((q) => q.name === 'translate')!.args] : []);
  };
  const first = bombs(s.launch + 45, { solid: true, share: 1, at }), last = bombs(s.launch + s.flight * 0.93, { solid: true, share: 1, at });
  expect(first.length).toBeGreaterThan(0);
  expect(Math.hypot(first[0][0] - at.x, first[0][1] - at.y)).toBeLessThan(8);
  expect(Math.abs(last[0][0] - 260)).toBeLessThan(45);
});

it('lets no bomb be seen that fell from out of sight, and follows the others down', () => {
  const p = plan({ shots: [shot('bombs', { craft: 'Bomber' })] }), s = p.shots[0], at = { x: 260, y: 20 };
  for (const solid of [true, false]) for (const far of [false, true]) for (const k of [0.1, 0.5, 0.9]) {
    // The aircraft itself is out of sight by now.
    const falling = (share: number) => calls(p, s.launch + s.flight * k, { far, plane: (_, _w, t) => ({ solid, share: t <= s.launch ? share : 0, at: solid ? at : null }) }).filter((c) => (c.name === 'drawImage') && c.alpha > 0).length;
    expect(falling(1), `${solid} ${far} ${k}`).toBeGreaterThan(0);
    expect(falling(0), `${solid} ${far} ${k}`).toBe(0);
  }
});

it('drops one mark from a solid aircraft far out too', () => {
  const marks = (t: number, at?: Pt) => calls(plan({ shots: [shot('bombs', { craft: 'Bomber' })] }), t, { far: true, ...(at && { plane: { solid: true, share: 1, at } }) }).filter((c) => c.name === 'drawImage');
  expect(marks(1350, { x: 260, y: 20 }).length).toBe(marks(1350).length);
  expect(marks(1350, { x: 260, y: 20 }).length).toBeGreaterThan(0);
});

it('follows the solid aircraft of an interception with its smoke and fire, and paints neither of them', () => {
  const x = { striker: 'JetBomber', fighter: 'Fighter', strikerId: 1, fighterId: 2, strikerFrom: { x: 100, y: 200 }, base: { x: 420, y: 200 }, meet: { x: 300, y: 200 }, meetHex: { q: 4, r: 3 }, t0: 0, tMeet: 1500, tOut: 2450,
    strikerHit: true, fighterHit: false, strikerDown: true, fighterDown: false, strikerMine: true, fighterMine: false, seed: 5 } as FxIntercept;
  const draw = (t: number, plane?: { solid: boolean; share: number; at: Pt | null }) => calls(plan({ intercepts: [x] }), t, { plane });
  const count = (t: number, plane?: Parameters<typeof draw>[1]) => draw(t, plane).filter((c) => c.name === 'drawImage').length;
  // Before they meet nothing smokes or burns.
  expect([count(1450), count(1450, { solid: true, share: 1, at: { x: 5, y: 5 } })]).toEqual([4, 0]);
  const at = { x: -4000, y: -4000 }, streaks = draw(1560, { solid: true, share: 1, at }).filter((c) => c.name === 'lineTo');
  expect(streaks.length).toBeGreaterThan(0);
  for (const s of streaks) expect(Math.hypot(s.args[0] - at.x, s.args[1] - at.y)).toBeLessThan(60);
  // An aircraft that comes down in sight burns there, and one that comes down out of sight does not, whoever else goes down.
  const crash = (over: Partial<FxIntercept>, hidden: ('striker' | 'fighter')[]) => calls(plan({ intercepts: [{ ...x, ...over }] }), x.tOut + INTERCEPT_FALL_MS + 120, {
    plane: (_, which) => ({ solid: true, share: hidden.includes(which) ? 0 : 1, at }) }).filter((c) => c.name === 'drawImage').length;
  const both = { fighterDown: true }, one = crash({}, []);
  expect(one).toBeGreaterThan(5);
  expect(crash({}, ['striker'])).toBe(0);
  expect(crash({}, ['fighter'])).toBe(one);
  expect(crash(both, ['striker', 'fighter'])).toBe(0);
  for (const hidden of ['striker', 'fighter'] as const) {
    expect(crash(both, [hidden])).toBeGreaterThan(5);
    expect(crash(both, [hidden])).toBeLessThan(crash(both, []));
  }
  // Of a fight nobody here sees there is nothing at all, near and far: no smoke, no fire, no caption.
  const lost = { ...x, fighterDown: true }, all = (far: boolean, plane?: TableView['plane']) => {
    let n = 0;
    for (let t = 0; t < 6000; t += 60) n += calls(plan({ intercepts: [lost] }), t, { far, plane }).filter((c) => ['drawImage', 'fillText', 'lineTo'].includes(c.name) && c.alpha > 0).length;
    return n;
  };
  for (const solid of [true, false]) for (const far of [false, true]) {
    expect(all(far, () => ({ solid, share: 0, at }))).toBe(0);
    // Whoever saw them meet can read what came of it, also when both are gone from sight.
    const words = (share: number, at = x.meet) => calls(plan({ intercepts: [x] }), x.tOut + 500, { far, plane: (_, _w, t) => ({ solid, share: t <= x.tMeet ? share : 0, at }) }).filter((c) => c.name === 'fillText').length;
    expect(words(1)).toBeGreaterThan(0);
    expect(words(0)).toBe(0);
    if (solid && !far) expect(words(1, at)).toBe(0);
  }
  // What this seat may not see leaves no trace.
  expect(draw(1560, { solid: true, share: 0, at }).filter((c) => c.name === 'lineTo')).toEqual([]);
});

it('matches every gunpowder-era melee effect to the weapon used in its 3D strike', () => {
  const view = { tiles: [{ terrain: 'Grassland' }] } as unknown as PlayerView;
  const roster = UNIT_KINDS.filter(k => landMilitary(k) && attacksInMelee(k) && unitEraTier(k) >= 3);
  const weapons = Object.fromEntries(roster.map(kind => [kind, clashStart(view, { kind } as UnitView, 'Russia', 0).strike ?? 'gun']));
  expect(weapons).toEqual({
    Cavalry: 'cut', TrenchInfantry: 'thrust', Infantry: 'throw',
    Cuirassier: 'gun', Musketman: 'gun', Rifleman: 'gun', MechanisedInfantry: 'gun', HunterKiller: 'gun',
    EarlyTank: 'gun', Tank: 'gun', MainBattleTank: 'gun', AutonomousArmour: 'gun',
  });
  for (const kind of roster) {
    const { strike } = clashStart(view, { kind } as UnitView, 'Russia', 0);
    const muzzle = { x: 150, y: 120, strike }, p = clash({ guns: true, mounted: kind === 'Cavalry' });
    const marks = sprites(p, 1600, 2050, { muzzle });
    expect(marks.has('tongue'), kind).toBe(!strike);
    expect(marks.has('air-smoke'), kind).toBe(!strike);
    expect(marks.has('air-earth'), kind).toBe(true);
    const glint = calls(p, 1600, { muzzle, reducedMotion: true }).find(c => keys.get(c.args[0]) === 'table-glint');
    if (strike === 'cut' || strike === 'thrust') {
      expect(glint!.args[1] + glint!.args[3] / 2).toBe(muzzle.x);
      expect(glint!.args[2] + glint!.args[4] / 2).toBe(muzzle.y);
    } else expect(glint, kind).toBeUndefined();
  }
  expect(sprites(clash({ guns: true }), 1480, 1540, { muzzle: { x: 150, y: 120, strike: 'cut' } })).toEqual(new Set(['air-earth']));
});

it('keeps a straight mark on the spearhead and clears it within 70 ms', () => {
  const muzzle = { x: 150, y: 120, strike: 'thrust' as const }, p = clash({ guns: false });
  const trace = (dt: number, over: Parameters<typeof calls>[2] = {}) =>
    calls(p, 1600 + dt, { muzzle, ...over }).find(c => keys.get(c.args[0]) === 'table-thrust');
  expect(trace(-1)).toBeUndefined();
  expect(trace(0, { far: true })).toBeUndefined();
  expect(trace(0, { reducedMotion: true })).toBeUndefined();
  expect(trace(0, { muzzle: undefined })).toBeUndefined();
  expect(trace(0, { muzzle: { ...muzzle, strike: 'cut' } })).toBeUndefined();
  expect(trace(0, { plates: [{ x: 140, y: 112, w: 20, h: 20 }] })).toBeUndefined();
  expect(trace(0)).toBeDefined();
  expect(trace(35)!.args[3]).toBeLessThan(trace(0)!.args[3]);
  expect(trace(35)!.alpha).toBeCloseTo(0.5);
  expect(trace(70)).toBeUndefined();
  for (const dt of [0, 34, 67, 70, 100, 109, 110, 125, 166, 170]) {
    const draws = (reducedMotion: boolean) => calls(p, 1600 + dt, { muzzle, reducedMotion }).filter(c => c.name === 'drawImage').length;
    expect(draws(false)).toBeLessThanOrEqual(draws(true));
  }
});

it('puts a charging Keshig’s flash at the defender, away from his bow hand', () => {
  const v = { tiles: [{ terrain: 'Grassland' }] } as unknown as PlayerView;
  const { tail, strike } = clashStart(v, { kind: 'Cataphract' } as UnitView, 'Mongols', 0);
  expect(tail).toBe(true);
  expect(strike).toBeUndefined();
  const fight = clash({ guns: false, mounted: true });
  const marks = calls(fight, 1600, { muzzle: { x: 115, y: 110, tail, strike } });
  const flash = marks.find(c => keys.get(c.args[0]) === 'table-glint')!;
  expect(flash.args[1] + flash.args[3] / 2).toBeCloseTo(160 - 45 / 3);
  expect(flash.args[2] + flash.args[4] / 2).toBeCloseTo(200 * 0.77 - 45 * 0.36);
});

it('centres the tank burst on the struck stand or facing wall, from either side', () => {
  for (const sign of [-1, 1]) for (const atCity of [false, true]) {
    const defender = { x: 177, y: 196 };
    const p = clash({ armour: true, mounted: false, guns: true, atCity, from: { x: 160 - sign * 80, y: 200 } });
    const at = calls(p, 1600, { defender });
    const dust = at.filter(c => keys.get(c.args[0])?.includes(atCity ? 'lump-stone' : 'lump-earth'));
    expect(dust).toHaveLength(10);
    for (const c of dust) expect(c.args[1] + c.args[3] / 2).toBeCloseTo(atCity ? 160 - sign * 45 * 0.62 : defender.x - sign * 45 / 6);
  }
});

it('follows a long barrel to the right of the target centre from either direction', () => {
  for (const sign of [-1, 1]) {
    const p = clash({ armour: true, mounted: false, guns: true, from: { x: 160 - sign * 62, y: 200 } });
    const dust = (turn: number) => calls(p, 1600, { muzzle: { x: 160 - sign * 27, y: 154, turn } })
      .find(c => keys.get(c.args[0])?.includes('lump-earth'))!.args[2]!;
    expect(sign * (dust(Math.PI / 36) - dust(0))).toBeCloseTo(3.67, 1);
  }
});

it('moves the tank impact up to the hull of the machine it hit', () => {
  const p = clash({ armour: true, mounted: false, guns: true });
  const centre = (kind?: UnitKind) => {
    const chips = calls(p, 1600, { defender: { x: 177, y: 196, kind } }).filter(c => keys.get(c.args[0])?.includes('lump-earth'));
    expect(chips).toHaveLength(10);
    return chips[0]!.args[2]!;
  };
  expect(centre() - centre('Tank')).toBeCloseTo(hull(13, 'unit-tank') * 0.64);
  expect(centre() - centre('EarlyTank')).toBeCloseTo(hull(9, 'unit-landship') * 0.64);
});

it('puts a melee hit on the near wall of a town, clear of the houses', () => {
  const town = clash({ atCity: true, defender: null, guns: false, mounted: false });
  const wall = 160 - 45 * 0.62;
  for (const strike of ['thrust', 'cut'] as const) {
    const marks = calls(town, 1600, { defender: { x: 177, y: 196 }, muzzle: { x: 155, y: 121, strike } });
    const dust = marks.filter(c => keys.get(c.args[0])?.includes('lump-stone'));
    expect(dust).toHaveLength(7);
    for (const c of dust) expect(c.args[1] + c.args[3] / 2).toBeCloseTo(wall);
    const flash = marks.find(c => keys.get(c.args[0]) === 'table-glint');
    const point = flash ? flash.args[1] + flash.args[3] / 2 : marks.findLast(c => c.name === 'translate')!.args[0];
    expect(point).toBeCloseTo(wall);
  }
});

it('puts dirt and the fallback flash at the struck stand, even when attacking from water', () => {
  const defender = { x: 177, y: 196 }, deck = { x: 136, y: 135 };
  for (const sign of [-1, 1]) for (const reducedMotion of [false, true]) {
    const p = clash({ mounted: false, from: { x: 160 - sign * 80, y: 200 } });
    const marks = calls(p, 1600, { defender, reducedMotion, muzzle: deck, ground: at => at === p.clashes[0]!.from ? 'water' : 'earth' });
    const hit = marks.filter(c => keys.get(c.args[0])?.includes('lump-earth') || keys.get(c.args[0]) === 'table-glint');
    expect(hit).toHaveLength(8);
    for (const c of hit) expect(c.args[1] + c.args[3] / 2).toBeCloseTo(defender.x - sign * 15);
    const flash = hit.find(c => keys.get(c.args[0]) === 'table-glint')!;
    expect(flash.args[2] + flash.args[4] / 2).toBeCloseTo(defender.y * 0.77 - 45 * 0.36);
  }
});

it('throws clods from the near side of the defender away from the attacker, east and west', () => {
  for (const sign of [-1, 1]) {
    const p = clash({ mounted: false, from: { x: 160 - sign * 80, y: 200 } });
    const earth = (dt: number) => calls(p, 1600 + dt).filter(c => keys.get(c.args[0])?.includes('lump')).map(c => c.args[1]! + c.args[3]! / 2);
    expect(earth(0)).toHaveLength(7);
    for (const x of earth(0)) expect(x).toBeCloseTo(160 - sign * 15);
    for (const x of earth(160)) expect(sign * (x - 160) + 15).toBeGreaterThan(0);
  }
});

it('backs a crowded stroke towards the hand by at most a third and keeps the ordinary glint if it cannot fit', () => {
  const muzzle = { x: 150, y: 120, strike: 'thrust' as const };
  const fight = clash({ guns: true });
  const shifted = calls(fight, 1600, { muzzle, badges: [{ rect: { x: 149, y: 114, w: 12, h: 12 } }] });
  const index = shifted.findIndex(c => keys.get(c.args[0]) === 'table-thrust');
  expect(index).toBeGreaterThan(0);
  const [x, y] = shifted.slice(0, index).findLast(c => c.name === 'translate')!.args;
  expect(x).toBeLessThan(muzzle.x);
  expect(x).toBeGreaterThanOrEqual(muzzle.x - 20.25 / 3);
  expect(y).toBe(muzzle.y);
  const blocked = calls(fight, 1600, { muzzle, badges: [{ rect: { x: 137, y: 105, w: 26, h: 25 } }] });
  expect(blocked).toEqual(calls(fight, 1600, { muzzle, reducedMotion: true }));
  const late = calls(fight, 1690, { muzzle, badges: [{ rect: { x: 137, y: 105, w: 26, h: 25 } }] });
  expect(late.some(c => keys.get(c.args[0]) === 'table-glint')).toBe(true);
  expect(late).toEqual(calls(fight, 1690, { muzzle, reducedMotion: true }));
});

it('uses one of the gun hit dust dabs for a short flash, without adding a draw', () => {
  const shot = clash({ guns: true, mounted: false });
  const muzzle = { x: 150, y: 120 };
  expect(sprites(shot, 1640, 1650, { muzzle })).toContain('glow');
  expect(sprites(shot, 1640, 1650)).not.toContain('glow');
  expect(sprites(shot, 1640, 1650, { muzzle, reducedMotion: true })).not.toContain('glow');
  expect(sprites(shot, 1700, 1800, { muzzle })).not.toContain('glow');
  const draws = (hit: boolean) => calls(clash({ hit, guns: true, mounted: false }), 1640, { muzzle }).filter(c => c.name === 'drawImage').length;
  expect(draws(true)).toBe(draws(false));
});

it('fires a melee gun flash at contact, not before, and starts its smoke at the projected muzzle', () => {
  const shot = clash({ guns: true, mounted: false, t: 203, stepMs: 400 });
  const has = (t: number, sprite: string, muzzle?: Pt) =>
    calls(shot, t, { muzzle }).some((c) => c.name === 'drawImage' && (keys.get(c.args[0]) ?? '').startsWith(sprite));
  // Previously fired at c.t - 0.3 * stepMs = 83 ms and finished its 110 ms tongue at 193 ms, before contact.
  expect(has(83, 'table-tongue')).toBe(false);
  expect(has(202, 'table-tongue')).toBe(false);
  expect(has(202, 'table-air-smoke')).toBe(false);
  expect(has(203, 'table-tongue')).toBe(true);
  expect(has(204, 'table-air-smoke')).toBe(true);
  expect(has(312, 'table-tongue')).toBe(true);
  expect(has(313, 'table-tongue')).toBe(false);
  expect(has(450, 'table-air-smoke')).toBe(true);
  // With a projected muzzle, both flash and smoke start there instead of at the fallback hex offset.
  const muzzle = { x: 185, y: 122 };
  const tongueAt = (t: number, m?: Pt) => {
    const all = calls(shot, t, { muzzle: m });
    const i = all.findIndex((c) => c.name === 'drawImage' && keys.get(c.args[0]) === 'table-tongue');
    return all.slice(0, i).findLast((c) => c.name === 'translate')!.args as [number, number];
  };
  const fromMuzzle = tongueAt(203, muzzle), fromFallback = tongueAt(203);
  expect(fromMuzzle[0]).toBeCloseTo(muzzle.x + 45 * 0.3 * 0.7, 3);
  expect(fromMuzzle[1]).toBeCloseTo(muzzle.y, 3);
  expect(Math.hypot(fromMuzzle[0] - fromFallback[0], fromMuzzle[1] - fromFallback[1])).toBeGreaterThan(20);
  // Smoke stays anchored at the muzzle point even as time advances.
  const smokeMean = (t: number) => {
    const puffs = calls(shot, t, { muzzle }).filter((c) => c.name === 'drawImage' && (keys.get(c.args[0]) ?? '').startsWith('table-air-smoke'));
    expect(puffs.length).toBeGreaterThan(0);
    return puffs.reduce((s, c) => s + c.args[1]! + c.args[3]! / 2, 0) / puffs.length;
  };
  expect(Math.abs(smokeMean(204) - (muzzle.x + 45 * 0.16 * 0.7))).toBeLessThan(15);
  // Far zoom still uses only the dust wave at contact, never a tongue.
  expect(has(203, 'table-tongue', muzzle)).toBe(true);
  expect(calls(shot, 203, { far: true, muzzle }).some((c) => c.name === 'drawImage' && keys.get(c.args[0]) === 'table-tongue')).toBe(false);
});

it('holds the ball on the struck side for one 30 Hz frame or two 60 Hz frames, including a skipped crossing', () => {
  const p = plan({ shots: [shot('ball', { fieldCannon: true })] }), defender = { x: 275, y: 200 };
  const balls = (t: number, previousT?: number) => calls(p, t, { defender, previousT }).filter(c => keys.get(c.args[0]) === 'table-ball');
  for (const fps of [30, 60]) for (const phase of [0, 0.1, 0.75, 0.99]) {
    const frames = Array.from({ length: 5 }, (_, i) => balls(1700 + (i + phase) * 1000 / fps)).flat();
    expect(frames).toHaveLength(fps / 30);
    for (const { args: a } of frames) {
      expect(a[1] + a[3] / 2).toBeCloseTo(267.5);
      expect(a[2] + a[4] / 2).toBeCloseTo(SHIELD_AT);
      expect(a[3] * 84 / 96).toBeCloseTo(6.7, 1);
    }
  }
  expect(balls(1750, 1680)).toHaveLength(1);
  expect(balls(1760, 1750)).toHaveLength(0);
  expect(balls(1760, 0)).toHaveLength(0);
});

it('aims at the shield, rider, machine, ship or wall, leaving misses and unavailable defenders beside the base', () => {
  const p = (at: Partial<FxShot>) => plan({ shots: [shot('ball', { fieldCannon: true, ...at })] });
  const point = (at: Partial<FxShot>, opts: Parameters<typeof calls>[2]) => {
    const a = calls(p(at), 1710, opts).find(c => keys.get(c.args[0]) === 'table-ball')!.args;
    return [a[1] + a[3] / 2, a[2] + a[4] / 2];
  };
  for (const [kind, high] of [['Spearman', 20 - STONE], ['Cavalry', 23 - STONE], ['Tank', hull(13, 'unit-tank')], ['CombatDrone', hull(24, 'unit-drones')]] as const) {
    for (const y of [170, 230]) {
      const defender = { x: 275, y, kind };
      expect(point({}, { defender })[1]).toBeCloseTo(y * 0.77 - high * 0.64);
      expect(point({}, { defender, wet: true })[1]).toBeCloseTo(y * 0.77 - (9 - AFLOAT) * 0.64);
      expect(point({ hit: false }, { defender })).toEqual(point({}, {}));
    }
  }
  expect(point({ atCity: true }, {})[0]).toBeCloseTo(260 - 45 * 0.62);
  expect(point({}, {})[0]).toBeCloseTo(260 - 45 * 0.36);
});

it('fans a compact burst from the hit and protects nearby badges', () => {
  const p = plan({ shots: [shot('ball', { fieldCannon: true })] });
  const dust = (badges: TableView['badges']) => calls(p, 1705, { defender: { x: 260, y: 200 }, badges })
    .filter(c => keys.get(c.args[0])?.startsWith('table-air') && c.args[1] > 200);
  const clouds = dust([]);
  expect(clouds).toHaveLength(22);
  for (const { args: a } of clouds.slice(0, 18)) {
    expect(a[1] + a[3] / 2).toBeLessThan(252.5);
    expect(Math.abs(a[2] + a[4] / 2 - SHIELD_AT)).toBeLessThan(2);
  }
  const badges = [{ rect: { x: 229, y: 128, w: 42, h: 40 } }];
  expect(dust(badges)).toHaveLength(0);
  expect(sprites(p, 1705, 1705, { defender: { x: 260, y: 200 }, badges })).not.toContain('lump-earth');
});

it('throws four chips back at the gun or breaks stone off the struck wall within the stamp budget', () => {
  for (const atCity of [false, true]) {
    const p = plan({ shots: [shot('ball', { fieldCannon: true, atCity })] });
    const burst = calls(p, 1720, { defender: { x: 260, y: 200 } }).filter(c => c.name === 'drawImage' && c.args[1] > 170);
    expect(burst.length).toBeLessThanOrEqual(31);
    expect(keys.get(burst.at(-1)!.args[0])).toBe('table-ball');
    const chips = burst.filter(c => keys.get(c.args[0])?.startsWith(atCity ? 'table-lump-stone' : 'table-lump-earth'));
    expect(chips).toHaveLength(atCity ? 13 : 4);
    if (!atCity) for (const { args: a } of chips) expect(a[1] + a[3] / 2).toBeLessThan(252.5);
  }
});

it('matches ground and spray to the terrain with or without a visible defender', () => {
  const p = plan({ shots: [shot('ball', { fieldCannon: true })] });
  for (const ground of ['water', 'snow'] as const) for (const defender of [undefined, { x: 260, y: 200 }]) {
    const marks = sprites(p, 1750, 1850, { ground: () => ground, defender });
    expect(marks).toContain('lump-' + ground);
    expect(marks).toContain('air-' + ground);
    expect(marks).not.toContain('air-earth');
    expect(marks).not.toContain('air-sunlit');
  }
});

it('fires one small ball from the arquebus and raises only the shield puff at the planned hit', () => {
  const view = { muzzle: { x: 130, y: 132 }, defender: { x: 271, y: 200 } };
  const draws = (dt: number, kind: ShotKind = 'shot') => calls(plan({ shots: [shot(kind, { flight: 175, atCity: kind === 'ball' })] }), 1000 + dt, view)
    .filter(c => c.name === 'drawImage').map(c => ({ key: keys.get(c.args[0])!, x: c.args[1]! + c.args[3]! / 2, y: c.args[2]! + c.args[4]! / 2, width: c.args[3]! }));
  const balls = (dt: number) => draws(dt).filter(c => c.key === 'table-ball');
  expect(balls(0)).toEqual([{ key: 'table-ball', ...view.muzzle, width: expect.closeTo(3.888) }]);
  for (const dt of [50, 120, 174]) expect(balls(dt)).toHaveLength(1);
  expect(balls(174)[0]).toMatchObject({ x: expect.closeTo(262.7, 0), y: expect.closeTo(SHIELD_AT, 0) });
  expect(balls(175)).toEqual([]);
  const after = draws(185).filter(c => !c.key.includes('smoke'));
  expect(after).toHaveLength(3);
  for (const puff of after) {
    expect(puff.key).toMatch(/^table-air-earth/);
    expect(Math.hypot(puff.x - 263.5, puff.y - SHIELD_AT)).toBeLessThan(2);
  }
  expect(draws(100, 'ball').find(c => c.key === 'table-ball')!.width).toBeGreaterThan(10);
});

it.each(['sling', 'javelin'] as const)('shows one %s from release to the shield without leaving arrows behind', missile => {
  const sprite = missile === 'sling' ? 'table-stone' : 'table-javelin';
  const muzzle = { missile, x: 130, y: 120, rear: { x: 90, y: 125 } };
  const draws = (dt: number, far = false) => calls(plan({ shots: [shot('arrows')] }), 1000 + dt, {
    muzzle, far, defender: { x: 271, y: 200 }, hexPx: far ? 12 : 45,
  }).filter(c => c.name === 'drawImage');
  const shots = (dt: number, far = false) => draws(dt, far).filter(c => keys.get(c.args[0]) === sprite);
  for (const far of [false, true]) {
    expect(shots(8, far)).toHaveLength(0);
    for (const dt of [9, 60, 300, 699]) expect(shots(dt, far)).toHaveLength(1);
    expect(shots(700, far)).toHaveLength(0);
    for (const dt of [60, 410, 710, 900]) {
      expect(draws(dt, far).some(c => /arrows|lump|fire|smoke/.test(keys.get(c.args[0])!))).toBe(false);
    }
  }
  const [first] = shots(9);
  if (missile === 'sling') {
    expect(first!.args[3]! * 84 / 96).toBeCloseTo(6.17, 1);
    expect(first!.args[1]! + first!.args[3]! / 2).toBeCloseTo(muzzle.x, 0);
  } else expect(first!.args[3]! * 90 / 96).toBeCloseTo(Math.hypot(40, 5));
  const puff = draws(710);
  expect(puff).toHaveLength(3);
  for (const { args: [, x, y, w, h] } of puff) expect(Math.hypot(x! + w! / 2 - 263.5, y! + h! / 2 - SHIELD_AT)).toBeLessThan(2);
});

it('shows only the impact when the shooter is out of sight, even if a generic volley could be drawn', () => {
  const hidden = { visibleShooter: () => false };
  for (const kind of KINDS.filter(k => k !== 'bombs')) for (const far of [false, true]) {
    const p = plan({ shots: [shot(kind)] });
    const ink = (t: number) => calls(p, t, { ...hidden, far }).filter(c => c.name === 'drawImage');
    for (const t of [1000, 1200, 1699]) expect(ink(t)).toHaveLength(0);
    const marks = ink(1750).map(c => keys.get(c.args[0]));
    expect(marks.length).toBeGreaterThan(0);
    expect(marks.every(k => /^table-(air-(earth|sunlit)|shadow|lump-earth)/.test(k!))).toBe(true);
    if (!far) {
      if (kind === 'arrows' || kind === 'bolts') expect(marks).toHaveLength(4);
      else if (kind === 'shot') expect(marks).toHaveLength(3);
      else expect(marks.some(k => k?.includes('lump-earth'))).toBe(true);
    }
    const opposite = plan({ shots: [shot(kind, { from: { x: 420, y: 200 } })] });
    expect(calls(opposite, 1750, { ...hidden, far }).filter(c => c.name === 'drawImage')).toEqual(ink(1750));
  }
  expect(calls(plan({ shots: [shot('arrows', { city: true, shooter: null })] }), 1200, hidden)
    .some(c => keys.get(c.args[0]) === 'table-arrows')).toBe(true);
});
