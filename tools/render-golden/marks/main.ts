// The turn's marks as the web map draws them (render.ts `draw`): the Settle lens's tint (drawLens.ts), the selected
// unit's reach, an aircraft base's range rings (airOverlay.ts), the barbarian camps, the screen's dark
// edge, the natural wonders' badges (wonderArt.ts), the other units' pending lines, the route with its turn roundels,
// the selection mark and the Settle lens's badges (its labels pass), in that order, onto a transparent
// canvas. The golden
// source of the native overlay (crates/render/src/overlay.rs). The marks themselves (reach tiles, route steps) come
// from the fixture, so this checks the drawing only; crates/client's parity tests check how they are worked out.
import '../../../app/src/brand/fonts';
import type { Hex } from '../../../app/src/types';
import type { PathStep } from '../../../app/src/path';
import { MAP_STYLES } from '../../../app/src/map/style';
import { HEX_SIZE, K, boundary, centerX, centerY, hexPath, tracePolylines } from '../../../app/src/map/grid';
import { hexToPixel, tileIndex } from '../../../app/src/hex';
import { rgba } from '../../../app/src/theme';
import * as render from '../../../app/src/map/render';
import { drawAirRings, type AirOverlay } from '../../../app/src/map/airOverlay';
import { drawLens } from '../../../app/src/map/drawLens';
import type { SiteBand } from '../../../app/src/map/settleAdvice';
import { drawWonderBadges } from '../../../app/src/map/wonderArt';
import { tokenHalf } from '../../../app/src/map/grid';
import { tintedIcon } from '../../../app/src/icons';
import { YIELD_FILL } from '../../../app/src/map/yieldIcons';
import type { PlayerView, Wonder } from '../../../app/src/types';

type Marks = {
  width: number; height: number;
  selected: Hex | null; reach: Hex[]; reach_from: Hex | null;
  route: { from: Hex; steps: { hex: Hex; turn: number; ends_turn: boolean }[]; attack: boolean; confirm: boolean } | null;
  pending: { from: Hex; to: Hex; attack: boolean }[];
  settle?: { hex: Hex; band: SiteBand; rank?: number; colonia?: boolean; faded?: boolean }[];
  camps?: { hex: Hex; visible: boolean }[];
  /** The natural wonders' badges (crates/render/src/pieces/wonders.rs), units resting on some of their tiles. */
  wonders?: { hex: Hex; wonder: Wonder; visible: boolean }[];
  units?: Hex[];
  /** The screen's dark edge (crates/render/src/shader.wgsl). */
  vignette?: boolean;
  air?: { center: Hex; rings: { radius: number; guard: boolean }[]; colour: number[] } | null;
};
type Cam = { x: number; y: number; zoom: number };

function paint(ctx: CanvasRenderingContext2D, m: Marks, cam: Cam, w: number, h: number, dpr: number) {
  const S = MAP_STYLES.atlas;
  const W = m.width, H = m.height;
  const z = cam.zoom, hexPx = HEX_SIZE * z, px = 1 / z;
  const worldT = () => ctx.setTransform(dpr * z, 0, 0, dpr * z, dpr * (w / 2 - cam.x * z), dpr * (h / 2 - cam.y * z));
  const screenT = () => ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const S2 = (hx: Hex) => { const p = hexToPixel(hx, HEX_SIZE); return render.worldToScreen(cam, w, h, p.x, p.y); };
  // The Settle lens's tint pass (render.ts draws it with the land, under the turn's marks).
  const lensTiles = (m.settle ?? []).map((s) => ({ index: tileIndex(s.hex, W, H), band: s.band, rank: s.rank, colonia: s.colonia, faded: !!s.faded }));
  if (lensTiles.length) drawLens(ctx, lensTiles, cam as unknown as Parameters<typeof drawLens>[2], w, h, W, dpr, 'atlas');
  worldT();
  // Movement reach: a wash plus an edge.
  if (m.reach.length) {
    const reach = new Set(m.reach.map((t) => tileIndex(t, W, H)));
    ctx.beginPath();
    for (const i of reach) hexPath(ctx, centerX(i, W), centerY(i, W), HEX_SIZE - 2 * K);
    ctx.fillStyle = S.ink.reachFill;
    ctx.fill();
    const start = tileIndex(m.reach_from!, W, H);
    const lines = boundary([...reach, start], (i) => reach.has(i) || i === start, W, H);
    ctx.beginPath();
    tracePolylines(ctx, lines);
    ctx.strokeStyle = S.ink.reachEdge;
    ctx.lineWidth = 1.2 * px;
    ctx.lineCap = 'round';
    ctx.setLineDash(S.ink.reachDash ? S.ink.reachDash.map((d) => d * px) : []);
    ctx.stroke();
    ctx.setLineDash([]);
  }
  // An aircraft base's range rings (its labels and picks are not drawn here).
  if (m.air) {
    const rings: AirOverlay['rings'] = m.air.rings.map((r) => ({ radius: r.radius, label: '', line: r.guard ? 'dashed' : 'solid' }));
    const hex = '#' + m.air.colour.slice(0, 3).map((c) => c.toString(16).padStart(2, '0')).join('');
    drawAirRings(ctx, { center: m.air.center, rings, candidates: [], pickKind: null, hover: null }, W, H, hex, px);
  }
  // Barbarian camps: a faint wash inside a dashed red hex, fainter where only remembered.
  for (const camp of m.camps ?? []) {
    const p = hexToPixel(camp.hex, HEX_SIZE);
    ctx.beginPath();
    hexPath(ctx, p.x, p.y, HEX_SIZE * 0.9);
    ctx.fillStyle = rgba(S.barb.ink, camp.visible ? 0.1 : 0.06);
    ctx.fill();
    ctx.setLineDash([5 * px, 3 * px]);
    ctx.strokeStyle = rgba(S.barb.blood, camp.visible ? 0.9 : 0.5);
    ctx.lineWidth = S.pen.line * px;
    ctx.stroke();
    ctx.setLineDash([]);
  }
  screenT();
  if (m.vignette) {
    ctx.save();
    ctx.translate(w / 2, h * 0.52);
    ctx.scale(w, h);
    const gr = ctx.createRadialGradient(0, 0, 0, 0, 0, 0.72);
    gr.addColorStop(0.55, rgba(S.vignetteColor, 0));
    gr.addColorStop(1, rgba(S.vignetteColor, S.vignette));
    ctx.fillStyle = gr;
    ctx.fillRect(-0.5, -0.52, 1, 1);
    ctx.restore();
  }
  if (m.wonders) {
    const tiles: { explored: boolean; visible: boolean; wonder?: Wonder }[] = Array.from({ length: W * H }, () => ({ explored: false, visible: false }));
    for (const t of m.wonders) tiles[tileIndex(t.hex, W, H)] = { explored: true, visible: t.visible, wonder: t.wonder };
    const t = tokenHalf(hexPx);
    const units = (m.units ?? []).map((u) => { const p = S2(u); return { x: p.x - t, y: p.y - t, w: t * 2, h: t * 2 }; });
    drawWonderBadges(ctx, { width: W, height: H, tiles } as unknown as PlayerView, cam as Parameters<typeof drawWonderBadges>[2], w, h, dpr, false, [], units)();
  }
  // Pending move lines for other units.
  for (const l of m.pending) {
    const a = S2(l.from);
    const b = S2(l.to);
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.strokeStyle = rgba(l.attack ? S.ink.attack : S.ink.route, 0.6);
    ctx.lineWidth = 1.5;
    ctx.setLineDash([3, 5]);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.beginPath();
    ctx.arc(b.x, b.y, 3.5, 0, Math.PI * 2);
    ctx.fillStyle = l.attack ? S.ink.attack : S.ink.route;
    ctx.fill();
  }
  // Path preview with turn markers (a still map: no marching dashes, the tap-again ring at rest).
  if (m.route) {
    const path: PathStep[] = m.route.steps.map((s) => ({ hex: s.hex, turn: s.turn, endsTurn: s.ends_turn }) as PathStep);
    const inp = { path, pathAttack: m.route.attack, pathDoomed: false, routeStops: [], pathConfirm: m.route.confirm, time: 0 };
    const unit = { pos: m.route.from };
    (render.drawRoute as (...a: unknown[]) => unknown)(ctx, inp, S, 'atlas', S2, unit);
  }
  // The selection mark, held still.
  if (m.selected) {
    const p = S2(m.selected);
    (render as unknown as { drawSelection: (...a: unknown[]) => void }).drawSelection(ctx, p.x, p.y, hexPx, 0.5, null, null);
  }
  // The Settle badges on the top three (render.ts draws its labels pass over the tokens; no tokens here).
  if (lensTiles.length) drawLens(ctx, lensTiles, cam as unknown as Parameters<typeof drawLens>[2], w, h, W, dpr, 'atlas', 'labels');
}

async function ready() {
  for (const f of ['700 13px "Cormorant"', '600 13px "Libre Franklin"', '700 12px "Libre Franklin"']) await document.fonts.load(f);
  await document.fonts.ready;
  // The badges' yield icons load on first use: ask for each at both densities, then give them time to decode.
  const icons = () => (['food', 'production', 'gold', 'science'] as const).every((k) => [1, 2].every((d) => tintedIcon(`yield-${k}`, YIELD_FILL[k], Math.round(12 * 1.05 * d))));
  for (let i = 0; !icons(); i++) {
    if (i > 200) throw new Error('the yield icons did not load');
    await new Promise((r) => setTimeout(r, 50));
  }
}

(window as unknown as { golden: unknown }).golden = { paint, ready };
