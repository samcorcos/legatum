// Units close together on a map seen from far off share one mark with their number: on the 2D map zoomed out (`render.ts`) and on
// the Empire map (`empireMap.ts`).
import LOOK from './mapLook.json' with { type: 'json' };
import { FONTS } from './sprites';
import type { Rect } from './compass';
import type { Point } from './view';

/** Units whose marks stand this close, across and down, in px, would cover each other. */
const { nearX: NEAR_X, nearY: NEAR_Y } = LOOK.group;

/** Where a unit's mark stands, in px, and with which others it may share one: those of the same `kind`. */
export interface Stand extends Point { id: number; kind: string }

/** The units that share a mark, by the one whose place it takes. The one with the most others round it comes first, so that a front becomes a few marks in the middle of their men. */
export function gather<T extends Stand>(stands: readonly T[]): Map<T, T[]> {
  const kinds = new Map<string, T[]>(), groups = new Map<T, T[]>();
  for (const s of stands) { const list = kinds.get(s.kind); if (list) list.push(s); else kinds.set(s.kind, [s]); }
  for (const list of kinds.values()) {
    const round = list.map((a) => list.filter((b) => Math.abs(a.x - b.x) < NEAR_X && Math.abs(a.y - b.y) < NEAR_Y)), left = new Set(list);
    while (left.size) {
      let most = -1, of: T[] = [];
      list.forEach((a, i) => {
        if (!left.has(a) || round[i]!.length <= of.length) return;
        const others = round[i]!.filter((b) => left.has(b));
        if (others.length > of.length) { most = i; of = others; }
      });
      groups.set(list[most]!, of);
      for (const s of of) left.delete(s);
    }
  }
  return groups;
}

/** How much of a name's box these cover, in px². */
export const coveredBy = (name: Rect, by: readonly Rect[]) => by.reduce((sum, b) => sum + Math.max(0, Math.min(name.x + name.w, b.x + b.w) - Math.max(name.x, b.x)) * Math.max(0, Math.min(name.y + name.h, b.y + b.h) - Math.max(name.y, b.y)), 0);

/** The room that number takes. */
export const countRect = (count: number, x: number, y: number): Rect => { const w = 6 + 5.5 * String(count).length; return { x: x - w / 2, y: y - 6, w, h: 12 }; };

/** How many units a mark stands for, in a small plate centred at `x`, `y`. */
export function drawCount(ctx: CanvasRenderingContext2D, count: number, x: number, y: number) {
  ctx.save();
  ctx.font = `700 9px ${FONTS.atlas.sans}`;
  const wide = Math.max(11, ctx.measureText(String(count)).width + 6);
  ctx.beginPath(); ctx.roundRect(x - wide / 2, y - 5.5, wide, 11, 5.5);
  ctx.fillStyle = LOOK.mark.disc; ctx.fill();
  ctx.strokeStyle = LOOK.mark.ink; ctx.lineWidth = 1; ctx.stroke();
  ctx.fillStyle = LOOK.mark.ink; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  ctx.fillText(String(count), x, y + 0.5);
  ctx.restore();
}
