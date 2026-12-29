// A city pin: a small map pin whose point stands on the tile's centre, with a city in its head. Red when the tile can no
// longer take a city. Drawn over the unit tokens, inside the hex the hover repaint clips to.
import type { Hex } from '../types';
import { tintedIcon } from '../icons';
import { ATLAS } from './style';

export interface CityPin { hex: Hex; blocked: boolean }

export function drawCityPins(ctx: CanvasRenderingContext2D, pins: readonly CityPin[], occupied: (hex: Hex) => boolean, toScreen: (hex: Hex) => { x: number; y: number }, hexPx: number): void {
  for (const { hex, blocked } of pins) {
    // A unit there would hide it: a smaller pin stands at its foot, on the side no badge uses, still inside the tile, so a click on it lands there.
    const at = toScreen(hex), aside = occupied(hex);
    const r = Math.max(5, Math.min(15, hexPx * (aside ? 0.25 : 0.34)));
    const x = at.x + (aside ? hexPx * 0.48 : 0), cy = at.y + (aside ? hexPx * 0.26 : -r * 0.85), tip = cy + r * 1.75;
    ctx.save();
    ctx.beginPath();
    // The head's arc, open at the foot, closed by the two straight sides that meet at the point.
    ctx.arc(x, cy, r, Math.PI * 0.8, Math.PI * 0.2);
    ctx.lineTo(x, tip);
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
}
