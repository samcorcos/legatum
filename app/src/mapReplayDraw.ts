// Canvas 2D renderer for the post-game map replay: cached parchment/atlas terrain base
// plus crisp per-turn empire fills, keylined borders, city markers, and capital stars.
import { DIRECTIONS, edgeCorners, hexAt, hexCorner, hexToPixel, neighbor, tileIndex } from './hex';
import { minimapLayout, worldToMini, type MinimapLayout } from './map/minimapView';
import { HEX_SIZE } from './map/render';
import { CAPITAL_GILT } from './map/sprites';
import { MAP_STYLES } from './map/style';
import type { ReplayCity, ReplayTurnState } from './mapReplay';
import { playerColor } from './theme';
import type { PlayerId, Terrain } from './types';

export { minimapLayout, type MinimapLayout };

const INK_DARK = '#2b2419';
const INK_PAPER = '#fffaf0';

function mix(a: string, b: string, k: number): string {
  const pa = parseInt(a.slice(1), 16), pb = parseInt(b.slice(1), 16);
  const ch = (p: number, s: number) => (p >> s) & 255;
  const c = (s: number) => Math.round(ch(pa, s) * (1 - k) + ch(pb, s) * k);
  return `#${((c(16) << 16) | (c(8) << 8) | c(0)).toString(16).padStart(6, '0')}`;
}

function hexPath(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number) {
  ctx.beginPath();
  for (let i = 0; i < 6; i++) {
    const [x, y] = hexCorner(cx, cy, r, i);
    if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y);
  }
  ctx.closePath();
}

function drawStar(ctx: CanvasRenderingContext2D, cx: number, cy: number, outer: number, inner: number) {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const r = i % 2 === 0 ? outer : inner;
    const angle = -Math.PI / 2 + (i * Math.PI) / 5;
    const x = cx + Math.cos(angle) * r;
    const y = cy + Math.sin(angle) * r;
    if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y);
  }
  ctx.closePath();
}

/**
 * Render the static terrain base into an offscreen canvas (rebuilt only on resize/DPR change).
 */
export function drawReplayTerrain(
  ctx: CanvasRenderingContext2D,
  width: number,
  terrain: readonly (Terrain | null)[],
  layout: MinimapLayout,
  dpr: number,
) {
  const style = MAP_STYLES.atlas;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.fillStyle = mix(style.unexplored, '#6b5a3a', 0.12);
  ctx.fillRect(0, 0, layout.w, layout.h);

  const r = HEX_SIZE * layout.scale;
  const palette = new Map<Terrain, string>();
  const colorOf = (t: Terrain) => {
    let c = palette.get(t);
    if (!c) {
      // Deepen atlas pastels slightly so territory fills and borders stay legible at overview scale.
      c = t === 'Ocean' || t === 'Coast'
        ? mix(style.pal[t], '#2f4b5e', 0.14)
        : mix(style.pal[t], '#4a3920', 0.12);
      palette.set(t, c);
    }
    return c;
  };

  for (let i = 0; i < terrain.length; i++) {
    const t = terrain[i];
    if (!t) continue;
    const hex = hexAt(i, width);
    const w = hexToPixel(hex, HEX_SIZE);
    const p = worldToMini(layout, w.x, w.y);
    ctx.fillStyle = colorOf(t);
    hexPath(ctx, p.x, p.y, r + 0.35);
    ctx.fill();
  }

  // Subtle cartographic relief marks on Mountains so chokepoints and ranges read clearly.
  if (r >= 2.2) {
    ctx.strokeStyle = 'rgba(43, 36, 25, 0.34)';
    ctx.lineWidth = Math.max(0.7, r * 0.14);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    for (let i = 0; i < terrain.length; i++) {
      if (terrain[i] !== 'Mountains') continue;
      const hex = hexAt(i, width);
      const w = hexToPixel(hex, HEX_SIZE);
      const p = worldToMini(layout, w.x, w.y);
      const s = r * 0.42;
      ctx.beginPath();
      ctx.moveTo(p.x - s, p.y + s * 0.55);
      ctx.lineTo(p.x, p.y - s * 0.65);
      ctx.lineTo(p.x + s, p.y + s * 0.55);
      ctx.stroke();
    }
  }
}

export interface DrawReplayTurnOptions {
  /** Boost territory tint and border keylines for downscaled video / mobile readability. */
  emphasizeBorders?: boolean;
  /** Optional canvas offset (CSS px) when compositing the map inside a larger 16:9 export frame. */
  offsetX?: number;
  offsetY?: number;
  /** Skip clearing the full canvas before drawing (when compositing into a pre-filled export frame). */
  skipClear?: boolean;
}

/**
 * Draw the current turn's empire territories, crisp keylined borders, city markers, and capital stars
 * on top of the cached terrain base.
 */
export function drawReplayTurn(
  ctx: CanvasRenderingContext2D,
  base: CanvasImageSource,
  width: number,
  height: number,
  state: ReplayTurnState,
  layout: MinimapLayout,
  dpr: number,
  focus: PlayerId | null,
  reduceMotion: boolean,
  options: DrawReplayTurnOptions = {},
) {
  const ox = options.offsetX ?? 0;
  const oy = options.offsetY ?? 0;
  const emphasize = Boolean(options.emphasizeBorders);

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (!options.skipClear) {
    ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  }
  ctx.drawImage(base, Math.round(ox * dpr), Math.round(oy * dpr));
  ctx.setTransform(dpr, 0, 0, dpr, ox * dpr, oy * dpr);

  const r = HEX_SIZE * layout.scale;
  const { owners, changedTiles, cities, turn } = state;
  const total = Math.min(owners.length, width * height);
  const fillAlpha = emphasize ? 0.58 : 0.48;
  const dimFillAlpha = emphasize ? 0.18 : 0.16;

  // 1. Territory fills
  for (let i = 0; i < total; i++) {
    const owner = owners[i];
    if (owner < 0) continue;
    const hex = hexAt(i, width);
    const w = hexToPixel(hex, HEX_SIZE);
    const p = worldToMini(layout, w.x, w.y);
    const dimmed = focus !== null && focus !== owner;
    ctx.globalAlpha = dimmed ? dimFillAlpha : fillAlpha;
    ctx.fillStyle = playerColor(owner);
    hexPath(ctx, p.x, p.y, r + 0.35);
    ctx.fill();

    // Warm gilt pulse on tiles that changed hands on this exact turn.
    if (!reduceMotion && !dimmed && changedTiles.has(i)) {
      ctx.globalAlpha = emphasize ? 0.32 : 0.28;
      ctx.fillStyle = CAPITAL_GILT;
      hexPath(ctx, p.x, p.y, r + 0.25);
      ctx.fill();
    }
  }

  // 2. Keylined empire borders (dark ink outer edge + bright empire inner stroke)
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  const borderWidth = emphasize
    ? Math.max(1.8, Math.min(4.2, r * 0.52))
    : Math.max(1.2, Math.min(3.2, r * 0.42));
  const inkPad = emphasize ? 1.5 : 1.1;
  for (let pass = 0; pass < 2; pass++) {
    for (let i = 0; i < total; i++) {
      const owner = owners[i];
      if (owner < 0) continue;
      const dimmed = focus !== null && focus !== owner;
      const hex = hexAt(i, width);
      let hasEdge = false;
      for (let d = 0; d < DIRECTIONS.length; d++) {
        const ni = tileIndex(neighbor(hex, d), width, height);
        if (ni < 0 || owners[ni] !== owner) { hasEdge = true; break; }
      }
      if (!hasEdge) continue;
      const w = hexToPixel(hex, HEX_SIZE);
      const p = worldToMini(layout, w.x, w.y);
      ctx.globalAlpha = dimmed ? 0.24 : pass === 0 ? (emphasize ? 0.68 : 0.55) : 0.98;
      ctx.strokeStyle = pass === 0 ? INK_DARK : playerColor(owner);
      ctx.lineWidth = pass === 0 ? borderWidth + inkPad : borderWidth;
      ctx.beginPath();
      for (let d = 0; d < DIRECTIONS.length; d++) {
        const ni = tileIndex(neighbor(hex, d), width, height);
        if (ni >= 0 && owners[ni] === owner) continue;
        const [a, b] = edgeCorners(d);
        const [ax, ay] = hexCorner(p.x, p.y, r * 0.88, a);
        const [bx, by] = hexCorner(p.x, p.y, r * 0.88, b);
        ctx.moveTo(ax, ay);
        ctx.lineTo(bx, by);
      }
      ctx.stroke();
    }
  }
  ctx.globalAlpha = 1;

  // 3. City markers and original capital stars
  const citySize = Math.max(3.2, Math.min(5.2, r * 0.65));
  const capRadius = Math.max(5.2, Math.min(8.2, r * 0.95));
  for (const c of cities) {
    const hex = hexAt(c.tile, width);
    const w = hexToPixel(hex, HEX_SIZE);
    const p = worldToMini(layout, w.x, w.y);
    const dimmed = focus !== null && focus !== c.owner;
    ctx.globalAlpha = dimmed ? 0.3 : 1;

    // Highlight ring on the exact turn a city is founded or captured.
    const landmarkNow = !reduceMotion && (c.foundedTurn === turn || c.capturedTurn === turn);
    if (landmarkNow && !dimmed) {
      const ring = (c.capital ? capRadius : citySize) + 4.5;
      ctx.beginPath();
      ctx.arc(p.x, p.y, ring, 0, Math.PI * 2);
      ctx.strokeStyle = INK_PAPER;
      ctx.lineWidth = 3.2;
      ctx.stroke();
      ctx.strokeStyle = c.capturedTurn === turn ? '#c1271b' : CAPITAL_GILT;
      ctx.lineWidth = 1.8;
      ctx.stroke();
    }

    if (c.capital) {
      // Original capital: dark ink medallion with owner ring + gilt 5-point star.
      ctx.beginPath();
      ctx.arc(p.x, p.y, capRadius, 0, Math.PI * 2);
      ctx.fillStyle = INK_DARK;
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = playerColor(c.owner);
      ctx.stroke();

      drawStar(ctx, p.x, p.y, capRadius * 0.68, capRadius * 0.32);
      ctx.fillStyle = CAPITAL_GILT;
      ctx.fill();
    } else {
      // Ordinary city: crisp square marker with dark ink outline + parchment center dot.
      ctx.fillStyle = playerColor(c.owner);
      ctx.strokeStyle = INK_DARK;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.rect(p.x - citySize, p.y - citySize, citySize * 2, citySize * 2);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = INK_PAPER;
      ctx.beginPath();
      ctx.arc(p.x, p.y, Math.max(1.1, citySize * 0.34), 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.globalAlpha = 1;
}

/** Find the nearest replay city within `radius` CSS px of `(x, y)` for hover tooltips. */
export function replayCityNear(
  cities: readonly ReplayCity[],
  width: number,
  layout: MinimapLayout,
  x: number,
  y: number,
  radius = 12,
): { city: ReplayCity; x: number; y: number } | null {
  let best: { city: ReplayCity; x: number; y: number; d2: number } | null = null;
  const maxD2 = radius * radius;
  for (const city of cities) {
    const w = hexToPixel(hexAt(city.tile, width), HEX_SIZE);
    const p = worldToMini(layout, w.x, w.y);
    const dx = p.x - x, dy = p.y - y;
    const d2 = dx * dx + dy * dy;
    if (d2 <= maxD2 && (!best || d2 < best.d2)) {
      best = { city, x: p.x, y: p.y, d2 };
    }
  }
  return best ? { city: best.city, x: best.x, y: best.y } : null;
}
