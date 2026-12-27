// Drawing the combat plan (combatFx.ts) over the 3D table. The board and its pieces are solid, so its fights are too: small shaded
// missiles with a soft shadow on the ground, a short warm flash, thrown earth, and the painted smoke of combatFxDraw.ts. No ink,
// outline, spike or ring: those belong to the engraved 2D map, and over a painted miniature they look like a cartoon.
// Everything is small, so that a figure stays in sight while it's hit, and it all steps aside for the plates.
import { ARC, INTERCEPT_BURSTS, interceptImpacts, interceptPoses, rnd, type CombatPlan, type FxCapture, type FxClash, type FxDeath, type FxIntercept, type FxLoot, type FxShot, type Pt } from './combatFx';
import { AIR_HEIGHT, GUNPOWDER, HEAVY, PER_SHOT, airAt, cachedSprite, cloud, drawAircraft, drawInterceptLabel, drawLootAmount, drawPlane, drawRazed, drawTrail, easeOut, playFx, washDab, type AirShade, type FxView, type Wash } from './combatFxDraw';
import { airPlanImage } from '../unitArt';
import type { Rect } from './compass';

export interface TableView extends FxView {
  /** Where a point this high over the ground is on screen (world units). */
  up(p: Pt, rise: number): Pt;
  /** A hit here throws water, not earth. */
  wet(p: Pt): boolean;
  /** The towns' plates: smoke thins out over them. */
  plates: readonly Rect[];
}

/** How far a thing's shadow falls from it on the ground for each unit of height: the board's sun (`SUN` in crates/render/src/board/light.rs). */
const SHADE = { x: 1.3, y: -0.7 };
/** Heights in world units: a weapon in the hand, the middle of a struck figure, the top of a town's wall. */
const HAND = 26, CHEST = 16, WALL = 10;

type Thrown = 'earth' | 'chip' | 'spray';
const THROWN: Record<Thrown, readonly [string, string, string]> = {
  earth: ['#8d6d48', '#5a412a', '#2f2117'], chip: ['#c3b597', '#8c7e66', '#4f4538'], spray: ['#eef4f2', '#b9cfd0', '#7f9fa5'],
};

/** A lump lit from the left, as the pieces are. */
function lump(kind: Thrown, variant: number): HTMLCanvasElement | null {
  return cachedSprite(`${kind}${variant}`, (g) => {
    const [light, body, dark] = THROWN[kind], n = kind === 'spray' ? 14 : 7;
    g.beginPath();
    for (let i = 0; i < n; i++) {
      const a = i / n * Math.PI * 2, r = kind === 'spray' ? 30 : 26 + rnd(variant, i + 500) * 18;
      g.lineTo(48 + Math.cos(a) * r, 48 + Math.sin(a) * r * 0.8);
    }
    g.closePath();
    const shade = g.createLinearGradient(16, 26, 78, 70);
    shade.addColorStop(0, light); shade.addColorStop(0.5, body); shade.addColorStop(1, dark);
    g.fillStyle = shade;
    g.fill();
  });
}

/** A round shot: iron, or a dressed stone. */
function round(stone: boolean): HTMLCanvasElement | null {
  return cachedSprite(stone ? 'table-stone' : 'table-ball', (g) => {
    const shade = g.createRadialGradient(34, 34, 3, 46, 48, 44);
    for (const [at, color] of stone ? [[0, '#e0d3b8'], [0.35, '#b3a487'], [0.75, '#75695a'], [1, '#453d34']] as const : [[0, '#b9b4aa'], [0.22, '#6d6a66'], [0.6, '#35332f'], [1, '#171513']] as const) shade.addColorStop(at, color);
    g.fillStyle = shade;
    g.beginPath(); g.arc(48, 48, 42, 0, Math.PI * 2); g.fill();
    if (stone) for (let i = 0; i < 12; i++) washDab(g, 48 + (rnd(7, i) - 0.5) * 56, 48 + (rnd(8, i) - 0.5) * 56, 8, 6, i % 2 ? '222,210,184' : '78,68,56', 0.3);
  });
}

/** A shell, rocket or bomb lying nose to the right, its upper side lit. */
function shellSprite(kind: 'shell' | 'rocket' | 'bombs'): HTMLCanvasElement | null {
  return cachedSprite(`table-${kind}`, (g) => {
    const [light, body, dark] = kind === 'shell' ? ['#b9a67c', '#6f5a34', '#2c2214'] : kind === 'rocket' ? ['#b4b2a4', '#6a6a5e', '#292a25'] : ['#a3a68c', '#5d604c', '#23251d'];
    const half = kind === 'rocket' ? 8 : kind === 'shell' ? 13 : 16, tail = kind === 'shell' ? 14 : 10;
    const shade = g.createLinearGradient(0, 48 - half, 0, 48 + half);
    shade.addColorStop(0, body); shade.addColorStop(0.25, light); shade.addColorStop(0.55, body); shade.addColorStop(1, dark);
    if (kind !== 'shell') {
      g.fillStyle = dark; g.beginPath(); g.moveTo(8, 48 + half * 1.25); g.lineTo(26, 48); g.lineTo(8, 48 - half * 1.25); g.closePath(); g.fill();
      g.fillStyle = body; g.beginPath(); g.moveTo(8, 48 - half * 1.25); g.lineTo(30, 48 - half * 0.3); g.lineTo(12, 48); g.closePath(); g.fill();
    }
    g.fillStyle = shade;
    g.beginPath(); g.moveTo(tail, 48 - half * 0.7);
    g.bezierCurveTo(30, 48 - half * 1.15, 62, 48 - half * 1.1, 90, 48);
    g.bezierCurveTo(62, 48 + half * 1.1, 30, 48 + half * 1.15, tail, 48 + half * 0.7);
    g.closePath(); g.fill();
  });
}

const softShadow = () => cachedSprite('table-shadow', (g) => washDab(g, 48, 48, 46, 46, '24,17,10', 0.8));

/** The light of a hit: hot low in its middle, amber licking out unevenly, and nothing at its edge. */
const glowSprite = (variant: number) => cachedSprite(`table-glow${variant}`, (g) => {
  washDab(g, 48, 52, 45, 40, '196,88,30', 0.42);
  for (let i = 0; i < 9; i++) {
    const a = i / 9 * Math.PI * 2 + rnd(variant, i + 700), d = 10 + 15 * rnd(variant, i + 710), r = 9 + 9 * rnd(variant, i + 720);
    washDab(g, 48 + Math.cos(a) * d, 50 + Math.sin(a) * d * 0.9, r, r * 1.15, i % 3 ? '236,142,56' : '250,190,104', 0.55);
  }
  washDab(g, 47, 52, 17, 15, '255,226,164', 0.85);
});

/** The shadows of arrows, and the faint line a ball draws through the air. */
const DARK = { shadow: 'rgba(24,17,10,0.34)', wake: 'rgba(38,28,18,0.16)' };
/** An arrow or a crossbow's bolt lying nose to the right, its upper side lit, a little stout for its length so that it reads from
 *  the usual height. One that stands in the ground has its head buried. */
function shaftSprite(kind: 'arrows' | 'bolts', stuck: boolean): HTMLCanvasElement | null {
  return cachedSprite(`table-${kind}${stuck ? '-stuck' : ''}`, (g) => {
    const bolt = kind === 'bolts', half = bolt ? 4.6 : 3, vane = bolt ? 8.5 : 8, long = bolt ? 24 : 27, neck = bolt ? 72 : 78;
    const fill = (light: string, body: string, dark: string, high: number, points: readonly (readonly [number, number])[]) => {
      const shade = g.createLinearGradient(0, 48 - high, 0, 48 + high);
      shade.addColorStop(0, light); shade.addColorStop(0.5, body); shade.addColorStop(1, dark);
      g.fillStyle = shade;
      g.beginPath();
      for (const [x, y] of points) g.lineTo(x, 48 + y);
      g.closePath(); g.fill();
    };
    fill('#d3a86c', '#8d6238', '#3a2616', half, [[5, -half], [neck + 2, -half], [neck + 2, half], [5, half]]);
    // Two feathers in sight, the lower in shade.
    fill('#f4ead0', '#dccba4', '#b39c72', vane, [[2, -vane], [long - 6, -vane * 0.9], [long + 5, -half * 0.7], [7, -half * 0.7]]);
    fill('#b8a47c', '#94805c', '#5d4c34', vane, [[7, half * 0.7], [long + 5, half * 0.7], [long - 6, vane * 0.9], [2, vane]]);
    if (stuck) return;
    const wide = bolt ? 8 : 6.5;
    fill('#eceded', '#9aa1a4', '#3f4447', wide, bolt ? [[neck, -half], [neck + 5, -wide], [95, 0], [neck + 5, wide], [neck, half]] : [[neck, -2], [neck + 4, -wide], [95, 0], [neck + 4, wide], [neck, 2]]);
  });
}
/** What the eye keeps of a fast thing: light where it is, nothing where it was. */
const streakSprite = () => cachedSprite('table-streak', (g) => {
  for (let i = 0; i < 24; i++) washDab(g, 92 - i * 3.6, 48, 7, 34 * (1 - i / 26), '244,235,212', 0.4 * (1 - i / 24));
});
/** How many a volley shows here, how long one is (hexes), and how long it stays in the ground (ms). */
const VOLLEY = { arrows: { n: 9, wall: 12, gap: 18, long: 0.43 }, bolts: { n: 5, wall: 7, gap: 30, long: 0.36 } }, STANDS = 950;
/** The smoke a shell or a rocket draws behind it: a thin old end and a thicker fresh one. */
const PLUME = 'rgba(226,221,208,0.42)';

/** Several blows on one hex share its smoke, so that a crowd of them doesn't bury the piece. */
const shares = new WeakMap<CombatPlan, Map<FxShot | FxClash, number>>();
function shareOf(plan: CombatPlan): Map<FxShot | FxClash, number> {
  const known = shares.get(plan);
  if (known) return known;
  const out = new Map<FxShot | FxClash, number>(), at = new Map<string, number>();
  for (const blow of [...plan.shots, ...plan.clashes]) {
    const key = `${Math.round(blow.to.x)},${Math.round(blow.to.y)}`, n = at.get(key) ?? 0;
    out.set(blow, 1 / (1 + 0.6 * n));
    at.set(key, n + 1);
  }
  shares.set(plan, out);
  return out;
}

export function drawTableFx(ctx: CanvasRenderingContext2D, plan: CombatPlan, t: number, v: TableView, deathAt: (d: FxDeath) => Pt) {
  // From the usual height of the view the marks are a third larger for their hex than close up, so that they still read.
  const hp = v.hexPx, more = Math.max(1, Math.min(1.35, 1.6 - hp / 180)), mark = hp * more, share = shareOf(plan);
  const shades = new Path2D(), wakes = new Path2D(), plumes = [new Path2D(), new Path2D()];

  /** How much of a puff of this size may show here: none of it over a town's plate. */
  const veil = (x: number, y: number, r: number) => {
    let k = 1;
    for (const p of v.plates) {
      if (x + r < p.x || y + r < p.y || x - r > p.x + p.w || y - r > p.y + p.h) continue;
      const d = Math.hypot(Math.max(p.x - x, 0, x - p.x - p.w), Math.max(p.y - y, 0, y - p.y - p.h));
      k = Math.min(k, Math.max(0, (d - r * 0.4) / (r * 0.45)));
    }
    return k;
  };
  const smoke = (tone: Wash, seed: number, t0: number, life: number, x: number, y: number, n: number, r0: number, r1: number, spread: number, drift: Pt, alpha: number) =>
    cloud(ctx, tone, seed, t, t0, life, x, y, n, mark * r0, mark * r1, mark * spread, { x: drift.x * hp, y: drift.y * hp }, alpha, veil);
  const stamp = (sprite: HTMLCanvasElement | null, x: number, y: number, w: number, h: number, alpha: number) => {
    if (!sprite || alpha <= 0.01) return;
    ctx.globalAlpha = Math.min(1, alpha);
    ctx.drawImage(sprite, x - w, y - h, w * 2, h * 2);
  };
  /** An aircraft's own shape on the ground, seen on the slant. */
  const airShade: AirShade = (craft, x, y, ang, size, alpha) => {
    const img = airPlanImage(craft);
    if (!img) return;
    const sprite = cachedSprite(`table-shade-${craft}`, (g) => {
      const k = 88 / Math.max(img.naturalWidth, img.naturalHeight), iw = img.naturalWidth * k, ih = img.naturalHeight * k;
      g.drawImage(img, 48 - iw / 2, 48 - ih / 2, iw, ih);
      g.globalCompositeOperation = 'source-in';
      g.fillStyle = '#18110a'; g.fillRect(0, 0, 96, 96);
    });
    if (!sprite) return;
    const r = size / 2 * 96 / 88;
    ctx.save();
    ctx.translate(x, y); ctx.scale(1, 0.72); ctx.rotate(ang);
    ctx.globalAlpha = 0.34 * alpha;
    ctx.drawImage(sprite, -r, -r, r * 2, r * 2);
    ctx.restore();
  };
  const glow = (t0: number, x: number, y: number, r: number, life = 130) => {
    const k = (t - t0) / life;
    const wide = r * more * (0.75 + 0.4 * k);
    if (k >= 0 && k < 1) stamp(glowSprite(Math.floor(t0) % 3), x, y, wide, wide, (1 - k * k) * veil(x, y, r));
  };
  /** Lumps thrown up out of the ground at (x, y), falling back and lying there a moment. */
  const thrown = (kind: Thrown, seed: number, t0: number, x: number, y: number, reach: number, n: number) => {
    const dt = t - t0;
    if (dt < 0 || dt > 950) return;
    for (let i = 0; i < n; i++) {
      const own = 330 + rnd(seed, i + 610) * 240, k = Math.min(1, dt / own);
      // Water falls back into the water.
      if (kind === 'spray' && k === 1) continue;
      const a = rnd(seed, i + 620) * Math.PI * 2, d = reach * (0.3 + 0.7 * rnd(seed, i + 630)) * mark, high = reach * (0.45 + 0.75 * rnd(seed, i + 640)) * mark;
      const px = x + Math.cos(a) * d * k, py = y + Math.sin(a) * d * 0.6 * k, r = Math.max(1, mark * (0.018 + 0.062 * rnd(seed, i + 650) ** 2));
      const fade = dt < 600 ? 1 : (950 - dt) / 350;
      const ly = py - 4 * high * k * (1 - k);
      stamp(lump(kind, i % 3), px, ly, r, r, fade * veil(px, ly, r));
    }
  };
  /** The little one arrow throws up where it goes into the ground. */
  const kick = (seed: number, t0: number, at: Pt, x: number, y: number) => {
    const wet = v.wet(at);
    thrown(wet ? 'spray' : 'earth', seed, t0, x, y, 0.2, 3);
    smoke(wet ? 'smoke' : 'dust', seed, t0, 420, x, y - hp * 0.02, 1, 0.03, 0.12, 0.02, { x: 0, y: -0.1 }, 0.7);
  };
  /** A blow that lands at the ground point (x, y): a flash on the piece, then earth and dust round its feet. */
  const blow = (seed: number, t0: number, at: Pt, x: number, y: number, rise: number, size: number, hit: boolean, town: boolean, thick: number, drift: Pt) => {
    if (t < t0 || t > t0 + 1300) return;
    const wet = !town && v.wet(at);
    if (hit) glow(t0, x, y - rise, hp * 0.4 * size);
    thrown(town ? 'chip' : wet ? 'spray' : 'earth', seed, t0, x, y, 0.55 * size, Math.round(15 * size));
    smoke(wet ? 'smoke' : 'dust', seed + 5, t0, wet ? 520 : 800, x, y + hp * 0.06, size > 0.7 ? 4 : 3, 0.08 * size, 0.25 * size, 0.34 * size, { x: drift.x, y: drift.y - 0.12 }, (wet ? 0.5 : 0.72) * thick);
  };

  function shot(s: FxShot) {
    const a = v.toScreen(s.from), b = v.toScreen(s.to), volley = s.kind === 'arrows' || s.kind === 'bolts' ? VOLLEY[s.kind] : null, n = volley ? volley[s.city ? 'wall' : 'n'] : PER_SHOT[s.kind], thick = share.get(s) ?? 1;
    if (v.far) {
      const k = (t - s.launch) / s.flight;
      if (k > 0 && k < 1) stamp(round(false), a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k - Math.hypot(b.x - a.x, b.y - a.y) * ARC[s.kind] * 4 * k * (1 - k), 1.8, 1.8, 1);
      if (s.hit && !volley) glow(s.launch + s.flight, b.x, b.y, 6, 170);
      cloud(ctx, 'dust', s.seed, t, s.launch + s.flight, 480, b.x, b.y, 2, 1.5, 4, 3, { x: 0, y: -2 }, 0.7 * thick, veil);
      return;
    }
    const dist = Math.hypot(b.x - a.x, b.y - a.y) || 1, sx = (b.x - a.x) / dist, sy = (b.y - a.y) / dist;
    // On screen, one unit of height at each end, and where its shadow falls. In between they change evenly enough.
    const rise = (p: Pt, g: Pt) => { const q = v.up(p, 10); return { x: (q.x - g.x) / 10, y: (q.y - g.y) / 10 }; };
    const shade = (p: Pt, g: Pt) => { const q = v.toScreen({ x: p.x + SHADE.x * 10, y: p.y + SHADE.y * 10 }); return { x: (q.x - g.x) / 10, y: (q.y - g.y) / 10 }; };
    const upA = rise(s.from, a), upB = rise(s.to, b), shA = shade(s.from, a), shB = shade(s.to, b);
    const arc = ARC[s.kind] * Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y) + (s.kind === 'shot' ? 0 : 4), z0 = s.city ? WALL : HAND, z1 = s.atCity ? WALL * 0.6 : n > 1 ? 0 : CHEST;
    // A shot leaves the weapon itself where the piece has one in its hands.
    const held = v.muzzle?.(s), slip = held ? { x: held.x - a.x - upA.x * z0, y: held.y - a.y - upA.y * z0 } : { x: 0, y: 0 };
    const mouth = { x: a.x + upA.x * z0 + slip.x, y: a.y + upA.y * z0 + slip.y };
    if (GUNPOWDER.has(s.kind)) {
      const big = s.kind !== 'shot', r = hp * (big ? 0.2 : 0.12);
      glow(s.launch, mouth.x + sx * r * 0.7, mouth.y + sy * r * 0.7, r, 100);
      smoke('smoke', s.seed, s.launch, big ? 1100 : 850, mouth.x + sx * hp * 0.22, mouth.y + sy * hp * 0.22, big ? 4 : 3, 0.05, big ? 0.22 : 0.15, 0.14, { x: sx * 0.4, y: sy * 0.4 - 0.3 }, 0.75);
    }
    for (let j = 0; j < n; j++) {
      const lj = s.launch + (n > 1 ? j * (volley?.gap ?? 26) + rnd(s.seed, j + 10) * 40 : 0), fj = s.flight * (n > 1 ? 0.94 + rnd(s.seed, j + 11) * 0.12 : 1), k = (t - lj) / fj;
      if (k < 0) continue;
      // Each missile leaves from across the shooter's figure (or along the wall) and lands across the target hex.
      const off = (rnd(s.seed, j + 12) - 0.5) * 2 * (s.city ? 0.42 : n > 1 && !held ? 0.22 : 0) * hp, land = n > 1 ? 0.34 : 0.06, tall = arc * (0.9 + rnd(s.seed, j + 15) * 0.2);
      // One in three finds the piece itself: only the others are left standing in the ground.
      const body = !!volley && s.hit && !s.atCity && j % 3 === 0, stop = body ? CHEST : z1;
      const from = { x: -sy * off, y: sx * off }, about = (j + rnd(s.seed, j + 13)) / n * Math.PI * 2, wide = 0.42 + 0.3 * rnd(s.seed, j + 14), to = body ? { x: (rnd(s.seed, j + 13) - 0.5) * 0.16 * hp, y: 0 }
        // The rest go in round its base, so that it stays in sight between them.
        : volley && !s.atCity ? { x: Math.cos(about) * wide * hp, y: (Math.sin(about) * wide * 0.62 + 0.06) * hp } : { x: (rnd(s.seed, j + 13) - 0.5) * 2 * land * hp, y: (rnd(s.seed, j + 14) - 0.5) * 1.2 * land * hp };
      const ground = (q: number, z: number, unitA: Pt, unitB: Pt) => ({
        x: a.x + (b.x - a.x) * q + from.x * (1 - q) + to.x * q + (unitA.x + (unitB.x - unitA.x) * q) * z,
        y: a.y + (b.y - a.y) * q + from.y * (1 - q) + to.y * q + (unitA.y + (unitB.y - unitA.y) * q) * z,
      });
      const high = (q: number) => z0 + (stop - z0) * q + 4 * tall * q * (1 - q);
      const air = (q: number) => { const p = ground(q, high(q), upA, upB); return { x: p.x + slip.x * (1 - q), y: p.y + slip.y * (1 - q) }; };
      const end = ground(1, 0, upA, upB);
      if (HEAVY.has(s.kind)) {
        const size = s.kind === 'bombs' ? 0.8 : 1;
        blow(s.seed + j * 17, lj + fj, s.to, end.x, end.y, s.kind === 'bombs' ? 0 : hp * 0.28, size, true, s.atCity, thick, { x: sx * 0.08, y: 0 });
        // Powder in the shell leaves dark smoke. A stone or an iron ball has none.
        if (s.kind !== 'stone' && s.kind !== 'ball' && j % 2 === 0) smoke('soot', s.seed + 9 + j, lj + fj + 60, 1250, end.x, end.y - hp * 0.12, 6, 0.06, 0.28, 0.22, { x: 0.14, y: -0.85 }, 0.62 * thick);
      }
      if (k >= 1) {
        const age = t - lj - fj;
        if (!volley || age > STANDS) continue;
        // Landed: it kicks up a little earth, quivers and stands there a moment.
        if (!body) {
          const back = air(0.96), slope = Math.atan2(end.y - back.y, end.x - back.x) + Math.sin(age / 16) * 0.09 * Math.exp(-age / 90), r = mark * volley.long / 2;
          turned(shaftSprite(s.kind as 'arrows' | 'bolts', true), end.x - Math.cos(slope) * r * 0.52, end.y - Math.sin(slope) * r * 0.52, r, slope, Math.cos(slope) < 0, Math.min(1, (STANDS - age) / 300));
          if (!s.atCity) kick(s.seed + j * 7, lj + fj, s.to, end.x, end.y);
        }
        continue;
      }
      if (s.kind === 'bombs') {
        // Bombs fall from the aircraft overhead, tipping nose down.
        const drop = hp * AIR_HEIGHT * (1 - k * k), near = 0.35 + 0.65 * k;
        stamp(softShadow(), end.x + hp * 0.5 * (1 - k), end.y, hp * 0.12 * (1.5 - 0.5 * k), hp * 0.06 * (1.5 - 0.5 * k), 0.55 * near);
        turned(shellSprite('bombs'), end.x, end.y - drop, mark * 0.19, 0.5 + 1.0 * Math.min(1, k * 1.3), sx < 0);
        continue;
      }
      const p = air(k), q = air(Math.max(0, k - 0.03)), dl = Math.hypot(p.x - q.x, p.y - q.y) || 1, d = { x: (p.x - q.x) / dl, y: (p.y - q.y) / dl }, z = high(k), under = ground(k, z, shA, shB);
      if (s.kind === 'arrows' || s.kind === 'bolts') {
        const len = mark * volley!.long, back = air(Math.max(0, k - (s.kind === 'bolts' ? 0.3 : 0.17))), ang = Math.atan2(d.y, d.x);
        shades.moveTo(under.x - sx * len * 0.75, under.y - sy * len * 0.75); shades.lineTo(under.x, under.y);
        streak(back, { x: p.x - d.x * len * 0.5, y: p.y - d.y * len * 0.5 }, len * 0.13);
        turned(shaftSprite(s.kind, false), p.x - d.x * len * 0.45, p.y - d.y * len * 0.45, len / 2, ang, d.x < 0);
      } else if (s.kind === 'shot') {
        const back = air(Math.max(0, k - 0.12));
        wakes.moveTo(back.x, back.y); wakes.lineTo(p.x, p.y);
        const r = Math.max(1.2, mark * 0.026);
        stamp(round(false), p.x, p.y, r, r, 1);
      } else if (s.kind === 'drone') {
        const img = airPlanImage('drone');
        if (!img) continue;
        const bob = Math.sin(k * 18) * hp * 0.03, w = hp * 0.5, h = w * img.naturalHeight / img.naturalWidth;
        stamp(softShadow(), under.x, under.y, w * 0.4, w * 0.16, 0.4);
        ctx.globalAlpha = 1;
        ctx.drawImage(img, p.x - w / 2, p.y + bob - h / 2, w, h);
      } else {
        const r = mark * (s.kind === 'stone' ? 0.11 : s.kind === 'ball' ? 0.09 : 0.22);
        stamp(softShadow(), under.x, under.y, hp * 0.16, hp * 0.08, 0.7);
        if (s.kind === 'shell' || s.kind === 'rocket') {
          for (const [i, long] of [0.42, 0.17].entries()) for (let q = 0; q <= 5; q++) {
            const w = air(Math.max(0, k - long * (1 - q / 5)));
            if (q) plumes[i]!.lineTo(w.x, w.y); else plumes[i]!.moveTo(w.x, w.y);
          }
          stamp(glowSprite(0), p.x - d.x * r * 0.9, p.y - d.y * r * 0.9, hp * 0.09, hp * 0.09, 0.9);
          turned(shellSprite(s.kind), p.x, p.y, r, Math.atan2(d.y, d.x), d.x < 0);
        } else {
          const back = air(Math.max(0, k - 0.12));
          wakes.moveTo(back.x, back.y); wakes.lineTo(p.x, p.y);
          stamp(round(s.kind === 'stone'), p.x, p.y, r, r, 1);
        }
      }
    }
    if (s.kind === 'bombs') drawAircraft(ctx, s, t, b, hp, airShade);
    if (volley) {
      // Nothing burns where an arrow strikes: a jolt of dust off the piece itself, or chips off a wall.
      const t0 = s.launch + s.flight;
      if (s.hit) smoke('dust', s.seed + 3, t0, 380, b.x - sx * hp * 0.05, b.y - hp * (s.atCity ? 0.2 : 0.36), 3, 0.03, 0.13, 0.1, { x: sx * 0.12, y: -0.06 }, 0.85 * thick);
      if (s.atCity) thrown('chip', s.seed, t0, b.x, b.y, 0.34, 8);
    } else if (!HEAVY.has(s.kind)) blow(s.seed, s.launch + s.flight, s.to, b.x, b.y, hp * 0.26, s.kind === 'drone' ? 0.8 : 0.55, s.hit, s.atCity, thick, { x: sx * 0.1, y: 0 });
  }

  /** A long thing pointing along `angle`, its lit side kept up. */
  function turned(sprite: HTMLCanvasElement | null, x: number, y: number, r: number, angle: number, back: boolean, alpha = 1) {
    if (!sprite) return;
    ctx.save();
    ctx.translate(x, y);
    if (back && Math.abs(angle) < Math.PI / 2) ctx.scale(-1, 1);
    ctx.rotate(angle);
    if (Math.abs(angle) > Math.PI / 2) ctx.scale(1, -1);
    ctx.globalAlpha = alpha;
    ctx.drawImage(sprite, -r, -r, r * 2, r * 2);
    ctx.restore();
  }

  /** The light left in the air between where a thing was and where it is. */
  function streak(from: Pt, to: Pt, half: number) {
    const sprite = streakSprite(), long = Math.hypot(to.x - from.x, to.y - from.y);
    if (!sprite || long < 2) return;
    ctx.save();
    ctx.translate(to.x, to.y);
    ctx.rotate(Math.atan2(to.y - from.y, to.x - from.x));
    ctx.globalAlpha = 1;
    ctx.drawImage(sprite, -long, -half, long, half * 2);
    ctx.restore();
  }

  function clash(c: FxClash, stepMs: number) {
    const a = v.toScreen(c.from), b = v.toScreen(c.to), dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy) || 1, thick = share.get(c) ?? 1;
    const p = { x: a.x + dx * 0.62, y: a.y + dy * 0.62 };
    if (v.far) {
      if (c.hit) glow(c.t, p.x, p.y, 6, 170);
      cloud(ctx, 'dust', c.seed, t, c.t, 480, p.x, p.y, 2, 1.5, 4, 3, { x: 0, y: -2 }, 0.7 * thick, veil);
      return;
    }
    const wet = v.wet(c.from);
    if (c.mounted && !wet) smoke('dust', c.seed + 3, c.t - stepMs * 0.45, 800, a.x + dx * 0.25, a.y + dy * 0.25 + hp * 0.12, 4, 0.07, 0.2, 0.2, { x: -dx / d * 0.3, y: -0.12 }, 0.6);
    if (c.guns) {
      const m = { x: a.x + dx * 0.2, y: a.y + dy * 0.2 - hp * 0.45 };
      glow(c.t - stepMs * 0.3, m.x, m.y, hp * (c.armour ? 0.2 : 0.12), 100);
      smoke('smoke', c.seed + 4, c.t - stepMs * 0.3, 850, m.x, m.y, 3, 0.05, 0.17, 0.14, { x: dx / d * 0.25, y: -0.3 }, 0.7);
    }
    blow(c.seed, c.t, c.atCity ? c.to : c.from, p.x, p.y, hp * 0.35, 0.75, c.hit, c.atCity, thick, { x: dx / d * 0.15, y: 0 });
  }

  /** A loss is the one blow that leaves a dark column where the piece fell. */
  function death(d: FxDeath, at: Pt) {
    const p = v.toScreen(at);
    if (v.far) { cloud(ctx, 'soot', d.seed, t, d.t, 900, p.x, p.y, 3, 2, 5, 2, { x: 1, y: -9 }, 0.9, veil); return; }
    const wet = v.wet(at);
    if (!wet) smoke('dust', d.seed + 2, d.t + 220, 800, p.x, p.y + hp * 0.1, 5, 0.07, 0.24, 0.34, { x: 0, y: -0.08 }, 0.78);
    smoke('soot', d.seed, d.t + 80, 1500, p.x, p.y - hp * 0.05, 8, 0.06, 0.31, 0.24, { x: 0.16, y: -1.15 }, 0.72);
  }

  function intercept(x: FxIntercept) {
    if (v.far) { const m = v.toScreen(x.meet); cloud(ctx, 'soot', x.seed, t, x.tMeet, 700, m.x, m.y, 3, 2, 5, 3, { x: 0, y: -4 }, 0.8, veil); drawInterceptLabel(ctx, x, t, v); return; }
    const now = interceptPoses(x, t);
    drawTrail(ctx, x, 'striker', t, v, x.seed);
    if (x.fighter) drawTrail(ctx, x, 'fighter', t, v, x.seed + 50);
    for (const [i, b] of INTERCEPT_BURSTS.entries()) {
      const t0 = x.tMeet + b;
      if (t < t0 || t > t0 + 400 || !now.striker) continue;
      const sAir = airAt(now.striker, v);
      if (x.fighter) {
        if (!now.fighter) continue;
        const fAir = airAt(now.fighter, v), nose = { x: fAir.x + Math.cos(now.fighter.ang) * hp * 0.3, y: fAir.y + Math.sin(now.fighter.ang) * hp * 0.3 };
        tracers(nose, sAir, t0, x.seed + i * 11);
        if (x.fighterHit && i > 0) { tracers(sAir, fAir, t0 + 120, x.seed + i * 13); glow(t0 + 290, fAir.x, fAir.y, hp * 0.12); }
      } else {
        const g = v.toScreen(x.base);
        tracers({ x: g.x, y: g.y - hp * 0.2 }, sAir, t0, x.seed + i * 11);
        // Flak bursting around the striker.
        for (let j = 0; j < 3; j++) {
          const ft = t0 + 140 + j * 80, fx = sAir.x + (rnd(x.seed, i * 9 + j) - 0.5) * hp * 0.9, fy = sAir.y + (rnd(x.seed, i * 9 + j + 3) - 0.5) * hp * 0.6;
          smoke('soot', x.seed + i * 5 + j, ft, 700, fx, fy, 2, 0.04, 0.12, 0.08, { x: 0, y: -0.1 }, 0.8);
          glow(ft, fx, fy, hp * 0.09, 100);
        }
      }
      if (x.strikerHit && i > 0) glow(t0 + 170, sAir.x, sAir.y, hp * 0.13);
    }
    if (x.fighter && now.fighter) drawPlane(ctx, x.fighter, now.fighter, v, airShade);
    if (now.striker) drawPlane(ctx, x.striker, now.striker, v, airShade);
    for (const [k, im] of interceptImpacts(x).entries()) {
      const g = v.toScreen(im.at);
      blow(x.seed + k, im.t, im.at, g.x, g.y, 0, 0.9, true, false, 1, { x: 0, y: 0 });
      smoke('soot', x.seed + 70 + k, im.t, 1800, g.x, g.y - hp * 0.05, 5, 0.06, 0.28, 0.1, { x: 0.15, y: -1.2 }, 0.8);
    }
    drawInterceptLabel(ctx, x, t, v);
  }

  /** Short streaks of light from one aircraft (or the ground) to another. */
  function tracers(from: Pt, to: Pt, t0: number, seed: number) {
    ctx.strokeStyle = '#f3b562'; ctx.lineWidth = Math.max(1, hp * 0.024); ctx.lineCap = 'round';
    for (let j = 0; j < 4; j++) {
      const k = (t - t0 - j * 55) / 170;
      if (k < 0 || k > 1) continue;
      const dx = to.x + (rnd(seed, j) - 0.5) * hp * 0.22 - from.x, dy = to.y + (rnd(seed, j + 7) - 0.5) * hp * 0.16 - from.y, back = Math.max(0, k - Math.min(0.4, hp * 0.2 / (Math.hypot(dx, dy) || 1)));
      ctx.globalAlpha = 0.9;
      ctx.beginPath(); ctx.moveTo(from.x + dx * back, from.y + dy * back); ctx.lineTo(from.x + dx * k, from.y + dy * k); ctx.stroke();
    }
    glow(t0, from.x, from.y, hp * 0.08, 90);
  }

  function capture(c: FxCapture) {
    const p = v.toScreen(c.at);
    if (v.far) { cloud(ctx, 'dust', c.city, t, c.t, 900, p.x, p.y, 5, 2, 7, 7, { x: 0, y: -3 }, 0.8, veil); return; }
    if (c.razed) {
      smoke('soot', c.city + 31, c.t, 2000, p.x, p.y - hp * 0.05, 7, 0.1, 0.42, 0.3, { x: 0.25, y: -1.4 }, 0.85);
      thrown('chip', c.city, c.t, p.x, p.y, 0.7, 14);
      if (c.orderedRaze) drawRazed(ctx, c, t, p, hp);
      return;
    }
    // The plate and the borders say who holds it now. Here only the dust comes off the walls.
    smoke('dust', c.city + 21, c.t, 1200, p.x, p.y + hp * 0.1, 9, 0.09, 0.3, 0.6, { x: 0, y: -0.15 }, 0.72);
    thrown('chip', c.city, c.t, p.x, p.y, 0.6, 9);
  }

  function loot(l: FxLoot) {
    const a = v.toScreen(l.at), b = v.toScreen(l.to);
    if (v.far) { cloud(ctx, 'dust', l.seed, t, l.t, 800, a.x, a.y, 4, 2, 6, 5, { x: 0, y: -2 }, 0.8, veil); return; }
    smoke('dust', l.seed, l.t, 1000, a.x, a.y + hp * 0.12, 5, 0.08, 0.26, 0.36, { x: (b.x - a.x) * 0.25 / hp, y: -0.15 }, 0.7);
    if (l.gold <= 0) return;
    const r = Math.max(2.5, hp * 0.06);
    for (let i = 0; i < 6; i++) {
      const t0 = l.t + 120 + i * 95 + rnd(l.seed, i) * 40, k = (t - t0) / 850;
      if (k < 0 || k > 1.2) continue;
      const kk = easeOut(Math.min(1, k)), sy = a.y + hp * 0.2;
      const x = a.x + (b.x + (rnd(l.seed, i + 10) - 0.5) * hp * 0.3 - a.x) * kk, y = sy + (b.y + (rnd(l.seed, i + 20) - 0.5) * hp * 0.2 - sy) * kk;
      const high = Math.sin(Math.PI * kk) * hp * (0.22 + rnd(l.seed, i + 30) * 0.1), alpha = k <= 1 ? Math.min(1, k * 6) : Math.max(0, 1 - (k - 1) / 0.2);
      stamp(softShadow(), x + high * 0.6, y, r * 1.2, r * 0.6, 0.55 * alpha);
      stamp(coinSprite(), x, y - high, r * (0.3 + 0.7 * Math.abs(Math.cos((t - t0) / 90 + i))), r, alpha);
    }
    ctx.save();
    drawLootAmount(ctx, l, t, a, hp);
    ctx.restore();
  }

  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  playFx(plan, t, v, deathAt, {
    shot, clash, death, intercept, capture, loot,
    breach: (b) => {
      const p = v.cityGround?.(b.city);
      if (!p || v.far) return;
      thrown('chip', b.city, b.t + 60, p.x, p.y, 0.4, 10);
      smoke('dust', b.city + 11, b.t, 800, p.x, p.y, 4, 0.06, 0.2, 0.24, { x: 0, y: -0.12 }, 0.7);
    },
  });
  // Smoke trails, the shadows of arrows and the lines of small shot, each in one stroke.
  const thin = Math.max(1.2, mark * 0.028);
  ctx.globalAlpha = 1;
  ctx.strokeStyle = PLUME; ctx.lineWidth = mark * 0.035; ctx.stroke(plumes[0]!); ctx.lineWidth = mark * 0.08; ctx.stroke(plumes[1]!);
  ctx.lineWidth = thin * 1.6; ctx.strokeStyle = DARK.shadow; ctx.stroke(shades);
  ctx.lineWidth = thin; ctx.strokeStyle = DARK.wake; ctx.stroke(wakes);
  ctx.restore();
}

/** Struck brass, seen face on. */
const coinSprite = () => cachedSprite('table-coin', (g) => {
  const shade = g.createLinearGradient(14, 14, 82, 82);
  shade.addColorStop(0, '#f0dc9c'); shade.addColorStop(0.45, '#c1973b'); shade.addColorStop(1, '#6e4f18');
  g.fillStyle = shade;
  g.beginPath(); g.arc(48, 48, 45, 0, Math.PI * 2); g.fill();
  g.strokeStyle = 'rgba(94,66,20,0.55)'; g.lineWidth = 5;
  g.beginPath(); g.arc(48, 48, 35, 0, Math.PI * 2); g.stroke();
});
