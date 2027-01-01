// Provinces: each province of yours is marked on the map by dots just inside its outer border, in its own pattern.
import { tileIndex } from '../hex';
import type { PlayerView } from '../types';
import { boundary, HEX_SIZE, tracePolylines } from './grid';

export interface ProvinceLand { id: number; cities: readonly number[]; tiles: Set<number> }

export function provinceLand(view: PlayerView, W: number, H: number): ProvinceLand[] {
  return (view.provinces?.provinces ?? []).map((p) => ({ id: p.id, cities: p.cities,
    tiles: new Set(view.cities.filter((c) => p.cities.includes(c.id)).flatMap((c) => c.detail?.territory ?? []).map((h) => tileIndex(h, W, H)).filter((i) => i >= 0)) }));
}

/** How far inside the border the dots run, as a share of the hex. */
const INSET = 0.84;
/** Two marks to a hex side, each a dot, two dots, three dots, a dash, or a dash and a dot: gaps in shares of a mark's step. */
const PATTERNS: readonly (readonly number[])[] = [[0, 1], [0, 0.26, 0, 0.74], [0, 0.24, 0, 0.24, 0, 0.52], [0.34, 0.66], [0.26, 0.24, 0, 0.5]];
export const provincePattern = (id: number): readonly number[] => PATTERNS[id % PATTERNS.length]!;
/** What a province's pattern is called where the map's marks are explained. */
export const provinceMarks = (id: number): string => ['Dots', 'Dots', 'Dots', 'Dashes', 'Dots and dashes'][id % PATTERNS.length]!;

/** `strong`: a province's city or a Settler is selected. `px` is one screen px in world units. */
export function drawProvinceDots(ctx: CanvasRenderingContext2D, land: readonly ProvinceLand[], W: number, H: number, px: number, strong: (p: ProvinceLand) => boolean, ink: { dot: string; halo: string }) {
  const step = HEX_SIZE * INSET / 2;
  ctx.save();
  ctx.lineCap = 'round';
  for (const p of land) {
    const loud = strong(p);
    // Zoomed far out the quiet dots would only be noise.
    if (!loud && HEX_SIZE / px < 22) continue;
    const pattern = provincePattern(p.id), width = Math.max(2.4 * px, HEX_SIZE * 0.07);
    ctx.beginPath();
    tracePolylines(ctx, boundary(p.tiles, (i) => p.tiles.has(i), W, H, HEX_SIZE * INSET));
    ctx.setLineDash(pattern.map((share) => share * step));
    ctx.lineDashOffset = -step * pattern.at(-1)! / 2;
    if (loud) {
      ctx.globalAlpha = 0.9;
      ctx.strokeStyle = ink.halo;
      ctx.lineWidth = width * 1.9;
      ctx.stroke();
    }
    ctx.globalAlpha = loud ? 1 : 0.6;
    ctx.strokeStyle = ink.dot;
    ctx.lineWidth = width;
    ctx.stroke();
  }
  ctx.restore();
}
