// A city pin: a small map pin whose point stands on its own tile, with a city in its head. Red when the tile can no
// longer take a city. Drawn over the unit tokens, inside the hex the hover repaint clips to.
import type { Hex } from '../types';
import { tintedIcon } from '../icons';
import { ATLAS } from './style';

export interface CityPin { hex: Hex; blocked: boolean }
/** Where a pin is on the screen. On the tilted 3D table its head can stand over the tile behind, and a click on it still means its own. */
export interface PinHit { hex: Hex; rect: { x: number; y: number; w: number; h: number } }

export function drawCityPins(ctx: CanvasRenderingContext2D, pins: readonly CityPin[], occupied: (hex: Hex) => boolean, toScreen: (hex: Hex) => { x: number; y: number }, hexPx: number): PinHit[] {
  const hits: PinHit[] = [];
  for (const { hex, blocked } of pins) {
    // A unit there would hide it: a smaller pin leans out from the unit's feet, on the side no badge uses. All of it stays on
    // its own tile, or it reads as a mark on the next one (#5287).
    const at = toScreen(hex), aside = occupied(hex);
    const r = Math.max(5, Math.min(15, hexPx * (aside ? 0.25 : 0.34)));
    const tip = aside ? { x: at.x + hexPx * 0.12, y: at.y + hexPx * 0.18 } : { x: at.x, y: at.y + r * 0.9 };
    const x = tip.x + (aside ? r * 1.72 : 0), cy = tip.y - r * (aside ? 0.8 : 1.75);
    const toTip = Math.atan2(tip.y - cy, tip.x - x), left = Math.min(x - r, tip.x);
    hits.push({ hex, rect: { x: left, y: cy - r, w: x + r - left, h: tip.y - cy + r } });
    ctx.save();
    ctx.beginPath();
    // The head's arc, open at the foot, closed by the two straight sides that meet at the point.
    ctx.arc(x, cy, r, toTip + Math.PI * 0.3, toTip - Math.PI * 0.3);
    ctx.lineTo(tip.x, tip.y);
    ctx.closePath();
    ctx.lineJoin = 'round';
    ctx.strokeStyle = ATLAS.tone.vellum;
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.fillStyle = blocked ? ATLAS.tone.red : ATLAS.tone.vellum;
    ctx.fill();
    ctx.strokeStyle = ATLAS.tone.ink;
    ctx.lineWidth = 1.5;
    ctx.stroke();
    const px = r * 1.35;
    const icon = tintedIcon(blocked ? 'ui-alert' : 'city', blocked ? ATLAS.tone.vellum : ATLAS.tone.ink, px * (ctx.getTransform().a || 1));
    if (icon) ctx.drawImage(icon, x - px / 2, cy - px / 2, px, px);
    ctx.restore();
  }
  return hits;
}
