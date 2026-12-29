// The city a mission's Show city button takes you to is picked out once, in gold, as the map arrives (#4029): a ring
// closes in on its tile, then a band of light crosses the tile and the name banner. With motion off the ring stands
// still for the same time.
import { hexPath } from './grid';
import type { Rect } from './compass';

/** The camera's glide: the ring starts as it ends, so it is seen where the city comes to rest. */
export const SHIMMER_WAIT_MS = 300;
const CLOSE_MS = 650;
const SWEEP_MS = 1150;
const FADE_MS = 500;
export const CITY_SHIMMER_MS = SHIMMER_WAIT_MS + CLOSE_MS + SWEEP_MS + FADE_MS;

const GOLD = '#f2c14e', LIGHT = '#fff1c2', HALO = '#2b1d05';

export interface ShimmerLook {
  /** The ring's size (1 is the tile's edge) and strength. */
  scale: number;
  alpha: number;
  /** How far the light has crossed, 0 to 1; null while there is none. */
  sweep: number | null;
}

/** The shimmer `ms` after the button was pressed, or null before it starts and once it is over. */
export function cityShimmer(ms: number, still: boolean): ShimmerLook | null {
  const t = ms - SHIMMER_WAIT_MS;
  if (!(ms >= 0) || ms >= CITY_SHIMMER_MS) return null;
  if (still) return { scale: 1, alpha: 1, sweep: null };
  if (t < 0) return null;
  const close = Math.min(1, t / CLOSE_MS), swept = (t - CLOSE_MS) / SWEEP_MS, fade = (t - CLOSE_MS - SWEEP_MS) / FADE_MS;
  return { scale: 1 + 2.2 * Math.pow(1 - close, 3), alpha: Math.min(1, close * 2.5) * (1 - Math.max(0, fade)), sweep: swept >= 0 && swept <= 1 ? swept : null };
}

/** The ring round the city's tile, and the light on it. */
export function drawShimmerTile(ctx: CanvasRenderingContext2D, look: ShimmerLook, x: number, y: number, hexPx: number, span: number): void {
  const line = Math.max(2.5, Math.min(5, hexPx * 0.1));
  ctx.save();
  ctx.lineJoin = 'round';
  ctx.beginPath();
  hexPath(ctx, x, y, hexPx * 1.06 * look.scale);
  for (const [color, width, alpha] of [[HALO, line + 3, 0.6], [GOLD, line, 1]] as const) {
    ctx.globalAlpha = look.alpha * alpha;
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.stroke();
  }
  ctx.restore();
  if (look.sweep === null) return;
  ctx.save();
  ctx.beginPath();
  hexPath(ctx, x, y, hexPx);
  ctx.clip();
  band(ctx, look.sweep, x, span, y - hexPx, hexPx * 2);
  ctx.restore();
}

let mask: HTMLCanvasElement | null = null;
/** The same light on the city's name banner, only where `paint` draws it: a banner has a pointed end and a seal, and light on its box spilled onto the map. */
export function drawShimmerBanner(ctx: CanvasRenderingContext2D, look: ShimmerLook, x: number, span: number, box: Rect, dpr: number, paint: (g: CanvasRenderingContext2D) => void): void {
  if (look.sweep === null) return;
  mask ??= document.createElement('canvas');
  mask.width = Math.ceil(box.w * dpr);
  mask.height = Math.ceil(box.h * dpr);
  const g = mask.getContext('2d');
  if (!g || !mask.width || !mask.height) return;
  g.setTransform(dpr, 0, 0, dpr, -box.x * dpr, -box.y * dpr);
  paint(g);
  g.globalCompositeOperation = 'source-in';
  band(g, look.sweep, x, span, box.y, box.h);
  ctx.drawImage(mask, box.x, box.y, mask.width / dpr, mask.height / dpr);
}

/** A soft leaning band of light, `sweep` of the way from left of `x - span` to right of `x + span`. */
function band(ctx: CanvasRenderingContext2D, sweep: number, x: number, span: number, top: number, height: number): void {
  const half = span * 0.45, mid = x - span - half + sweep * 2 * (span + half);
  const light = ctx.createLinearGradient(mid - half, top, mid + half, top + half * 0.6);
  light.addColorStop(0, 'rgba(242,193,78,0)');
  light.addColorStop(0.35, GOLD);
  light.addColorStop(0.5, LIGHT);
  light.addColorStop(0.65, GOLD);
  light.addColorStop(1, 'rgba(242,193,78,0)');
  ctx.globalAlpha = 0.6;
  ctx.fillStyle = light;
  ctx.fillRect(x - span * 2, top, span * 4, height);
}
