// Contestable Factory-to-Factory road corridors for Industry (Beta) (#3333).
// Drawn in screen space through `worldToScreen` so both the 2D atlas and 3D painted table stay aligned.
import type { LookId } from '../brand/look';
import { corridorCityName } from '../industry';
import { rgba } from '../theme';
import type { CorridorView, Hex, PlayerView } from '../types';
import { isFar } from './grid';
import { FONTS } from './sprites';

type Pt = { x: number; y: number };
type S2 = (h: Hex) => Pt;

const CORRIDOR_HALO = '#f7f1e3';
const CORRIDOR_ACTIVE = '#b46b1a';
const CORRIDOR_BLOCKED = '#b91c1c';
const CORRIDOR_AMBER = '#d97706';

export interface CorridorDrawSummary {
  corridor: CorridorView;
  selected: boolean;
  blocked: boolean;
}

/** Determine which corridors to render and whether each is highlighted by the selected city. */
export function visibleCorridors(view: PlayerView, selectedCity: number | null): CorridorDrawSummary[] {
  const list = view.industry?.active_corridors;
  if (!list?.length) return [];
  return list.map((corridor) => ({
    corridor,
    selected: selectedCity !== null && (corridor.from === selectedCity || corridor.to === selectedCity),
    blocked: Boolean(corridor.blocked_at),
  }));
}

function strokeSmoothPath(ctx: CanvasRenderingContext2D, pts: readonly Pt[]) {
  if (pts.length < 2) return;
  ctx.beginPath();
  ctx.moveTo(pts[0]!.x, pts[0]!.y);
  if (pts.length === 2) {
    ctx.lineTo(pts[1]!.x, pts[1]!.y);
    return;
  }
  for (let i = 1; i < pts.length - 1; i++) {
    const cur = pts[i]!;
    const next = pts[i + 1]!;
    ctx.quadraticCurveTo(cur.x, cur.y, (cur.x + next.x) / 2, (cur.y + next.y) / 2);
  }
  const last = pts[pts.length - 1]!;
  ctx.lineTo(last.x, last.y);
}

function polylineMidpoint(pts: readonly Pt[]): Pt {
  if (pts.length === 1) return pts[0]!;
  let total = 0;
  for (let i = 1; i < pts.length; i++) {
    total += Math.hypot(pts[i]!.x - pts[i - 1]!.x, pts[i]!.y - pts[i - 1]!.y);
  }
  const half = total / 2;
  let acc = 0;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1]!, b = pts[i]!;
    const seg = Math.hypot(b.x - a.x, b.y - a.y);
    if (acc + seg >= half && seg > 0) {
      const t = (half - acc) / seg;
      return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
    }
    acc += seg;
  }
  return pts[Math.floor(pts.length / 2)]!;
}

/** Pull both endpoints slightly back from the city centres so city badges stay uncluttered. */
function trimmedPoints(pts: Pt[], trim: number): Pt[] {
  if (pts.length < 2) return pts;
  const out = pts.map((p) => ({ ...p }));
  const pull = (a: Pt, b: Pt): Pt => {
    const dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy);
    if (d <= trim * 1.5) return a;
    return { x: a.x + (dx / d) * trim, y: a.y + (dy / d) * trim };
  };
  out[0] = pull(out[0]!, out[1]!);
  out[out.length - 1] = pull(out[out.length - 1]!, out[out.length - 2]!);
  return out;
}

function drawArrowHead(ctx: CanvasRenderingContext2D, from: Pt, to: Pt, size: number, color: string) {
  const dx = to.x - from.x, dy = to.y - from.y, len = Math.hypot(dx, dy);
  if (len < 1) return;
  const ux = dx / len, uy = dy / len;
  const back = { x: to.x - ux * size, y: to.y - uy * size };
  const half = size * 0.55;
  ctx.beginPath();
  ctx.moveTo(to.x, to.y);
  ctx.lineTo(back.x - uy * half, back.y + ux * half);
  ctx.lineTo(back.x + uy * half, back.y - ux * half);
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
}

/** Draw active & interrupted road-corridor lines beneath units and city banners. */
export function drawCorridorLines(
  ctx: CanvasRenderingContext2D,
  view: PlayerView,
  selectedCity: number | null,
  s2: S2,
  hexPx: number,
  w: number,
  h: number,
  look: LookId,
): void {
  const items = visibleCorridors(view, selectedCity);
  if (!items.length) return;
  const far = isFar(hexPx);
  const pad = hexPx * 2;
  const onScreen = (p: Pt) => p.x >= -pad && p.x <= w + pad && p.y >= -pad && p.y <= h + pad;

  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  for (const { corridor, selected, blocked } of items) {
    if (!blocked && corridor.production > 0 && (corridor.path?.length ?? 0) >= 2) {
      const raw = corridor.path!.map(s2);
      if (!raw.some(onScreen)) continue;
      const pts = trimmedPoints(raw, hexPx * 0.32);
      const width = selected ? Math.max(2.6, Math.min(4.2, hexPx * 0.085)) : Math.max(1.8, Math.min(2.8, hexPx * 0.055));
      const dash = [Math.max(5, hexPx * 0.18), Math.max(4, hexPx * 0.12)];

      // Subtle vellum halo so the corridor reads cleanly over dark forests and rivers.
      ctx.globalAlpha = selected ? 0.85 : 0.42;
      ctx.strokeStyle = CORRIDOR_HALO;
      ctx.lineWidth = width + 2.4;
      ctx.setLineDash(dash);
      strokeSmoothPath(ctx, pts);
      ctx.stroke();

      ctx.globalAlpha = selected ? 0.96 : 0.55;
      ctx.strokeStyle = CORRIDOR_ACTIVE;
      ctx.lineWidth = width;
      ctx.setLineDash(dash);
      strokeSmoothPath(ctx, pts);
      ctx.stroke();
      ctx.setLineDash([]);

      // Directional arrowhead into the recipient city.
      const prev = pts[pts.length - 2]!;
      const tip = pts[pts.length - 1]!;
      drawArrowHead(ctx, prev, tip, selected ? Math.max(7, hexPx * 0.22) : Math.max(5, hexPx * 0.15), CORRIDOR_ACTIVE);

      // Compact midpoint pill when either endpoint city is selected (keeps map uncluttered otherwise).
      if (selected && !far) {
        const mid = polylineMidpoint(pts);
        const label = `+${corridor.production} Production`;
        ctx.font = `600 11px ${FONTS[look].sans}`;
        const tw = ctx.measureText(label).width + 12;
        const th = 20;
        const x = mid.x - tw / 2;
        const y = mid.y - th / 2 - 14;
        ctx.globalAlpha = 0.95;
        ctx.fillStyle = CORRIDOR_HALO;
        ctx.strokeStyle = CORRIDOR_ACTIVE;
        ctx.lineWidth = 1.25;
        ctx.beginPath();
        ctx.roundRect?.(x, y, tw, th, 4);
        if (!ctx.roundRect) ctx.rect(x, y, tw, th);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#3f2812';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(label, mid.x, y + th / 2 + 0.5);
      }
    } else if (blocked && corridor.blocked_at && selected) {
      const fromCity = view.cities.find((c) => c.id === corridor.from);
      const toCity = view.cities.find((c) => c.id === corridor.to);
      if (!fromCity || !toCity) continue;
      const a = s2(fromCity.pos);
      const cut = s2(corridor.blocked_at);
      const b = s2(toCity.pos);
      if (!onScreen(a) && !onScreen(cut) && !onScreen(b)) continue;

      ctx.globalAlpha = 0.78;
      ctx.strokeStyle = CORRIDOR_HALO;
      ctx.lineWidth = 4.5;
      ctx.setLineDash([5, 5]);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(cut.x, cut.y);
      ctx.stroke();

      ctx.strokeStyle = rgba(CORRIDOR_BLOCKED, 0.9);
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(cut.x, cut.y);
      ctx.stroke();

      ctx.globalAlpha = 0.48;
      ctx.strokeStyle = CORRIDOR_AMBER;
      ctx.setLineDash([3, 6]);
      ctx.beginPath();
      ctx.moveTo(cut.x, cut.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }
  ctx.restore();
}

/**
 * Draw crisp cut badges on every interrupted road pass (`blocked_at`). Drawn above units so an enemy
 * occupying the pass never hides the interruption indicator.
 */
export function drawCorridorCutMarkers(
  ctx: CanvasRenderingContext2D,
  view: PlayerView,
  selectedCity: number | null,
  s2: S2,
  hexPx: number,
  w: number,
  h: number,
  look: LookId,
): void {
  const items = visibleCorridors(view, selectedCity)
    .filter((x) => x.blocked && x.corridor.blocked_at)
    .sort((a, b) => Number(b.selected) - Number(a.selected));
  if (!items.length) return;
  const far = isFar(hexPx);
  const pad = hexPx * 2;
  const seenHex = new Set<string>();

  ctx.save();
  for (const { corridor, selected } of items) {
    const hex = corridor.blocked_at!;
    const key = `${hex.q},${hex.r}`;
    if (seenHex.has(key)) continue;
    seenHex.add(key);

    const p = s2(hex);
    if (p.x < -pad || p.x > w + pad || p.y < -pad || p.y > h + pad) continue;
    // Offset slightly to the upper-right shoulder of the tile so the occupying unit's face stays clear.
    const cx = p.x + Math.min(18, hexPx * 0.28);
    const cy = p.y - Math.min(16, hexPx * 0.24);
    const r = Math.max(far ? 6 : 8, Math.min(11, hexPx * 0.22));

    // High-contrast vellum halo + amber-red disc + white × cut mark.
    ctx.beginPath();
    ctx.arc(cx, cy, r + 2, 0, Math.PI * 2);
    ctx.fillStyle = CORRIDOR_HALO;
    ctx.fill();

    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.fillStyle = CORRIDOR_AMBER;
    ctx.fill();
    ctx.lineWidth = 1.75;
    ctx.strokeStyle = CORRIDOR_BLOCKED;
    ctx.stroke();

    const arm = r * 0.46;
    ctx.strokeStyle = '#fffaf0';
    ctx.lineWidth = Math.max(1.8, r * 0.22);
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(cx - arm, cy - arm);
    ctx.lineTo(cx + arm, cy + arm);
    ctx.moveTo(cx + arm, cy - arm);
    ctx.lineTo(cx - arm, cy + arm);
    ctx.stroke();

    if (selected && !far) {
      const tag = `Cut · ${corridorCityName(view, corridor.to)}`;
      ctx.font = `600 10.5px ${FONTS[look].sans}`;
      const tw = ctx.measureText(tag).width + 10;
      const th = 18;
      const tx = cx - tw / 2;
      const ty = cy - r - th - 4;
      ctx.fillStyle = CORRIDOR_HALO;
      ctx.strokeStyle = CORRIDOR_BLOCKED;
      ctx.lineWidth = 1.25;
      ctx.beginPath();
      ctx.roundRect?.(tx, ty, tw, th, 4);
      if (!ctx.roundRect) ctx.rect(tx, ty, tw, th);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = CORRIDOR_BLOCKED;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(tag, cx, ty + th / 2 + 0.5);
    }
  }
  ctx.restore();
}
