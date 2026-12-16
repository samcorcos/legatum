// The confirm mark: what the phone puts on a tile it wants tapped again. An ink disc with a paper ✓ and a pale halo,
// drawn over the terrain (never a fill, so the tile still reads), and still (no motion). A tile that cannot be
// ordered (a tile the treasury cannot pay) gets the same mark as a red ring without the ✓. Built for the tile aim
// (buying a tile, a wonder's site); the move and attack aim reuse it.
import type { Hex } from '../types';
import { rgba } from '../theme';
import type { MapStyle } from './style';
import { hexPath } from './grid';

/** A tile waiting for its second tap; `ok` false draws the ring without the ✓. */
export interface ConfirmMark { tile: Hex; ok: boolean }

/** The disc's radius in screen px for a hex radius `hexPx` (15 px, the prototype's 30 px disc, on a close map). */
export const confirmMarkRadius = (hexPx: number) => Math.max(9, Math.min(15, hexPx * 0.36));

/**
 * Draws the mark in screen space. `c` is the tile's centre on screen and `hexPx` the hex radius in px; the disc sits
 * a little above the centre, clear of the price chip under it.
 */
export function drawConfirmMark(ctx: CanvasRenderingContext2D, c: { x: number; y: number }, hexPx: number, ok: boolean, S: MapStyle) {
  const r = confirmMarkRadius(hexPx);
  const x = c.x, y = c.y - hexPx * 0.12;
  const ink = ok ? S.tone.ink : S.tone.red;
  ctx.save();
  ctx.setLineDash([]);
  // The tile's own edge in ink (red when it cannot be ordered), on a paper line so it reads on dark ground.
  for (const [stroke, width] of [[rgba(S.tone.vellum, 0.85), 5], [ink, 2.5]] as const) {
    ctx.beginPath();
    hexPath(ctx, c.x, c.y, hexPx * 0.9);
    ctx.strokeStyle = stroke;
    ctx.lineWidth = width;
    ctx.stroke();
  }
  // The pale halo, then a paper ring and an ink ring round the disc.
  ctx.beginPath();
  ctx.arc(x, y, r + 7, 0, Math.PI * 2);
  ctx.fillStyle = rgba(S.tone.vellum, 0.55);
  ctx.fill();
  ctx.beginPath();
  ctx.arc(x, y, r + 2.5, 0, Math.PI * 2);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 1.5;
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  if (ok) {
    ctx.fillStyle = ink;
    ctx.fill();
    // The paper ✓.
    ctx.beginPath();
    ctx.moveTo(x - r * 0.42, y + r * 0.02);
    ctx.lineTo(x - r * 0.12, y + r * 0.34);
    ctx.lineTo(x + r * 0.46, y - r * 0.32);
    ctx.strokeStyle = S.tone.vellum;
    ctx.lineWidth = Math.max(2, r * 0.2);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.stroke();
  } else {
    ctx.fillStyle = rgba(S.tone.vellum, 0.9);
    ctx.fill();
    ctx.strokeStyle = ink;
    ctx.lineWidth = Math.max(2.5, r * 0.22);
    ctx.stroke();
  }
  ctx.restore();
}
