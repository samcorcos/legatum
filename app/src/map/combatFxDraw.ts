// Drawing the combat plan (combatFx.ts) on the map canvas, in screen space, above the units and under the damage cues.
// The look is the atlas's (legatum-art): engraved arrows and trails, painted smoke and dust, and vellum for a flash.
// Soft washes, fire and stone are pre-rendered, so a late-game turn with dozens of fights stays cheap.
// Zoomed out (the far tier) the combat playback keeps only its strongest marks.
import { ARC, CAPTURE_MS, INTERCEPT_BURSTS, INTERCEPT_LABEL_MS, LOOT_MS, interceptEnd, interceptImpacts, interceptPoses, rnd, type AirPose, type CombatPlan, type Craft, type FxCapture, type FxClash, type FxDeath, type FxIntercept, type FxLoot, type FxShot, type Pt } from './combatFx';
import { FONTS } from './sprites';
import { UNIT_NAME } from '../data';
import { ATLAS } from './style';
import { airPlanImage } from '../unitArt';
import { tintedIcon } from '../icons';

const INK = ATLAS.tone.ink;
const INK2 = ATLAS.tone.ink2;
const VELLUM = ATLAS.tone.vellum;
const RED = ATLAS.tone.red;
const SPARK = ATLAS.tone.bad;
const GOOD = ATLAS.tone.good;
/** A tracer: a vermilion streak on a vellum halo, so it reads over sand, grass and sea alike. */
const TRACER = ATLAS.tone.red;

/** Effects are sized from the hex; this lifts them to read at trailer distance without swamping the units. */
const SIZE = 1.5;

export type Wash = 'dust' | 'smoke' | 'soot';
/** Light and shade pigments for each translucent wash. */
const WASH: Record<Wash, { light: string; shade: string }> = {
  dust: { light: '218,198,158', shade: '126,102,73' },
  smoke: { light: '208,210,201', shade: '92,101,104' },
  soot: { light: '148,139,122', shade: '56,50,43' },
};
const sprites = new Map<string, HTMLCanvasElement | null>();
const SPRITE = 96;

export function cachedSprite(key: string, paint: (g: CanvasRenderingContext2D) => void): HTMLCanvasElement | null {
  const existing = sprites.get(key);
  if (existing !== undefined) return existing;
  let canvas: HTMLCanvasElement | null = null;
  if (typeof document !== 'undefined') {
    const candidate = document.createElement('canvas');
    candidate.width = candidate.height = SPRITE;
    const g = candidate.getContext('2d');
    if (g) {
      paint(g);
      canvas = candidate;
    }
  }
  sprites.set(key, canvas);
  return canvas;
}

/** An elliptical dab with a broad feather and a slightly denser core. Only used to bake sprites. */
export function washDab(g: CanvasRenderingContext2D, x: number, y: number, rx: number, ry: number, rgb: string, alpha: number) {
  g.save();
  g.translate(x, y);
  g.scale(rx, ry);
  const gradient = g.createRadialGradient(0, 0, 0, 0, 0, 1);
  gradient.addColorStop(0, `rgba(${rgb},${alpha})`);
  gradient.addColorStop(0.42, `rgba(${rgb},${alpha * 0.8})`);
  gradient.addColorStop(0.76, `rgba(${rgb},${alpha * 0.28})`);
  gradient.addColorStop(1, `rgba(${rgb},0)`);
  g.fillStyle = gradient;
  g.fillRect(-1, -1, 2, 2);
  g.restore();
}

/** Broad pigment washes with smaller light and dark blooms breaking up the edges. */
function puffSprite(tone: Wash, variant: number): HTMLCanvasElement | null {
  return cachedSprite(`${tone}${variant}`, (g) => {
    const { light, shade } = WASH[tone];
    washDab(g, 48, 51, 39, 30, shade, 0.78);
    washDab(g, 43, 43, 33, 26, light, 0.54);
    for (let i = 0; i < 11; i++) {
      const angle = i * 2.4 + variant * 1.7;
      const reach = 9 + rnd(variant, i * 3) * 15;
      const x = 47 + Math.cos(angle) * reach;
      const y = 48 + Math.sin(angle) * reach * 0.73;
      const r = 9 + rnd(variant, i * 3 + 1) * 10;
      const lit = x + y < 95;
      washDab(g, x, y, r * 1.28, r, lit ? light : shade, 0.23 + rnd(variant, i * 3 + 2) * 0.25);
    }
  });
}

type Box = { x: number; y: number; w: number; h: number };
export interface FxView {
  toScreen(p: Pt): Pt;
  /** Hex radius on screen (px). */
  hexPx: number;
  far: boolean;
  w: number;
  h: number;
  colorOf(owner: number): string;
  cityGround?(id: number): Pt | null;
  /** What the cities' banners cover on screen, bars and meters included: a caption keeps clear of them, and on the 3D table smoke thins out over them. */
  plates?: readonly Box[];
  /** What the turn's damage figures cover on screen, those not showing yet included: the interception slip keeps clear of them. */
  figures?: readonly Box[];
  /** Where a shot leaves a modelled unit's weapon, on screen: its point, or its feathers where `tail` says so (3D only). A painted unit has none: its shot leaves its token. */
  muzzle?(s: FxShot): (Pt & { tail?: boolean }) | null;
  /** An aircraft of the fight at `t` on the 3D table: whether it is solid, how much of it shows, and where on screen a solid one is (null: not in the air). Without it all are painted. */
  plane?(of: FxShot | FxIntercept, which: 'striker' | 'fighter', t: number): { solid: boolean; share: number; at: Pt | null };
}

export const easeOut = (k: number) => 1 - (1 - k) * (1 - k);

function puff(ctx: CanvasRenderingContext2D, tone: Wash, seed: number, x: number, y: number, r: number, alpha: number) {
  if (alpha <= 0.01 || r <= 0.5) return;
  const variant = Math.floor(rnd(seed, 99) * 3);
  const s = sprites.get(`${tone}${variant}`) ?? puffSprite(tone, variant);
  if (!s) return;
  ctx.globalAlpha = Math.min(1, alpha);
  ctx.drawImage(s, x - r, y - r, r * 2, r * 2);
}

/** A cloud of puffs born at `t0` around (x, y): they spread, drift and fade. `veil` thins a puff over what must stay readable. */
export function cloud(ctx: CanvasRenderingContext2D, tone: Wash, seed: number, t: number, t0: number, life: number, x: number, y: number, n: number, r0: number, r1: number, spread: number, drift: Pt, alpha: number, veil?: (x: number, y: number, r: number) => number) {
  const dt = t - t0;
  if (dt < 0 || dt > life * 1.3) return;
  r0 *= SIZE; r1 *= SIZE; spread *= SIZE;
  for (let i = 0; i < n; i++) {
    const own = life * (0.75 + rnd(seed, i * 5 + 1) * 0.5);
    const k = dt / own;
    if (k >= 1) continue;
    const a = rnd(seed, i * 5 + 2) * Math.PI * 2;
    const d = spread * (0.35 + rnd(seed, i * 5 + 3) * 0.65) * easeOut(k);
    const px = x + Math.cos(a) * d + drift.x * k;
    const py = y + Math.sin(a) * d * 0.6 + drift.y * k;
    const r = r0 + (r1 - r0) * easeOut(k);
    puff(ctx, tone, seed + i, px, py, r, alpha * (1 - k) * (k < 0.08 ? k / 0.08 : 1) * (veil ? veil(px, py, r) : 1));
  }
}

/** Engraved burst: tapered ink wedges out from a point (a woodcut sunburst), one to three in red where the blow landed. */
export function rays(ctx: CanvasRenderingContext2D, seed: number, t: number, t0: number, x: number, y: number, r: number, n: number, red: number, life = 320) {
  const dt = t - t0;
  if (dt < 0 || dt > life) return;
  r *= SIZE;
  const k = dt / life;
  const grow = easeOut(Math.min(1, k * 2.4));
  ctx.globalAlpha = 1 - k * k;
  for (const [color, count] of [[INK, n], [RED, red]] as const) {
    if (!count) continue;
    ctx.beginPath();
    for (let i = 0; i < count; i++) {
      const isRed = color === RED;
      const a = (isRed ? 0.5 + i * 2.2 : (i + 0.5) / n * Math.PI * 2) + (rnd(seed, i + (isRed ? 50 : 0)) - 0.5) * 0.35;
      const inner = r * (0.22 + 0.45 * k);
      const outer = r * (0.5 + (0.5 + rnd(seed, i + 20) * 0.6) * grow);
      const half = Math.max(1.2, r * (isRed ? 0.07 : 0.05)) * (1 - k * 0.5);
      const ca = Math.cos(a), sa = Math.sin(a);
      ctx.moveTo(x + ca * inner - sa * half, y + sa * inner + ca * half);
      ctx.lineTo(x + ca * outer, y + sa * outer);
      ctx.lineTo(x + ca * inner + sa * half, y + sa * inner - ca * half);
      ctx.closePath();
    }
    ctx.fillStyle = color;
    ctx.fill();
  }
}

/** A vellum flash with a red heart: the instant of a hit, or a muzzle. */
export function flash(ctx: CanvasRenderingContext2D, t: number, t0: number, x: number, y: number, r: number, life = 150, heart = true) {
  const dt = t - t0;
  if (dt < 0 || dt > life) return;
  r *= SIZE;
  const k = dt / life;
  ctx.globalAlpha = 0.9 * (1 - k);
  ctx.fillStyle = VELLUM;
  ctx.beginPath(); ctx.arc(x, y, r * (0.6 + 0.6 * k), 0, Math.PI * 2); ctx.fill();
  if (heart) {
    ctx.globalAlpha = 1 - k;
    ctx.fillStyle = SPARK;
    ctx.beginPath(); ctx.arc(x, y, r * 0.16 * (1 - 0.5 * k), 0, Math.PI * 2); ctx.fill();
  }
}

/** Specks thrown up by a heavy blow, falling back. */
export function debris(ctx: CanvasRenderingContext2D, seed: number, t: number, t0: number, x: number, y: number, r: number, n: number, color = INK) {
  const dt = t - t0;
  const life = 620;
  if (dt < 0 || dt > life) return;
  r *= SIZE;
  const k = dt / life;
  ctx.globalAlpha = 1 - k;
  ctx.fillStyle = color;
  ctx.beginPath();
  for (let i = 0; i < n; i++) {
    const a = -Math.PI * (0.1 + rnd(seed, i + 70) * 0.8);
    const v = r * (0.8 + rnd(seed, i + 80) * 0.9);
    const px = x + Math.cos(a) * v * k;
    const py = y + Math.sin(a) * v * k + r * 1.6 * k * k;
    const s = 1.5 + rnd(seed, i + 90) * 2;
    ctx.rect(px - s / 2, py - s / 2, s, s);
  }
  ctx.fill();
}

export function ring(ctx: CanvasRenderingContext2D, t: number, t0: number, x: number, y: number, r0: number, r1: number, life: number, color: string, width: number) {
  const dt = t - t0;
  if (dt < 0 || dt > life) return;
  const k = dt / life;
  const r = r0 + (r1 - r0) * easeOut(k);
  ctx.globalAlpha = (1 - k) * 0.9;
  ctx.lineWidth = width + 3;
  ctx.strokeStyle = VELLUM;
  ctx.beginPath(); ctx.ellipse(x, y, r, r * 0.72, 0, 0, Math.PI * 2); ctx.stroke();
  ctx.lineWidth = width * (1 - k * 0.6);
  ctx.strokeStyle = color;
  ctx.stroke();
}

/** A point on a shot's arc at k in [0, 1], with the direction of travel. */
function arcAt(a: Pt, b: Pt, height: number, k: number): { p: Pt; d: Pt } {
  const p = { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k - 4 * height * k * (1 - k) };
  const d = { x: b.x - a.x, y: b.y - a.y - 4 * height * (1 - 2 * k) };
  const len = Math.hypot(d.x, d.y) || 1;
  return { p, d: { x: d.x / len, y: d.y / len } };
}

export const PER_SHOT: Record<FxShot['kind'], number> = { arrows: 6, bolts: 3, shot: 4, stone: 1, ball: 1, shell: 1, rocket: 1, drone: 1, bombs: 3 };
export const GUNPOWDER = new Set<FxShot['kind']>(['shot', 'ball', 'shell', 'rocket']);
export const HEAVY = new Set<FxShot['kind']>(['stone', 'ball', 'shell', 'rocket', 'bombs']);

/** One shot: its missiles in flight (into the shared stroke paths), and its launch and impact effects. */
function drawShot(ctx: CanvasRenderingContext2D, s: FxShot, t: number, v: FxView, shafts: Path2D, heads: Path2D, trails: Path2D) {
  const a = v.toScreen(s.from), b = v.toScreen(s.to);
  const hp = v.hexPx;
  const dist = Math.hypot(b.x - a.x, b.y - a.y);
  const height = ARC[s.kind] * dist + (s.kind === 'shot' ? 0 : hp * 0.15);
  const n = s.city && s.kind === 'arrows' ? 9 : PER_SHOT[s.kind];
  const impactT = s.launch + s.flight;
  const sx = (b.x - a.x) / (dist || 1), sy = (b.y - a.y) / (dist || 1);
  if (v.far) {
    const k = (t - s.launch) / s.flight;
    if (k > 0 && k < 1) {
      const { p } = arcAt(a, b, height, k);
      ctx.globalAlpha = 1; ctx.fillStyle = INK;
      ctx.beginPath(); ctx.arc(p.x, p.y, 1.8, 0, Math.PI * 2); ctx.fill();
    }
    ring(ctx, t, impactT, b.x, b.y, 2, 9, 420, s.hit ? RED : INK, 1.5);
    return;
  }
  // The muzzle: flash and a bank of grey-blue smoke for gunpowder; for a city, from its wall.
  const m = v.muzzle?.(s);
  if (GUNPOWDER.has(s.kind)) {
    const o = m ? { x: m.x - sx * hp * 0.3, y: m.y - sy * hp * 0.3 + hp * 0.2 } : a;
    flash(ctx, t, s.launch, o.x + sx * hp * 0.3, o.y + sy * hp * 0.3 - hp * 0.2, hp * (s.kind === 'shot' ? 0.16 : 0.26), 110, false);
    rays(ctx, s.seed + 1, t, s.launch, o.x + sx * hp * 0.35, o.y + sy * hp * 0.35 - hp * 0.2, hp * (s.kind === 'shot' ? 0.22 : 0.36), 7, 0, 160);
    // The bank of smoke rolls out in front of the muzzle and lifts, so the gun stays visible behind it.
    cloud(ctx, 'smoke', s.seed, t, s.launch, s.kind === 'shot' ? 1000 : 1350, o.x + sx * hp * 0.6, o.y + sy * hp * 0.6 - hp * 0.3,
      s.kind === 'shot' ? 3 : 5, hp * 0.12, hp * (s.kind === 'shot' ? 0.32 : 0.42), hp * 0.3, { x: sx * hp * 0.5, y: -hp * 0.6 }, 1);
  }
  for (let j = 0; j < n; j++) {
    const lj = s.launch + (n > 1 ? j * 26 + rnd(s.seed, j + 10) * 40 : 0);
    const fj = s.flight * (n > 1 ? 0.94 + rnd(s.seed, j + 11) * 0.12 : 1);
    const k = (t - lj) / fj;
    if (k < 0) continue;
    // Each missile leaves from across the shooter's figure (or along the wall) and lands across the target hex.
    const spread = s.city ? 0.42 : n > 1 ? 0.22 : 0;
    const off = (rnd(s.seed, j + 12) - 0.5) * 2 * spread * hp;
    const from = m ?? { x: a.x - sy * off, y: a.y + sx * off - hp * 0.25 };
    const land = n > 1 ? 0.34 : 0.1;
    const to = { x: b.x + (rnd(s.seed, j + 13) - 0.5) * 2 * land * hp, y: b.y + (rnd(s.seed, j + 14) - 0.5) * 1.4 * land * hp };
    if (k < 1) {
      const { p, d } = arcAt(from, to, height * (0.9 + rnd(s.seed, j + 15) * 0.2), k);
      switch (s.kind) {
        case 'arrows': case 'bolts': {
          const len = Math.max(6, hp * (s.kind === 'bolts' ? 0.42 : 0.34));
          shafts.moveTo(p.x - d.x * len, p.y - d.y * len); shafts.lineTo(p.x, p.y);
          // Fletching and a head: a tick each side of the tail, a small barb at the tip.
          const tx = p.x - d.x * len, ty = p.y - d.y * len, f = len * 0.28;
          shafts.moveTo(tx, ty); shafts.lineTo(tx - d.x * f - d.y * f * 0.7, ty - d.y * f + d.x * f * 0.7);
          shafts.moveTo(tx, ty); shafts.lineTo(tx - d.x * f + d.y * f * 0.7, ty - d.y * f - d.x * f * 0.7);
          const hl = len * 0.22;
          heads.moveTo(p.x + d.x * hl * 0.6, p.y + d.y * hl * 0.6);
          heads.lineTo(p.x - d.x * hl - d.y * hl * 0.45, p.y - d.y * hl + d.x * hl * 0.45);
          heads.lineTo(p.x - d.x * hl + d.y * hl * 0.45, p.y - d.y * hl - d.x * hl * 0.45);
          heads.closePath();
          break;
        }
        case 'shot': {
          const len = hp * 0.5;
          trails.moveTo(p.x - d.x * len, p.y - d.y * len); trails.lineTo(p.x, p.y);
          break;
        }
        case 'drone': {
          // A painted combat drone (the swarm's own art), bobbing on its way in, turned toward its target.
          const img = airPlanImage('drone');
          if (!img) break;
          const bob = Math.sin(k * 18) * hp * 0.03, w = hp * 0.55, h = w * img.naturalHeight / img.naturalWidth;
          ctx.globalAlpha = 1;
          ctx.drawImage(img, p.x - w / 2, p.y + bob - h / 2, w, h);
          break;
        }
        case 'bombs': {
          // Bombs fall from the aircraft overhead: a short drop, nose down (the aircraft is drawn once, below).
          const top = { x: to.x, y: to.y - hp * AIR_HEIGHT };
          const fall = k * k;
          const bx = top.x + (to.x - top.x) * fall, by = top.y + (to.y - top.y) * fall;
          ctx.globalAlpha = 1; ctx.fillStyle = INK; ctx.strokeStyle = VELLUM; ctx.lineWidth = 2;
          ctx.beginPath(); ctx.ellipse(bx, by, hp * 0.04, hp * 0.09, -0.35, 0, Math.PI * 2); ctx.stroke(); ctx.fill();
          break;
        }
        default: {
          // Stone, ball or shell: the body, its shadow on the ground, and a smoke trail behind a shell.
          const r = hp * (s.kind === 'stone' ? 0.15 : s.kind === 'ball' ? 0.11 : 0.09);
          const gx = from.x + (to.x - from.x) * k, gy = from.y + (to.y - from.y) * k + hp * 0.25;
          ctx.globalAlpha = 0.12 + 0.18 * k; ctx.fillStyle = INK;
          ctx.beginPath(); ctx.ellipse(gx, gy, r * 1.2, r * 0.45, 0, 0, Math.PI * 2); ctx.fill();
          if (s.kind === 'shell' || s.kind === 'rocket') {
            for (let i = 1; i < 9; i++) {
              const ki = i / 9;
              if (ki > k) break;
              const born = lj + ki * fj;
              const q = arcAt(from, to, height, ki).p;
              const age = Math.min(1, (t - born) / 650);
              puff(ctx, 'smoke', s.seed + i * 3, q.x, q.y - age * hp * 0.3, hp * (0.08 + age * 0.16), 0.7 * (1 - age));
            }
          } else if (s.kind === 'ball') {
            const q0 = arcAt(from, to, height, Math.max(0, k - 0.25)).p, q1 = arcAt(from, to, height, Math.max(0, k - 0.12)).p;
            trails.moveTo(q0.x, q0.y); trails.quadraticCurveTo(q1.x, q1.y, p.x, p.y);
          }
          ctx.globalAlpha = 1;
          ctx.fillStyle = s.kind === 'stone' ? INK2 : INK;
          ctx.beginPath(); ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
          ctx.lineWidth = 2.5; ctx.strokeStyle = VELLUM; ctx.stroke();
          ctx.fill();
          ctx.lineWidth = 1; ctx.strokeStyle = INK; ctx.stroke();
          if (s.kind === 'stone') {
            // Hatching on the stone, turning as it flies.
            const spin = k * 9;
            ctx.strokeStyle = VELLUM; ctx.lineWidth = 0.8;
            ctx.beginPath(); ctx.moveTo(p.x + Math.cos(spin) * r * 0.6, p.y + Math.sin(spin) * r * 0.6); ctx.lineTo(p.x - Math.cos(spin + 0.4) * r * 0.5, p.y - Math.sin(spin + 0.4) * r * 0.5); ctx.stroke();
          }
        }
      }
      // An ink trail behind an arrow or bolt, fading toward the bow.
      if (s.kind === 'arrows' || s.kind === 'bolts') {
        const k0 = Math.max(0, k - 0.22);
        const q0 = arcAt(from, to, height, k0).p, q1 = arcAt(from, to, height, (k0 + k) / 2).p;
        trails.moveTo(q0.x, q0.y); trails.quadraticCurveTo(q1.x, q1.y, p.x, p.y);
      }
    } else if ((s.kind === 'arrows' || s.kind === 'bolts') && t - (lj + fj) < 420) {
      // Landed: the shaft stands in the ground a moment, then the frame moves on.
      const age = (t - (lj + fj)) / 420;
      const { d } = arcAt(from, to, height, 1);
      const len = Math.max(4, hp * 0.17);
      ctx.globalAlpha = 1 - age;
      ctx.strokeStyle = INK; ctx.lineWidth = 1.2;
      ctx.beginPath(); ctx.moveTo(to.x - d.x * len, to.y - d.y * len); ctx.lineTo(to.x, to.y); ctx.stroke();
    }
  }
  if (s.kind === 'bombs') drawAircraft(ctx, s, t, b, hp);
  // Impact.
  const heavy = HEAVY.has(s.kind) || (s.atCity && s.kind !== 'arrows');
  if (heavy) {
    flash(ctx, t, impactT, b.x, b.y - hp * 0.15, hp * 0.32, 170, s.hit);
    rays(ctx, s.seed, t, impactT, b.x, b.y - hp * 0.15, hp * 0.75, 12, s.hit ? 3 : 0, 380);
    ring(ctx, t, impactT, b.x, b.y, hp * 0.3, hp * 1.4, 520, INK, 2);
    cloud(ctx, 'dust', s.seed + 5, t, impactT, 1000, b.x, b.y, 5, hp * 0.14, hp * 0.42, hp * 0.7, { x: 0, y: -hp * 0.45 }, 0.95);
    debris(ctx, s.seed, t, impactT, b.x, b.y - hp * 0.1, hp * 0.9, 12, s.atCity ? INK2 : INK);
    if (s.kind === 'shell' || s.kind === 'rocket' || s.kind === 'bombs') cloud(ctx, 'soot', s.seed + 9, t, impactT + 60, 1500, b.x, b.y - hp * 0.2, 5, hp * 0.18, hp * 0.6, hp * 0.25, { x: hp * 0.1, y: -hp * 1.1 }, 0.85);
  } else {
    cloud(ctx, 'dust', s.seed + 5, t, impactT, 700, b.x, b.y + hp * 0.1, s.kind === 'shot' ? 3 : 4, hp * 0.1, hp * 0.32, hp * 0.4, { x: sx * hp * 0.15, y: -hp * 0.12 }, 0.8);
    if (s.hit) rays(ctx, s.seed, t, impactT, b.x, b.y - hp * 0.25, hp * 0.42, 5, 2, 260);
  }
}

/**
 * The strike's aircraft: its painted plan-view sprite (`assets/units/air`, the same aircraft as its miniature) crossing
 * high over the target on its way from its base, its shadow sliding over the ground below, dropping its bombs as it passes.
 */
export const AIR_HEIGHT = 1.8;
/** How wide each aircraft flies, in hexes, along its longer side (a Bomber's span against a Fighter's). */
const AIR_SPAN: Record<NonNullable<FxShot['craft']>, number> = { Biplane: 1.0, Fighter: 1.1, JetFighter: 1.1, Bomber: 1.6, JetBomber: 1.6, StealthFighter: 1.2, StealthBomber: 1.7 };
/** One clock for the painted pass and for hiding the selected hangar miniature while it flies. */
export function aircraftPassProgress(s: FxShot, t: number): number | null {
  if (s.kind !== 'bombs') return null;
  const pass = s.flight * 2.6;
  if (pass <= 0) return null;
  const k = (t - (s.launch - pass / 2)) / pass;
  return k >= 0 && k <= 1 ? k : null;
}
/** Draws an aircraft's shadow on the ground at (x, y): the 3D table's own, in place of the engraved map's soft oval. */
export type AirShade = (craft: Craft, x: number, y: number, ang: number, size: number, alpha: number) => void;
export function drawAircraft(ctx: CanvasRenderingContext2D, s: FxShot, t: number, b: Pt, hp: number, shade?: AirShade, share = 1) {
  // Over the target when it releases (the launch), so the bombs fall straight down onto it.
  const k = aircraftPassProgress(s, t);
  if (k == null) return;
  const a0 = s.from, dx0 = s.to.x - a0.x, dy0 = s.to.y - a0.y, d0 = Math.hypot(dx0, dy0) || 1;
  const ux = dx0 / d0, uy = dy0 / d0;
  const run = hp * 5.5;
  const cx = b.x + ux * run * (k - 0.5), cy = b.y - hp * AIR_HEIGHT + uy * run * (k - 0.5);
  const fade = Math.min(1, k * 6, (1 - k) * 6) * share;
  const ang = Math.atan2(uy, ux);
  const craft = s.craft ?? 'Bomber';
  // Shadow on the ground.
  if (shade) shade(craft, cx + hp * 0.5, cy + hp * AIR_HEIGHT, ang, hp * AIR_SPAN[craft], fade);
  else {
    ctx.globalAlpha = 0.16 * fade; ctx.fillStyle = INK;
    ctx.beginPath(); ctx.ellipse(cx + hp * 0.5, cy + hp * AIR_HEIGHT, hp * 0.6, hp * 0.18, ang, 0, Math.PI * 2); ctx.fill();
  }
  const img = airPlanImage(craft);
  if (!img) return;
  const sc = hp * AIR_SPAN[craft] / Math.max(img.naturalWidth, img.naturalHeight);
  ctx.save();
  ctx.translate(cx, cy); ctx.rotate(ang);
  ctx.globalAlpha = fade;
  ctx.drawImage(img, -img.naturalWidth * sc / 2, -img.naturalHeight * sc / 2, img.naturalWidth * sc, img.naturalHeight * sc);
  ctx.restore();
}

/** One aircraft of an interception as drawn: lifted by its altitude, banked (the sprite foreshortened across its wings), its shadow on the ground. */
export function drawPlane(ctx: CanvasRenderingContext2D, craft: Craft, pose: AirPose, v: FxView, shade?: AirShade) {
  const hp = v.hexPx;
  const g = v.toScreen(pose);
  const lift = hp * AIR_HEIGHT * pose.alt;
  if (shade) shade(craft, g.x + hp * 0.5 * pose.alt, g.y, pose.ang, hp * AIR_SPAN[craft], pose.alpha * (0.4 + 0.6 * pose.alt));
  else {
    ctx.globalAlpha = 0.16 * pose.alpha * (0.4 + 0.6 * pose.alt); ctx.fillStyle = INK;
    ctx.beginPath(); ctx.ellipse(g.x + hp * 0.5 * pose.alt, g.y, hp * 0.5, hp * 0.15, pose.ang, 0, Math.PI * 2); ctx.fill();
  }
  const img = airPlanImage(craft);
  if (!img) return;
  const sc = hp * AIR_SPAN[craft] * (0.82 + 0.18 * pose.alt) / Math.max(img.naturalWidth, img.naturalHeight);
  ctx.save();
  ctx.translate(g.x, g.y - lift); ctx.rotate(pose.ang);
  ctx.scale(1, Math.max(0.42, Math.abs(Math.cos(pose.roll))));
  ctx.globalAlpha = pose.alpha;
  ctx.drawImage(img, -img.naturalWidth * sc / 2, -img.naturalHeight * sc / 2, img.naturalWidth * sc, img.naturalHeight * sc);
  ctx.restore();
}

/** Smoke streaming behind a damaged or falling aircraft: puffs left where it was a moment ago, spreading and thinning. */
export function drawTrail(ctx: CanvasRenderingContext2D, x: FxIntercept, which: 'striker' | 'fighter', t: number, v: FxView, seed: number) {
  const hp = v.hexPx;
  for (let i = 9; i >= 1; i--) {
    const p = interceptPoses(x, t - i * 65)[which];
    if (!p || p.smoke <= 0) continue;
    const own = v.plane?.(x, which, t - i * 65);
    if (own?.solid && !own.at) continue;
    const g = own?.solid ? own.at! : airAt(p, v);
    const fall = p.smoke >= 1;
    puff(ctx, fall ? 'soot' : 'smoke', seed + i, g.x + (rnd(seed, i) - 0.5) * hp * 0.08, g.y - hp * 0.03 * i, hp * (0.07 + 0.03 * i) * SIZE, p.smoke * p.alpha * (own?.share ?? 1) * (fall ? 0.7 : 0.45) * (1 - i / 10));
  }
}

/** Tracer fire from one aircraft (or the ground) to another during a burst: short dashes of light that cross in a blink. */
function drawTracers(ctx: CanvasRenderingContext2D, from: Pt, to: Pt, t: number, t0: number, seed: number, hp: number) {
  for (let j = 0; j < 4; j++) {
    const k = (t - t0 - j * 55) / 170;
    if (k < 0 || k > 1) continue;
    const sx = (rnd(seed, j) - 0.5) * hp * 0.22, sy = (rnd(seed, j + 7) - 0.5) * hp * 0.16;
    const ex = to.x + sx, ey = to.y + sy;
    const dx = ex - from.x, dy = ey - from.y, d = Math.hypot(dx, dy) || 1;
    const len = Math.min(d * 0.4, hp * 0.22);
    const hx = from.x + dx * k, hy = from.y + dy * k;
    ctx.globalAlpha = 0.85; ctx.strokeStyle = VELLUM; ctx.lineWidth = 3.2;
    ctx.beginPath(); ctx.moveTo(hx - dx / d * len, hy - dy / d * len); ctx.lineTo(hx, hy); ctx.stroke();
    ctx.globalAlpha = 1; ctx.strokeStyle = TRACER; ctx.lineWidth = 1.5;
    ctx.stroke();
  }
  flash(ctx, t, t0, from.x, from.y, hp * 0.05, 90, false);
}

/** The air position (screen) of a pose: its ground point lifted by its altitude. */
export const airAt = (p: AirPose, v: FxView): Pt => { const g = v.toScreen(p); return { x: g.x, y: g.y - v.hexPx * AIR_HEIGHT * p.alt }; };

/** "Intercepted", with what came of it, on a vellum slip over the meeting: the one line that says what the map just showed. */
export function interceptCaption(x: FxIntercept): string {
  const whose = (mine: boolean, kind: string) => (mine ? `Your ${kind}` : kind);
  if (x.strikerDown && x.fighterDown) return 'Both aircraft shot down';
  if (x.strikerDown) return `${whose(x.strikerMine, UNIT_NAME[x.striker])} shot down`;
  if (x.fighterDown) return `${whose(x.fighterMine, UNIT_NAME[x.fighter!])} shot down`;
  return x.dogfight ? 'Both Fighters engaged' : 'The strike did not land';
}

/** Bad news for the viewer: one of its aircraft lost, or its strike met with nothing to show for it. */
export function interceptBad(x: FxIntercept): boolean {
  if (x.strikerDown && x.strikerMine || x.fighterDown && x.fighterMine) return true;
  if (x.strikerDown || x.fighterDown) return false;
  return !x.dogfight && x.strikerMine && !x.fighterMine;
}

/** The point the tracers and the caption see, including the painted fallback while a pack loads. */
export function visibleAirAt(p: AirPose | null, v: FxView, plane?: ReturnType<NonNullable<FxView['plane']>>): Pt | null {
  return plane && plane.share <= 0 ? null : plane?.solid ? plane.at : p && airAt(p, v);
}

/** Fix the row for the whole exchange. A fighter alone already includes its offset from the striker. */
function slipMeeting(x: FxIntercept, v: FxView, ground: Pt) {
  const paintedY = ground.y - v.hexPx * AIR_HEIGHT;
  const away = !v.plane && x.base.x > x.meet.x ? -1 : 1;
  if (v.far) return { airY: ground.y, rise: 0, away };
  const at = (which: 'striker' | 'fighter', t: number) =>
    x[which] && visibleAirAt(interceptPoses(x, t)[which], v, v.plane?.(x, which, t));
  const striker = at('striker', x.tMeet), fighter = at('fighter', x.tMeet);
  const airY = striker?.y ?? fighter?.y ?? paintedY;
  const rise = Math.max(0, airY - (fighter?.y ?? airY), airY - (at('fighter', x.tOut)?.y ?? airY));
  // On the table the base can be out of sight. Break ties away from the visible fighter instead.
  return { airY, rise, away: v.plane && fighter && fighter.x > ground.x ? -1 : away };
}

/** Where the slip may stand, first choice first: hexes aside from the meeting, on the side away from the Fighter's city, and up from its usual height. */
const SLIP_SPOTS: readonly Pt[] = [0, 1].flatMap((y) => [0.9, -0.9, 2.2, -2.2].map((x) => ({ x, y })));
const SLIP_LIFT = 5;
const EDGE_SLIP_SPOTS: readonly Pt[] = [
  ...SLIP_SPOTS,
  // At the top edge both rows can land at the same height. Try wider spots last to keep the result near the fight.
  { x: 3.2, y: 0 }, { x: -3.2, y: 0 },
];
/** Zoomed out, where nothing flies: over the meeting, under it, further off, then beside it. */
const SLIP_SPOTS_FAR: readonly Pt[] = [...[0, -3.2, 1.6, -4.8, 3.2].map((y) => ({ x: 0, y })), ...[0, -1.5].flatMap((y) => [6, -6].map((x) => ({ x, y })))];
/** The spot each slip took and its offset from the meeting: it stays put while the view pans and zooms, unless it comes to hide more. */
const slipSpots = new WeakMap<FxIntercept, { hexPx: number; far: boolean; spot: Pt; offset: Pt }>();
/** How much of `b` lies under `a` (0 to 1). */
const under = (a: Box, b: Box) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)) / (b.w * b.h);

/** The first of the slip's spots clear of both aircraft for as long as it is up, of the banners and of the damage figures; else the one that hides least. `box`: the slip at a spot, its result told. */
function slipSpot(x: FxIntercept, v: FxView, box: (spot: Pt) => Box): Pt {
  const kept = slipSpots.get(x);
  // Panning normally moves everything together. At an edge the slip can move relative to the fight.
  const centre = v.toScreen(x.meet);
  const offset = (spot: Pt) => {
    const b = box(spot);
    return { x: b.x - centre.x, y: b.y - centre.y };
  };
  // A table camera can rotate or load a solid pack without moving the meeting.
  if (!v.plane && kept?.hexPx === v.hexPx && kept.far === v.far) {
    const p = offset(kept.spot);
    if (Math.abs(p.x - kept.offset.x) < 0.5 && Math.abs(p.y - kept.offset.y) < 0.5) return kept.spot;
  }
  const flying: { box: Box; alpha: number }[] = [];
  if (!v.far) for (let dt = 0; dt < INTERCEPT_LABEL_MS; dt += 100) {
    const t = x.tMeet + dt, poses = interceptPoses(x, t);
    for (const which of ['striker', 'fighter'] as const) {
      const craft = x[which], p = poses[which];
      if (!craft || !p) continue;
      const plane = v.plane?.(x, which, t), at = visibleAirAt(p, v, plane);
      if (!at) continue;
      const r = AIR_SPAN[craft] * v.hexPx * 0.42;
      flying.push({ box: { x: at.x - r, y: at.y - r, w: 2 * r, h: 2 * r }, alpha: p.alpha * (plane?.share ?? 1) });
    }
  }
  const over = (spot: Pt) => {
    const b = box(spot);
    return {
      aircraft: flying.reduce((sum, f) => sum + f.alpha * under(b, f.box), 0),
      marks: (v.plates ?? []).reduce((sum, p) => sum + 10 * under(p, b), 0) + (v.figures ?? []).reduce((sum, f) => sum + 3 * under(b, f), 0),
    };
  };
  let best = { spot: { x: 0, y: 0 }, aircraft: Infinity, marks: 0 };
  const spots = v.far ? SLIP_SPOTS_FAR : box({ x: 0, y: 1 }).y === SLIP_LIFT ? EDGE_SLIP_SPOTS : SLIP_SPOTS;
  for (const spot of spots) {
    const cost = over(spot);
    if (cost.aircraft + cost.marks < best.aircraft + best.marks - 0.05) best = { spot, ...cost };
  }
  if (kept?.far === v.far) {
    // A wingtip grazing the caption needn't move it. Compare with the clearest spot now,
    // never with the overlap forced by an earlier camera position.
    const now = over(kept.spot);
    if (now.aircraft < best.aircraft + 0.35 && now.marks < best.marks + 0.05) best = { spot: kept.spot, ...now };
  }
  slipSpots.set(x, { hexPx: v.hexPx, far: v.far, offset: offset(best.spot), spot: best.spot });
  return best.spot;
}

export function drawInterceptLabel(ctx: CanvasRenderingContext2D, x: FxIntercept, t: number, v: FxView) {
  const dt = t - x.tMeet;
  if (dt < 0 || dt > INTERCEPT_LABEL_MS) return;
  const R = v.hexPx;
  const c = v.toScreen(x.meet);
  const inA = easeOut(Math.min(1, dt / 300));
  const alpha = inA * Math.min(1, (INTERCEPT_LABEL_MS - dt) / 450);
  const size = Math.round(Math.max(14, Math.min(22, R * 0.5)));
  const sub = Math.max(12, Math.round(size * 0.68));
  const { airY, rise, away } = slipMeeting(x, v, c);
  const over = v.far ? 1.1 * R : Math.max(1.45 * R, rise + 0.65 * R + size);
  const caption = interceptCaption(x);
  ctx.save();
  ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
  ctx.font = `600 ${size}px ${FONTS.atlas.display}`;
  const title = x.dogfight ? 'Dogfight' : 'Intercepted';
  const w1 = ctx.measureText(title).width;
  ctx.font = `500 ${sub}px ${FONTS.atlas.display}`;
  const w2 = ctx.measureText(caption).width;
  // What came of it, once the exchange is over: until then the slip says only that the strike was met, and is no bigger.
  const told = easeOut(Math.min(1, Math.max(0, (t - x.tOut) / 300)));
  const tw = w1 + Math.max(0, w2 - w1) * told, padX = size * 0.55;
  const most = Math.max(w1, w2) + padX * 2;
  // Fit the final two lines and the 5px entrance lift before scoring overlaps. An offscreen fight
  // still travels off the map with its caption, instead of leaving a label stuck to the edge.
  const height = size * 1.12 + sub * 1.15;
  const box = (spot: Pt): Box => {
    const left = c.x + away * R * spot.x - most / 2;
    const top = airY - over - R * spot.y - size * 0.9;
    return {
      x: Math.max(Math.min(0, c.x), Math.min(Math.max(v.w, c.x) - most, left)),
      // The aircraft can still be in sight when the meeting's ground hex is below the screen.
      y: Math.max(SLIP_LIFT + Math.min(0, c.y), Math.min(Math.max(v.h, airY) - height, top)),
      w: most, h: height,
    };
  };
  const rect = box(slipSpot(x, v, box));
  const cx = rect.x + most / 2, cy = rect.y + size * 0.9 - (1 - inA) * SLIP_LIFT;
  const top = cy - size * 0.9, hgt = size * 1.25 + (sub * 1.15 - size * 0.13) * told;
  ctx.globalAlpha = alpha * 0.92; ctx.fillStyle = VELLUM;
  ctx.fillRect(cx - tw / 2 - padX, top, tw + padX * 2, hgt);
  ctx.globalAlpha = alpha; ctx.strokeStyle = 'rgba(43,36,25,0.55)'; ctx.lineWidth = 0.75;
  ctx.strokeRect(cx - tw / 2 - padX + 0.5, top + 0.5, tw + padX * 2 - 1, hgt - 1);
  ctx.fillStyle = INK;
  ctx.font = `600 ${size}px ${FONTS.atlas.display}`;
  ctx.fillText(title, cx, cy);
  // The words wait until the slip has room for them.
  ctx.globalAlpha = alpha * Math.max(0, told * 4 - 3);
  ctx.fillStyle = interceptBad(x) ? RED : x.strikerDown || x.fighterDown ? GOOD : INK2;
  ctx.font = `500 ${sub}px ${FONTS.atlas.display}`;
  ctx.fillText(caption, cx, cy + sub * 1.15);
  ctx.restore();
}

function drawIntercept(ctx: CanvasRenderingContext2D, x: FxIntercept, t: number, v: FxView) {
  const hp = v.hexPx;
  if (v.far) {
    const m = v.toScreen(x.meet);
    ring(ctx, t, x.tMeet, m.x, m.y, 3, 12, 520, INK, 2);
    drawInterceptLabel(ctx, x, t, v);
    return;
  }
  const now = interceptPoses(x, t);
  drawTrail(ctx, x, 'striker', t, v, x.seed);
  if (x.fighter) drawTrail(ctx, x, 'fighter', t, v, x.seed + 50);
  // The exchange: the Fighter's guns from behind the striker (its gunners answering when the Fighter is hit), or the Air Defence's from the city.
  for (const [i, b] of INTERCEPT_BURSTS.entries()) {
    const t0 = x.tMeet + b;
    if (t < t0 || t > t0 + 400) continue;
    const s = interceptPoses(x, t).striker;
    if (!s) continue;
    const sAir = airAt(s, v);
    if (x.fighter) {
      const f = now.fighter;
      if (!f) continue;
      const fAir = airAt(f, v);
      const nose = { x: fAir.x + Math.cos(f.ang) * hp * 0.3, y: fAir.y + Math.sin(f.ang) * hp * 0.3 };
      drawTracers(ctx, nose, sAir, t, t0, x.seed + i * 11, hp);
      if (x.fighterHit && i > 0) drawTracers(ctx, sAir, fAir, t, t0 + 120, x.seed + i * 13, hp);
      if (x.fighterHit && i > 0) rays(ctx, x.seed + i, t, t0 + 290, fAir.x, fAir.y, hp * 0.3, 5, 1, 220);
    } else {
      const g = v.toScreen(x.base);
      drawTracers(ctx, { x: g.x, y: g.y - hp * 0.2 }, sAir, t, t0, x.seed + i * 11, hp);
      // Flak bursting around the striker.
      for (let j = 0; j < 3; j++) {
        const ft = t0 + 140 + j * 80;
        cloud(ctx, 'soot', x.seed + i * 5 + j, t, ft, 700, sAir.x + (rnd(x.seed, i * 9 + j) - 0.5) * hp * 0.9, sAir.y + (rnd(x.seed, i * 9 + j + 3) - 0.5) * hp * 0.6, 2, hp * 0.05, hp * 0.16, hp * 0.12, { x: 0, y: -hp * 0.1 }, 0.85);
        flash(ctx, t, ft, sAir.x + (rnd(x.seed, i * 9 + j) - 0.5) * hp * 0.9, sAir.y + (rnd(x.seed, i * 9 + j + 3) - 0.5) * hp * 0.6, hp * 0.06, 110, false);
      }
    }
    if (x.strikerHit && i > 0) rays(ctx, x.seed + i + 30, t, t0 + 170, sAir.x, sAir.y, hp * 0.32, 5, 1, 220);
  }
  if (x.fighter && now.fighter) drawPlane(ctx, x.fighter, now.fighter, v);
  if (now.striker) drawPlane(ctx, x.striker, now.striker, v);
  // A burning glint on the one going down.
  for (const [p, down] of [[now.striker, x.strikerDown], [now.fighter, x.fighterDown]] as const) {
    if (!p || !down || t < x.tOut) continue;
    const a = airAt(p, v);
    if (Math.floor((t - x.tOut) / 120) % 2 === 0) flash(ctx, t, x.tOut + Math.floor((t - x.tOut) / 120) * 120, a.x, a.y, hp * 0.07, 120, true);
  }
  // Where it comes down, on open ground short of the target: a crash, not a bomb's blast (no burst or ring), a small
  // flash, thrown wreckage and a column of smoke rising.
  for (const [k, im] of interceptImpacts(x).entries()) {
    const g = v.toScreen(im.at);
    flash(ctx, t, im.t, g.x, g.y - hp * 0.1, hp * 0.2, 150, true);
    debris(ctx, x.seed + k, t, im.t, g.x, g.y - hp * 0.05, hp * 0.6, 8, INK);
    cloud(ctx, 'soot', x.seed + 70 + k, t, im.t, 1800, g.x, g.y - hp * 0.15, 6, hp * 0.1, hp * 0.42, hp * 0.12, { x: hp * 0.15, y: -hp * 1.3 }, 0.8);
  }
  drawInterceptLabel(ctx, x, t, v);
}

function drawClash(ctx: CanvasRenderingContext2D, c: FxClash, t: number, v: FxView, stepMs: number) {
  const a = v.toScreen(c.from), b = v.toScreen(c.to);
  const hp = v.hexPx;
  const p = { x: a.x + (b.x - a.x) * 0.62, y: a.y + (b.y - a.y) * 0.62 - hp * 0.2 };
  if (v.far) { ring(ctx, t, c.t, p.x, p.y, 2, 10, 420, c.hit ? RED : INK, 1.6); return; }
  const dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy) || 1;
  // Riders kick up a dust trail on the charge.
  if (c.mounted) cloud(ctx, 'dust', c.seed + 3, t, c.t - stepMs * 0.45, 900, a.x + dx * 0.25, a.y + dy * 0.25 + hp * 0.25, 4, hp * 0.12, hp * 0.4, hp * 0.3, { x: -dx / d * hp * 0.3, y: -hp * 0.15 }, 0.75);
  // Muskets and rifles volley as the lines close.
  if (c.guns) {
    const m = { x: a.x + dx * 0.2, y: a.y + dy * 0.2 - hp * 0.2 };
    flash(ctx, t, c.t - stepMs * 0.3, m.x, m.y, hp * 0.14, 100, false);
    cloud(ctx, 'smoke', c.seed + 4, t, c.t - stepMs * 0.3, 1000, m.x, m.y, 3, hp * 0.1, hp * 0.4, hp * 0.3, { x: dx / d * hp * 0.2, y: -hp * 0.35 }, 0.85);
  }
  flash(ctx, t, c.t, p.x, p.y, hp * 0.26, 150, c.hit);
  rays(ctx, c.seed, t, c.t, p.x, p.y, hp * 0.62, 8, c.hit ? 2 : 0, 330);
  cloud(ctx, 'dust', c.seed, t, c.t, 950, p.x, p.y + hp * 0.25, c.atCity ? 6 : 4, hp * 0.14, hp * 0.5, hp * 0.55, { x: dx / d * hp * 0.2, y: -hp * 0.25 }, 0.9);
  debris(ctx, c.seed, t, c.t, p.x, p.y, hp * 0.7, c.atCity ? 9 : 5, c.atCity ? INK2 : INK);
}

function drawDeath(ctx: CanvasRenderingContext2D, d: FxDeath, t: number, v: FxView, at: Pt) {
  const p = v.toScreen(at);
  const hp = v.hexPx;
  if (v.far) { ring(ctx, t, d.t, p.x, p.y, 3, 12, 520, RED, 2); return; }
  rays(ctx, d.seed, t, d.t, p.x, p.y - hp * 0.2, hp * 0.5, 6, 3, 380);
  // Dust where it falls, as the figure topples.
  cloud(ctx, 'dust', d.seed + 2, t, d.t + 220, 900, p.x, p.y + hp * 0.3, 4, hp * 0.1, hp * 0.32, hp * 0.45, { x: 0, y: -hp * 0.1 }, 0.9);
  cloud(ctx, 'soot', d.seed, t, d.t + 80, 1500, p.x, p.y - hp * 0.1, 5, hp * 0.12, hp * 0.5, hp * 0.22, { x: hp * 0.08, y: -hp * 0.95 }, 0.8);
}

export function drawRazed(ctx: CanvasRenderingContext2D, c: FxCapture, t: number, p: Pt, hp: number) {
  if (t >= c.t && t < c.t + CAPTURE_MS) {
    ctx.save();
    ctx.globalAlpha = Math.min(1, (t - c.t) / 180, (c.t + CAPTURE_MS - t) / 300);
    ctx.font = `bold ${Math.max(12, hp * 0.32)}px serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.lineWidth = 3;
    ctx.strokeStyle = VELLUM;
    ctx.strokeText('Razed', p.x, p.y - hp * 0.9);
    ctx.fillStyle = INK;
    ctx.fillText('Razed', p.x, p.y - hp * 0.9);
    ctx.restore();
  }
}

function drawCapture(ctx: CanvasRenderingContext2D, c: FxCapture, t: number, v: FxView) {
  const p = v.toScreen(c.at);
  const hp = v.hexPx;
  if (v.far) { ring(ctx, t, c.t, p.x, p.y, 4, 18, 800, v.colorOf(c.owner), 2.5); return; }
  if (c.razed) {
    cloud(ctx, 'soot', c.city + 31, t, c.t, CAPTURE_MS * 1.4, p.x, p.y - hp * 0.2, 9, hp * 0.2, hp * 0.75, hp * 0.5, { x: hp * 0.2, y: -hp * 1.6 }, 0.9);
    debris(ctx, c.city, t, c.t, p.x, p.y, hp, 10, RED);
    if (c.orderedRaze) drawRazed(ctx, c, t, p, hp);
    return;
  }
  // The city falls: a shock of ink rings (the taker's colour inside) and dust off the walls. The gilt sunburst is the
  // capture celebration's own (celebrate/mapEffect.ts), which now waits for this moment.
  ring(ctx, t, c.t, p.x, p.y, hp * 0.6, hp * 2.1, 950, INK, 2.6);
  ring(ctx, t, c.t + 140, p.x, p.y, hp * 0.5, hp * 1.6, 900, v.colorOf(c.owner), 3.2);
  cloud(ctx, 'dust', c.city + 21, t, c.t, 1300, p.x, p.y + hp * 0.2, 10, hp * 0.18, hp * 0.6, hp * 1.1, { x: 0, y: -hp * 0.2 }, 0.85);
}

/** Coin metal: a muted brass with a pale highlight (the text tone `gold` goes brown at this size). */
const BRASS = '#c39a3e';
const BRASS_LIGHT = '#eedca4';

/** The Gold taken, rising under the city. */
export function drawLootAmount(ctx: CanvasRenderingContext2D, l: FxLoot, t: number, a: Pt, hp: number) {
  const dt = t - (l.t + 200);
  if (dt >= 0 && dt < LOOT_MS) {
    const rise = easeOut(Math.min(1, dt / LOOT_MS)) * hp * 0.25;
    const size = Math.max(12, hp * 0.3);
    const label = `\u2212${l.gold}`;
    const y = a.y + hp * 0.75 - rise;
    ctx.globalAlpha = Math.min(1, dt / 150, (LOOT_MS - dt) / 300);
    ctx.font = `600 ${size}px serif`;
    ctx.textAlign = 'right';
    ctx.textBaseline = 'middle';
    ctx.lineWidth = 3;
    ctx.strokeStyle = VELLUM;
    ctx.strokeText(label, a.x + size * 0.1, y);
    ctx.fillStyle = INK;
    ctx.fillText(label, a.x + size * 0.1, y);
    const icon = tintedIcon('yield-gold', ATLAS.tone.gold, Math.ceil(size * 1.1 * (globalThis.devicePixelRatio || 1)));
    if (icon) ctx.drawImage(icon, a.x + size * 0.2, y - size * 0.55, size * 1.1, size * 1.1);
  }
}

/**
 * Raiders loot a city: dust off the gate, then coins arc low out of the city to the raider, one after another, and the
 * Gold taken rises under the city as "−N" with the Gold icon (never red: red is health lost).
 */
function drawLoot(ctx: CanvasRenderingContext2D, l: FxLoot, t: number, v: FxView) {
  const a = v.toScreen(l.at), b = v.toScreen(l.to);
  const hp = v.hexPx;
  if (v.far) { ring(ctx, t, l.t, a.x, a.y, 4, 16, 800, l.gold > 0 ? BRASS : INK, 2.2); return; }
  cloud(ctx, 'dust', l.seed, t, l.t, 1100, a.x, a.y + hp * 0.2, 6, hp * 0.14, hp * 0.45, hp * 0.6, { x: (b.x - a.x) * 0.25, y: -hp * 0.2 }, 0.8);
  if (l.gold <= 0) return;
  const r = Math.max(3, hp * 0.08);
  const flight = 850;
  ctx.save();
  ctx.lineWidth = Math.max(1, hp / 70);
  ctx.strokeStyle = INK2;
  for (let i = 0; i < 6; i++) {
    const t0 = l.t + 120 + i * 95 + rnd(l.seed, i) * 40;
    const k = (t - t0) / flight;
    if (k < 0 || k > 1.2) continue;
    const kk = easeOut(Math.min(1, k));
    const jx = (rnd(l.seed, i + 10) - 0.5) * hp * 0.3, jy = (rnd(l.seed, i + 20) - 0.5) * hp * 0.2;
    // Low arcs from the city's foot, so the coins stay clear of its banner.
    const sx = a.x, sy = a.y + hp * 0.2;
    const x = sx + (b.x + jx - sx) * kk;
    const y = sy + (b.y + jy - sy) * kk - Math.sin(Math.PI * kk) * hp * (0.22 + rnd(l.seed, i + 30) * 0.1);
    ctx.globalAlpha = k <= 1 ? Math.min(1, k * 6) : Math.max(0, 1 - (k - 1) / 0.2);
    // A coin turning in flight: its width swings as it spins, and a pale glint shows its face.
    const turn = Math.abs(Math.cos((t - t0) / 90 + i));
    const w = r * (0.3 + 0.7 * turn);
    ctx.beginPath();
    ctx.ellipse(x, y, w, r, 0, 0, Math.PI * 2);
    ctx.fillStyle = BRASS;
    ctx.fill();
    ctx.stroke();
    if (turn > 0.5) {
      ctx.beginPath();
      ctx.ellipse(x - w * 0.25, y - r * 0.3, w * 0.35, r * 0.3, 0, 0, Math.PI * 2);
      ctx.fillStyle = BRASS_LIGHT;
      ctx.fill();
    }
  }
  drawLootAmount(ctx, l, t, a, hp);
  ctx.restore();
}

/** What draws each part of the plan. The 3D table has its own hand (combatFxTable.ts). */
export interface FxHand {
  shot(s: FxShot): void;
  clash(c: FxClash, stepMs: number): void;
  death(d: FxDeath, at: Pt): void;
  intercept(x: FxIntercept): void;
  capture(c: FxCapture): void;
  loot(l: FxLoot): void;
  breach(b: CombatPlan['breaches'][number]): void;
}

/** Everything of the plan that plays at `t` ms and is on the screen. */
export function playFx(plan: CombatPlan, t: number, v: FxView, deathAt: (d: FxDeath) => Pt, hand: FxHand) {
  const m = v.hexPx * 3;
  const on = (p: Pt) => { const s = v.toScreen(p); return s.x > -m && s.x < v.w + m && s.y > -m && s.y < v.h + m; };
  for (const s of plan.shots) {
    if (t < s.launch - (s.kind === 'bombs' ? s.flight : 50) || t > s.launch + s.flight + 1700) continue;
    if (!on(s.from) && !on(s.to)) continue;
    hand.shot(s);
  }
  for (const c of plan.clashes) {
    const stepMs = c.stepMs ?? plan.stepMs;
    if (t < c.t - stepMs || t > c.t + 1300 || (!on(c.from) && !on(c.to))) continue;
    hand.clash(c, stepMs);
  }
  for (const d of plan.deaths) {
    if (t < d.t || t > d.t + 2000) continue;
    const at = deathAt(d);
    if (on(at)) hand.death(d, at);
  }
  for (const x of plan.intercepts ?? []) {
    if (t < x.t0 || t > interceptEnd(x) || (!on(x.meet) && !on(x.base))) continue;
    hand.intercept(x);
  }
  for (const c of plan.captures) if (t >= c.t && t < c.t + CAPTURE_MS * 1.5 && on(c.at)) hand.capture(c);
  for (const l of plan.loots) if (t >= l.t && t < l.t + LOOT_MS + 400 && (on(l.at) || on(l.to))) hand.loot(l);
  for (const b of plan.breaches) if (t >= b.t && t - b.t <= 900 && on(b.at)) hand.breach(b);
}

/** A short engraved fracture at the front of the city's ring, then falling masonry. No glow or particle emitter. */
function drawBreach(ctx: CanvasRenderingContext2D, b: CombatPlan['breaches'][number], t: number, v: FxView) {
  const p = v.cityGround?.(b.city);
  if (!p) return;
  const r = v.hexPx * 0.22;
  ctx.save();
  ctx.globalAlpha = Math.max(0, 1 - (t - b.t) / 900);
  ctx.strokeStyle = INK; ctx.lineWidth = Math.max(1, v.hexPx / 45);
  ctx.beginPath();
  ctx.moveTo(p.x - r * .25, p.y - r * .25);
  ctx.lineTo(p.x + r * .08, p.y + r * .05);
  ctx.lineTo(p.x - r * .10, p.y + r * .20);
  ctx.lineTo(p.x + r * .22, p.y + r * .45);
  ctx.stroke();
  if (!v.far) debris(ctx, b.city, t, b.t + 120, p.x, p.y + r * .3, r * .55, 7, INK2);
  ctx.restore();
}

/** Every effect of the plan at `t` ms (callers skip this once `t` is past the plan's total). */
export function drawCombatFx(ctx: CanvasRenderingContext2D, plan: CombatPlan, t: number, v: FxView, deathAt: (d: FxDeath) => Pt) {
  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  const shafts = new Path2D(), heads = new Path2D(), trails = new Path2D();
  playFx(plan, t, v, deathAt, {
    shot: (s) => drawShot(ctx, s, t, v, shafts, heads, trails),
    clash: (c, stepMs) => drawClash(ctx, c, t, v, stepMs),
    death: (d, at) => drawDeath(ctx, d, t, v, at),
    intercept: (x) => drawIntercept(ctx, x, t, v),
    capture: (c) => drawCapture(ctx, c, t, v),
    loot: (l) => drawLoot(ctx, l, t, v),
    breach: (b) => drawBreach(ctx, b, t, v),
  });
  // Missiles in flight, all in three strokes: trails under shafts under heads.
  ctx.globalAlpha = 0.45; ctx.strokeStyle = INK; ctx.lineWidth = 1.6; ctx.stroke(trails);
  ctx.globalAlpha = 1; ctx.strokeStyle = VELLUM; ctx.lineWidth = 3.4; ctx.stroke(shafts);
  ctx.strokeStyle = INK; ctx.lineWidth = 1.6; ctx.stroke(shafts);
  ctx.fillStyle = INK; ctx.fill(heads);
  ctx.restore();
}

/** The asymmetric curves and soft color transitions are baked once, then animated by scaling and drifting. */
function flameSprite(variant: number): HTMLCanvasElement | null {
  return cachedSprite(`flame${variant}`, (g) => {
    const lean = (variant - 1) * 12;
    washDab(g, 48, 74, 41, 21, '154,65,34', 0.54);
    washDab(g, 48, 71, 27, 23, '205,119,42', 0.63);
    for (let i = 0; i < 3; i++) {
      const x = 48 + (i - 1) * 14;
      const peak = i === 1 ? 7 : 25 + 4 * ((variant + i) % 3);
      const width = i === 1 ? 13 : 9;
      const drift = lean + (i - 1) * 7;
      const gradient = g.createLinearGradient(0, peak, 0, 83);
      gradient.addColorStop(0, 'rgba(141,54,34,0)');
      gradient.addColorStop(0.33, 'rgba(159,63,31,0.69)');
      gradient.addColorStop(0.67, 'rgba(216,132,43,0.94)');
      gradient.addColorStop(0.84, 'rgba(248,199,105,0.95)');
      gradient.addColorStop(1, 'rgba(176,79,30,0)');
      g.beginPath();
      g.moveTo(x - width, 66);
      g.bezierCurveTo(x - width * 1.5, 46, x + drift + 12, peak + 20, x + drift, peak);
      g.bezierCurveTo(x + drift + 17, peak + 17, x + width * 0.6, 47, x + width, 63);
      g.bezierCurveTo(x + width * 1.3, 82, x - width * 0.4, 89, x - width, 66);
      g.fillStyle = gradient;
      g.fill();
    }
    washDab(g, 48, 66, 8, 16, '249,205,118', 0.77);
  });
}

function stoneSprite(variant: number): HTMLCanvasElement | null {
  return cachedSprite(`stone${variant}`, (g) => {
    const crown = 23 + variant * 8;
    const edge = 62 + variant * 5;
    washDab(g, 49, 69, 42, 19, '59,44,33', 0.66);
    g.beginPath();
    g.moveTo(10, 57);
    g.lineTo(23, crown + 7);
    g.lineTo(48, crown);
    g.lineTo(edge, 27);
    g.lineTo(86, 52);
    g.lineTo(73, 72);
    g.lineTo(32, 78);
    g.closePath();
    const stone = g.createLinearGradient(25, 27, 72, 74);
    stone.addColorStop(0, '#bdab88');
    stone.addColorStop(0.55, '#99896f');
    stone.addColorStop(1, '#625747');
    g.fillStyle = stone;
    g.fill();
    g.save();
    g.clip();
    g.beginPath();
    g.moveTo(10, 57);
    g.lineTo(34, 60);
    g.lineTo(edge - 7, 46);
    g.lineTo(86, 52);
    g.lineTo(73, 76);
    g.lineTo(32, 81);
    g.closePath();
    g.fillStyle = 'rgba(73,59,45,0.49)';
    g.fill();
    for (let i = 0; i < 14; i++) {
      const x = 14 + rnd(variant, i * 2) * 66;
      const y = 27 + rnd(variant, i * 2 + 1) * 49;
      washDab(g, x, y, 7, 4, i % 2 ? '189,172,134' : '72,62,47', 0.31);
    }
    g.restore();
  });
}

/** Room for rubble below the centre and for the rising smoke to swell and drift right. */
export function siegeAmbientBox(at: Pt, hp: number): { x: number; y: number; w: number; h: number } {
  return { x: at.x - hp * 1.2, y: at.y - hp * 2.8, w: hp * 3.2, h: hp * 3.7 };
}

export function drawSiegeAmbient(ctx: CanvasRenderingContext2D, at: Pt, damage: number, seed: number, t: number, hp: number) {
  if (damage <= 0) return;
  const breached = damage >= 1;
  const columns = 1 + (damage > 0.5 ? 1 : 0) + (breached ? 1 : 0);
  ctx.save();
  if (breached) {
    ctx.globalAlpha = 0.95;
    for (let i = 0; i < 9; i++) {
      const angle = Math.PI * (0.55 + 0.5 * rnd(seed, i + 300));
      const distance = hp * (0.42 + 0.22 * rnd(seed, i + 310));
      const r = hp * (0.055 + 0.04 * rnd(seed, i + 320));
      const x = at.x + Math.cos(angle) * distance;
      const y = at.y + Math.sin(angle) * distance * 0.55 + hp * 0.15;
      const sprite = stoneSprite(Math.floor(rnd(seed, i + 330) * 3));
      if (sprite) ctx.drawImage(sprite, x - r, y - r, r * 2, r * 2);
    }
  }
  for (let c = 0; c < columns; c++) {
    const east = rnd(seed, c * 7 + 1) - 0.5, south = rnd(seed, c * 7 + 2) - 0.3;
    const bx = at.x + east * hp * 0.8, by = at.y + south * hp * 0.35;
    if (damage > 0.35) {
      const phase = t / 95 + c * 2.3;
      const width = hp * (0.47 + 0.04 * Math.sin(phase * 0.8));
      const height = hp * (0.42 + 0.07 * Math.sin(phase) + 0.03 * Math.sin(phase * 2.5));
      const x = bx + hp * 0.025 * Math.sin(phase * 0.7);
      const sprite = flameSprite(Math.floor(rnd(seed, c + 250) * 3));
      ctx.globalAlpha = 0.79 + damage * 0.18;
      if (sprite) ctx.drawImage(sprite, x - width / 2, by - height * 0.78, width, height);
      // Three small embers ride the same breeze as the smoke, fading as they rise.
      ctx.fillStyle = '#d5a15b';
      for (let i = 0; i < 3; i++) {
        const age = (t / (580 + i * 170) + rnd(seed, c * 3 + i + 210)) % 1;
        const emberX = bx + hp * (age * 0.23 + (i - 1) * 0.053);
        const emberY = by - hp * (0.18 + age * 0.44);
        const r = hp * (0.019 - age * 0.009);
        ctx.globalAlpha = Math.sin(Math.PI * age) * 0.76;
        ctx.beginPath();
        ctx.arc(emberX, emberY, r, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    // Smoke: puffs born in turn at the column's foot, rising, swelling and drifting with the wind.
    const n = 5, life = 3400 + rnd(seed, c + 40) * 800;
    for (let i = 0; i < n; i++) {
      const ph = ((t / life) + i / n + rnd(seed, c * 11 + i) * 0.05) % 1;
      const x = bx + ph * hp * 0.7 + Math.sin(ph * 5 + c) * hp * 0.06;
      const y = by - hp * 0.2 - ph * hp * 1.7;
      const alpha = Math.sin(Math.PI * Math.min(1, ph * 1.15)) * (0.45 + 0.45 * damage);
      puff(ctx, damage > 0.5 ? 'soot' : 'smoke', seed + c * 13 + i, x, y, hp * (0.1 + 0.28 * ph) * SIZE, alpha);
    }
  }
  ctx.restore();
}

/** Each small fire's tongues: where they stand in the picture, how tall, and how far they lean. No two fires of a town are alike. */
const TONGUES = [
  [[36, 1, 10], [58, 0.42, 4], [24, 0.3, 2]],
  [[52, 0.86, -7], [34, 0.5, 5]],
  [[24, 0.46, 5], [43, 0.74, 9], [70, 0.36, 3]],
  [[28, 0.34, 6], [42, 0.5, 2], [57, 0.4, 7], [72, 0.27, 2]],
] as const;

/** A small fire without an outline: soft dabs, dark red at the tips and amber only low in its heart, over one bed of embers. */
function fireSprite(variant: number): HTMLCanvasElement | null {
  return cachedSprite(`fire${variant}`, (g) => {
    washDab(g, 48, 81, 36, 9, '176,66,22', 0.6);
    for (const [foot, size, lean] of TONGUES[variant]) {
      for (const [rgb, wide, tall, alpha] of [['112,38,18', 16, 68, 0.36], ['190,78,26', 11, 54, 0.46], ['240,164,74', 7, 30, 0.5]] as const) {
        for (let i = 0; i < 12; i++) {
          const k = i / 11, w = (wide * (1 - k) ** 0.75 + 1.5) * (0.35 + 0.65 * size);
          washDab(g, foot + lean * k * k + Math.sin(k * 6 + foot) * 3.5 * k, 82 - tall * size * k, w, w * 1.3, rgb, alpha * (1 - 0.55 * k));
        }
      }
    }
  });
}

/** Dark smoke drawn out along the wind, its edges ragged and soft, with a little light on the side of the sun.
 * Without a fire under it, it's ashier, so that it shows over dark woods too. */
function reekSprite(variant: number, ashy: boolean): HTMLCanvasElement | null {
  return cachedSprite(`${ashy ? 'ash' : 'reek'}${variant}`, (g) => {
    for (const lift of [-20, 0, 20]) washDab(g, 48 - lift * 0.45, 48 + lift, 27, 27, ashy ? '74,69,64' : '40,36,33', 0.5);
    for (let i = 0; i < 16; i++) {
      const down = -28 + 56 * rnd(variant, i * 3 + 60), aside = (rnd(variant, i * 3 + 61) - 0.5) * 34, r = 8 + rnd(variant, i * 3 + 62) * 9;
      washDab(g, 48 - down * 0.45 + aside, 48 + down, r, r, aside < (ashy ? 2 : -3) ? (ashy ? '176,168,156' : '128,119,108') : '30,27,25', 0.24 + rnd(variant, i * 3 + 63) * 0.18);
    }
  });
}

/** How high a town's smoke stands (px). Far out it stays tall enough to show past a name plate. */
const plumeHeight = (hp: number) => Math.max(hp * 1.9, 62);

/** What `drawTownFires` can cover. */
export function townFiresBox(at: Pt, hp: number): { x: number; y: number; w: number; h: number } {
  const tall = plumeHeight(hp);
  return { x: at.x - hp * 1.2, y: at.y - hp * 1.2 - tall, w: hp * 2.4 + tall * 0.6, h: hp * 2.1 + tall };
}

/**
 * A damaged town on the 3D table: small fires between its houses under one dark plume for each place that burns. `ground` says where a
 * point of the map this far from the city's middle, in map units, is on screen. The places are those where the board's roofs are black
 * and its walls lit (`fires` in crates/render/src/board/towns.rs). They follow from the health as in `burntBy`.
 */
export function drawTownFires(ctx: CanvasRenderingContext2D, damage: number, seed: number, t: number, hp: number, ground: (dx: number, dy: number) => Pt) {
  if (damage <= 0) return;
  const places = 1 + (damage > 0.5 ? 1 : 0) + (damage >= 1 ? 1 : 0), burning = damage > 0.35;
  // Few pictures, because every one is drawn again in each frame while the town burns.
  const n = 6, thick = 0.92, roof = hp * 0.08, tall = plumeHeight(hp);
  ctx.save();
  for (let c = 0; c < places; c++) {
    const east = (rnd(seed, c * 7 + 1) - 0.5) * 28.8, south = (rnd(seed, c * 7 + 2) - 0.3) * 16.4;
    const foot = ground(east, south), clock = t / (7000 + rnd(seed, c + 40) * 1200);
    // The plume: dense and narrow at the roofs, thinning as it leans with the wind.
    for (let i = 0; i < n; i++) {
      const turn = clock + i / n, ph = turn % 1, up = ph * Math.sqrt(ph), r = hp * 0.12 + (hp * 0.2 + tall * 0.12) * up;
      // Each breath of smoke keeps its picture from the roofs up.
      const sprite = reekSprite((Math.floor(turn) + i + c) % 3, !burning);
      ctx.globalAlpha = Math.min(1, ph * 7) * (1 - ph * ph) * thick;
      if (sprite) ctx.drawImage(sprite, foot.x + up * tall * 0.45 - r * 0.75, foot.y - roof - up * tall * 0.85 - r * 1.7, r * 2, r * 3);
    }
    if (!burning) continue;
    for (let i = 0; i < (c > 0 ? 1 : 2); i++) {
      const a = rnd(seed, c * 5 + i + 400) * 6.28, far = i ? 4.5 : 0;
      const p = ground(east + Math.cos(a) * far, south + Math.sin(a) * far), phase = t / 150 + c * 2.3 + i * 1.7;
      const size = Math.max(7, hp * (i ? 0.19 : 0.26)) * (0.85 + 0.3 * rnd(seed, c * 5 + i + 420));
      const h = size * (1 + 0.1 * Math.sin(phase) + 0.05 * Math.sin(phase * 2.7)), w = size * 1.1;
      // The first place takes two of the four pictures, and the others one each.
      const sprite = fireSprite((Math.floor(rnd(seed, 440) * 4) + c + (i || c ? 1 : 0)) % 4);
      ctx.globalAlpha = 0.95;
      if (sprite) ctx.drawImage(sprite, p.x - w / 2, p.y - roof * 0.7 - h * 0.86, w, h);
    }
  }
  ctx.restore();
}
