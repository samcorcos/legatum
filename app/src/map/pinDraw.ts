// A city pin: a small map pin whose point stands on its own tile, with a city in its head. Red when the tile can no
// longer take a city. Drawn over the unit tokens, inside the hex the hover repaint clips to.
import type { Hex } from '../types';
import { tintedIcon } from '../icons';
import { ATLAS } from './style';

export interface CityPin { hex: Hex; blocked: boolean }
/** Where a pin is on the screen. On the tilted 3D table its head can stand over the tile behind, and a click on it still means its own. */
export interface PinHit { hex: Hex; rect: { x: number; y: number; w: number; h: number } }

/** `units` counts who stands on a tile. `lean` is the 3D table's, in degrees: 90 looks straight down, as the flat map does. */
export function drawCityPins(ctx: CanvasRenderingContext2D, pins: readonly CityPin[], units: (hex: Hex) => number, toScreen: (hex: Hex) => { x: number; y: number }, hexPx: number, lean = 90): PinHit[] {
  const hits: PinHit[] = [];
  const flat = Math.sin(lean * Math.PI / 180);
  for (const { hex, blocked } of pins) {
    const at = toScreen(hex), count = units(hex);
    // A unit would hide it, so a smaller pin leans out from its feet: to the right of one, and in front of two, between them.
    // Its point and the middle of its head stay on its own tile, or it reads as a mark on the next one (#5287).
    const r = count ? Math.max(3.4, Math.min(15, hexPx * (count > 1 ? 0.2 : 0.25))) : Math.max(5, Math.min(15, hexPx * 0.34));
    let tip = { x: at.x, y: at.y + r * 0.9 }, x = at.x, cy = at.y - r * 0.85;
    if (count > 1) {
      const down = 1.75 * flat, reach = Math.min(r, hexPx * 0.24);
      tip = { x: at.x, y: at.y + hexPx * 0.1 * flat };
      x = tip.x + reach * Math.sqrt(1.92 ** 2 - down ** 2);
      cy = tip.y + reach * down;
    } else if (count) {
      tip = { x: at.x + hexPx * 0.12, y: at.y + hexPx * 0.16 };
      x = Math.min(tip.x + r * 1.72, at.x + Math.max(0, hexPx * 0.85 - r));
      cy = tip.y - r * 0.8;
    }
    const toTip = Math.atan2(tip.y - cy, tip.x - x), left = Math.min(x - r, tip.x), top = Math.min(cy - r, tip.y);
    hits.push({ hex, rect: { x: left, y: top, w: x + r - left, h: Math.max(cy + r, tip.y) - top } });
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
