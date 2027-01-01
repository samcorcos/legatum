// The marker over a unit on the 3D map: one small standard, like the ones armies carried. The pole is its health, the cloth is its
// empire's with one symbol, its rank is in gold on a dark hem under it, and an order hangs beside it on a smaller cloth.
import { tintedIcon } from '../icons';
import { rankStrokes, RANK_LAMBDA, type RankLevel } from '../rankInsignia';
import { healthColor } from '../theme';
import { cached, canvas } from './sprites';
import { ATLAS } from './style';
import type { Point } from './view';

const T = ATLAS.tone;
/** How thick the pole is: the health bar, so it reads at a glance after a battle. */
const POLE = 4.5;
/** Where a ranked soldier's hem begins under the pole, times the badge's radius. */
const HEM = 1.34;

export interface UnitStandard {
  symbol: string;
  color: string;
  /** A soldier's cloth is swallow-tailed, a civilian's is cut straight. */
  military: boolean;
  /** Raiders' cloth has a torn red hem, and never an empire's color alone. */
  barbarian?: boolean;
  rank: RankLevel | null;
  hp: number;
  /** It will be lost this turn: the pole turns red. */
  doomed?: boolean;
  /** What it was told to do. `alarm`: something is wrong, the only case for red. */
  order?: { icon: string; alarm: boolean } | null;
  /** The icon of a second small cloth, on the left. */
  left?: string | null;
}

/** Where the cloth hangs round the middle of a badge of radius `r`. A rank adds a hem and a high one makes it longer, and it then hangs from higher up, so that it never covers a head. */
export function standardBox(r: number, rank: number | null): { half: number; top: number; bottom: number; side: number } {
  const tall = POLE + r * (rank ? HEM + 0.44 : 1.6) + (rank ? insigniaHigh(rank as RankLevel, r) : 0);
  return { half: Math.round(r * 1.8) / 2, top: Math.min(-r - 1, r + 4 - tall), bottom: Math.min(-r - 1, r + 4 - tall) + tall, side: Math.round(r * 1.1) };
}

const mix = (a: string, b: string, t: number) => {
  const part = (c: string, i: number) => parseInt(c.slice(i, i + 2), 16);
  return `#${[1, 3, 5].map((i) => Math.round(part(a, i) * (1 - t) + part(b, i) * t).toString(16).padStart(2, '0')).join('')}`;
};
const bright = (c: string) => (0.299 * parseInt(c.slice(1, 3), 16) + 0.587 * parseInt(c.slice(3, 5), 16) + 0.114 * parseInt(c.slice(5, 7), 16)) / 255;
/** The symbol's ink: pale on most empires' cloth, dark on the paler ones. */
export const symbolInk = (cloth: string) => bright(cloth) > 0.49 ? T.ink : T.light;

/** A cloth hung from y = 0, `w` wide and `h` long; its hem is cut in by `cut` (a swallowtail) or comes to a point (a negative one). */
function cloth(g: CanvasRenderingContext2D, w: number, h: number, cut: number, inset: number) {
  const half = w / 2 - inset, end = h - inset * 1.4;
  g.beginPath();
  g.moveTo(-half, 0); g.lineTo(half, 0); g.lineTo(half, end); g.lineTo(0, end - cut); g.lineTo(-half, end);
  g.closePath();
}

/** The outline of the whole standard, `out` px off it, with the small cloths it has: what lights up on the selected unit. */
export function traceStandard(ctx: CanvasRenderingContext2D, at: Point, r: number, rank: number | null, out: number, left = false, right = false) {
  const { half, top, bottom, side } = standardBox(r, rank), wide = half + 1.5 + out, up = at.y + top - out, down = at.y + bottom + out;
  const small = Math.min(down, at.y + top + POLE - 1 + Math.round(r * 1.05) + 2.5 + out);
  ctx.beginPath();
  ctx.moveTo(at.x - wide - (left ? side : 0), up); ctx.lineTo(at.x + wide + (right ? side : 0), up);
  if (right) { ctx.lineTo(at.x + wide + side, small); ctx.lineTo(at.x + wide, small); }
  ctx.lineTo(at.x + wide, down); ctx.lineTo(at.x, down - r * 0.2); ctx.lineTo(at.x - wide, down);
  if (left) { ctx.lineTo(at.x - wide, small); ctx.lineTo(at.x - wide - side, small); }
  ctx.closePath();
}

/** Room round a cloth's picture for its shadow. */
const PAD = 4;
type Paint = (g: CanvasRenderingContext2D) => void;
function hung(key: string, w: number, h: number, cut: number, dpr: number, fill: (g: CanvasRenderingContext2D) => string | CanvasGradient, paint: Paint) {
  return cached(`standard|${key}|${w}|${h}|${dpr}`, () => {
    const long = h + Math.max(0, -cut) + 2 * PAD, [c, g] = canvas(w + 2 * PAD, long, dpr);
    g.translate(PAD + w / 2, PAD);
    g.save();
    // Shadows do not scale with the canvas.
    g.shadowColor = T.shadow; g.shadowBlur = 2.5 * dpr; g.shadowOffsetY = dpr;
    cloth(g, w, h, cut, 0); g.fillStyle = T.ink; g.fill();
    g.restore();
    cloth(g, w, h, cut, 1); g.fillStyle = fill(g); g.fill();
    paint(g);
    return { c, ax: PAD + w / 2, ay: PAD, w: w + 2 * PAD, h: long };
  });
}

const paths = new Map<string, Path2D>();
const pathOf = (d: string) => { let p = paths.get(d); if (!p) paths.set(d, p = new Path2D(d)); return p; };
/** The insignia's size per unit of its drawing, times the badge's radius: a little flatter than on the unit's page, so that a high rank's cloth stays short. */
const WIDE = 1.12 / 18, FLAT = 0.84;
/** Each rank's lines, and the heights between which they lie. */
const RANK_LINES = ([1, 2, 3, 4, 5, 6] as const).map((rank) => {
  const { chevrons, rockers } = rankStrokes(rank), lines = [...chevrons, ...rockers];
  const ys = lines.flatMap((d) => d.match(/[\d.]+/g)!.map(Number).filter((_, i) => i % 2));
  return { lines, from: Math.min(...ys) - 2, to: Math.max(...ys) + (rockers.length ? 0 : 2) };
});
const rankLines = (rank: RankLevel) => RANK_LINES[rank - 1]!;
const insigniaHigh = (rank: RankLevel, r: number) => { const { from, to } = rankLines(rank); return (to - from) * r * WIDE * FLAT; };

/** Rank in gold on the cloth's dark hem, as the unit's page draws it: chevrons over curved rockers, and Sparta's Λ among them. */
function insignia(g: CanvasRenderingContext2D, rank: RankLevel, r: number, top: number) {
  const { lines, from, to } = rankLines(rank), k = r * WIDE;
  g.save();
  g.translate(-12 * k, top - from * k * FLAT); g.scale(k, k * FLAT);
  // Lit from above, like thread that stands out from the cloth.
  const gold = g.createLinearGradient(0, from, 0, to);
  gold.addColorStop(0, mix(T.chevron, T.light, 0.5)); gold.addColorStop(0.5, T.chevron); gold.addColorStop(1, mix(T.chevron, T.gold, 0.35));
  const draw = (line: string, seam: number, thread: number) => {
    for (const [ink, width] of [[T.ink, seam], [gold, thread]] as const) { g.strokeStyle = ink; g.lineWidth = width; g.stroke(pathOf(line)); }
  };
  for (const line of lines) draw(line, 4.8, 2.8);
  if (rank === 6) draw(RANK_LAMBDA, 5, 2.6);
  g.restore();
}

export function drawUnitStandard(ctx: CanvasRenderingContext2D, s: UnitStandard, spot: Point, r: number, dpr: number): void {
  // On whole pixels of the screen, or the small symbols blur.
  const snap = (v: number) => Math.round(v * dpr) / dpr;
  const box = standardBox(r, s.rank), w = 2 * box.half, h = Math.round(box.bottom - box.top - POLE + 1);
  const at = { x: snap(spot.x - box.half) + box.half }, top = snap(spot.y + box.top), under = snap(top + POLE - 1);
  const symbol = (g: CanvasRenderingContext2D, icon: string, ink: string, wide: number, size: number, y: number) => {
    // As wide as leaves the same room on both sides.
    const px = Math.round(wide * dpr) - 2 * Math.round((wide - size) * dpr / 2), ic = tintedIcon(icon, ink, px);
    if (ic) g.drawImage(ic, -px / dpr / 2, snap(y - px / dpr / 2), px / dpr, px / dpr);
  };
  const small = (icon: string, x: number, alarm: boolean) => {
    const tag = hung(`${r}|tag|${icon}|${alarm}`, box.side, Math.round(r * 1.05), -2.5, dpr, () => alarm ? T.red : T.vellum, (g) => {
      symbol(g, icon, alarm ? T.light : T.ink, box.side, r * 0.88, r * 0.6);
    });
    ctx.drawImage(tag.c, snap(x - tag.ax), under - tag.ay, tag.w, tag.h);
  };
  // The small cloths go first, tucked behind the large one.
  if (s.order) small(s.order.icon, at.x + box.half + box.side / 2 - 0.5, s.order.alarm);
  if (s.left) small(s.left, at.x - box.half - box.side / 2 + 0.5, false);
  const ink = symbolInk(s.color), cut = s.military ? r * 0.26 : 0;
  const main = hung(`${r}|${s.symbol}|${s.color}|${s.military}|${!!s.barbarian}|${s.rank ?? 0}`, w, h, cut, dpr, (g) => {
    // Two soft folds.
    const fold = g.createLinearGradient(-w / 2, 0, w / 2, 0);
    for (const [stop, dark] of [[0, 0.2], [0.3, 0], [0.62, 0.05], [1, 0.24]] as const) fold.addColorStop(stop, mix(s.color, T.ink, dark));
    return fold;
  }, (g) => {
    if (s.barbarian) {
      g.save(); cloth(g, w, h, cut, 1); g.clip();
      g.fillStyle = ATLAS.barb.blood; g.fillRect(-w / 2, h - r * 0.5, w, r);
      g.restore();
    }
    symbol(g, s.symbol, ink, w, r * 1.22, 1 + r * 0.66);
    if (!s.rank) return;
    if (!s.barbarian) {
      const hem = snap(r * HEM);
      g.save(); cloth(g, w, h, cut, 1); g.clip();
      g.fillStyle = T.ink; g.fillRect(-w / 2, hem, w, h); g.fillStyle = T.chevronEdge; g.fillRect(-w / 2, hem, w, 1);
      g.restore();
    }
    insignia(g, s.rank, r, r * (HEM + 0.12));
  });
  ctx.drawImage(main.c, snap(at.x - main.ax), under - main.ay, main.w, main.h);
  // The pole reaches a little past the cloth, and runs on over a small one.
  const left = at.x - box.half - 1.5, long = w + 3, share = Math.max(0, Math.min(1, s.hp / 100)), from = s.left ? left - box.side : left;
  ctx.fillStyle = T.ink;
  if (s.order || s.left) ctx.fillRect(from, top + 1, long + (s.order ? box.side : 0) + left - from, 2.5);
  const hurt = s.hp < 100 || s.doomed;
  if (!hurt) { ctx.fillRect(left, top + 1, long, 2.5); return; }
  ctx.fillStyle = s.doomed ? T.red : T.ink;
  ctx.fillRect(left - 0.5, top - 0.5, long + 1, POLE + 1);
  ctx.fillStyle = T.ink2;
  ctx.fillRect(left + 0.5, top + 0.5, long - 1, POLE - 1);
  ctx.fillStyle = s.doomed ? T.red : healthColor(share);
  ctx.fillRect(left + 0.5, top + 0.5, (long - 1) * share, POLE - 1);
}
