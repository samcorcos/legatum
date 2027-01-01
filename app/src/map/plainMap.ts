// The flat 2D map's land and what stands on it: one colour a hex, simple symbols and each empire's own colour, painted once
// onto a layer a little larger than the window and slid about while the map pans. Its colours, symbols and sizes are in
// mapLook.json, shared with the Empire view. The 3D map draws none of this.
import look from './mapLook.json' with { type: 'json' };
import type { Faction, PlayerView, Terrain, UnitKind } from '../types';
import { buildingIconName, isWaterTerrain, unitIconName, wallTierOf } from '../data';
import { tintedIcon } from '../icons';
import { tileIndex } from '../hex';
import { rgba } from '../theme';
import { unmetSeats } from '../empires';
import { sitesOf } from './constructionSites';
import { CORNERS, centerX, centerY, HEX_SIZE, hexPath, isFar, neighborIndex, tilesInRect } from './grid';
import { landmarksOf } from './landmarks';
import { buildRiverNetwork, type RiverNetwork } from './riverArt';
import { cached, canvas, FONTS } from './sprites';
import { mapBorderColor, mapPlayerColor } from './style';
import { tombPieces } from './tombLandmark';
import { symbolInk } from './unitStandard';
import type { Camera } from './view';
import type { MomentHold } from './momentFx';
import { BARBARIAN } from '../barbarians';

type G = CanvasRenderingContext2D;
export const MAP_LOOK = look;
const { ground, fog, terrain: T, empire, road, mark: M, city: C, unit: U } = look;
const fillOf = (t: Terrain): string => ({ ...ground.land, ...ground.water })[t];

const mix = (a: string, b: string, t: number) => {
  const part = (c: string, i: number) => parseInt(c.slice(i, i + 2), 16);
  return `#${[1, 3, 5].map((i) => Math.round(part(a, i) * (1 - t) + part(b, i) * t).toString(16).padStart(2, '0')).join('')}`;
};

/**
 * Where a border drawn `inset` inside its hexes turns at corner `k` of one of them, from the middle of that hex. If the border goes on
 * round the same hex (`round`) it turns inside the corner. Otherwise it goes on in the next hex of the empire, and meets it on the side
 * they share, which is the one after the corner (`after`) or before it.
 */
export function borderCorner(k: number, inset: number, round: boolean, after: boolean): [number, number] {
  const [x, y] = CORNERS[k]!, d = inset * 2 / Math.sqrt(3);
  if (round) return [x * (HEX_SIZE - d), y * (HEX_SIZE - d)];
  const [tx, ty] = CORNERS[(k + (after ? 1 : 5)) % 6]!;
  return [x * HEX_SIZE + (tx - x) * d, y * HEX_SIZE + (ty - y) * d];
}

/** The outer sides of some hexes, `inset` inside them. */
export function borderPath(own: readonly number[], outside: (neighbour: number) => boolean, inset: number, W: number, H: number): Path2D {
  const p = new Path2D();
  for (const i of own) {
    const cx = centerX(i, W), cy = centerY(i, W), out = [0, 1, 2, 3, 4, 5].map((e) => outside(neighborIndex(i, e, W, H)));
    for (let e = 0; e < 6; e++) if (out[e]) {
      const a = borderCorner(e, inset, out[(e + 5) % 6]!, false), b = borderCorner((e + 1) % 6, inset, out[(e + 1) % 6]!, true);
      p.moveTo(cx + a[0], cy + a[1]); p.lineTo(cx + b[0], cy + b[1]);
    }
  }
  return p;
}

/** A hex's colour: its terrain's, tinted with its empire's, and paler out of sight, so what is in sight stands out. */
export function landColour(terrain: Terrain, owner: string | null, mine: boolean, visible: boolean): string {
  const tint = (mine ? empire.ownWash : empire.wash) * (isWaterTerrain(terrain) ? empire.waterWash : 1);
  const fill = owner ? mix(fillOf(terrain), owner, tint) : fillOf(terrain);
  return visible ? fill : mix(fill, fog.wash, fog.alpha);
}

/** Land with a symbol of its own. The rest must differ by colour alone (plainMap.test.ts). */
export const MARKED: ReadonlySet<Terrain> = new Set<Terrain>(['Forest', 'Hills', 'Mountains', 'Desert', 'Tundra']);

/** How far the painted layer runs past each side of the window, in CSS px: a pan inside this only moves the picture. */
const MARGIN = 160;
/** While the zoom changes the layer is stretched, up to this much; it is painted sharp once the zoom has rested this many ms. */
const STRETCH = 1.6;
export const ZOOM_REST_MS = 100;

interface Known { view: PlayerView; rivers: RiverNetwork | null; unmet: ReadonlySet<number>; cities: Map<number, PlayerView['cities'][number]> }

export interface PlainInput {
  view: PlayerView; cam: Camera; w: number; h: number; dpr: number;
  hold: Pick<MomentHold, 'owner' | 'cityOwner'> | null;
  /** Terrain symbols step back under a lens or the yields. */
  quiet: boolean;
  /** Yields show in the lower half of each hex, so an improvement's badge moves up. */
  yields: boolean;
  /** Changes when an icon has loaded. */
  epoch: string;
  /** What else lies on the land under the roads and works, and what it depends on. */
  under?: { key: unknown; draw: (g: G, cam: Camera, w: number, h: number) => void };
  occupied: (g: G, px: number) => void;
}

export class PlainGround {
  private layer: HTMLCanvasElement | null = null;
  private at = { x: 0, y: 0, zoom: 1 };
  private lastZoom = 0;
  private zoomedAt = -Infinity;
  private keys: unknown[] = [];
  private known: Known | null = null;
  /** Layers painted, and what the last one took: read by tests and the performance probe. */
  paints = 0;
  /** Whether the last frame painted it. */
  painted = false;
  lastWorkMs = 0;

  /** Whether the layer was stretched and wants another frame, once the zoom has rested, to be painted sharp. */
  draw(ctx: G, input: PlainInput, now = performance.now()): boolean {
    const { view, cam, w, h, dpr, hold, quiet, yields, epoch, under } = input, z = cam.zoom;
    const keys = [view, isFar(HEX_SIZE * z), w, h, dpr, quiet, yields, epoch, under?.key, hold && hold.owner.size + hold.cityOwner.size ? [...hold.owner, '|', ...hold.cityOwner].join() : ''];
    // Whole pixels, or a pan would blur every line.
    const snap = (v: number) => Math.round(v * z * dpr) / (z * dpr);
    if (z !== this.lastZoom) { this.lastZoom = z; this.zoomedAt = now; }
    const s = z / this.at.zoom, dx = (snap(cam.x) - this.at.x) * z, dy = (snap(cam.y) - this.at.y) * z;
    // How far the layer reaches past the window's edges.
    const roomX = (w / 2 + MARGIN) * s - w / 2, roomY = (h / 2 + MARGIN) * s - h / 2;
    const sharp = s === 1, usable = !!this.layer && keys.every((k, i) => k === this.keys[i]) && Math.abs(dx) <= roomX && Math.abs(dy) <= roomY &&
      (sharp || s <= STRETCH && now - this.zoomedAt < ZOOM_REST_MS);
    this.lastWorkMs = 0;
    this.painted = !usable;
    if (!usable) {
      const t0 = performance.now();
      this.keys = keys;
      this.at = { x: snap(cam.x), y: snap(cam.y), zoom: z };
      this.paint(input);
      this.paints++;
      this.lastWorkMs = performance.now() - t0;
    }
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (!usable) ctx.drawImage(this.layer!, -MARGIN * dpr, -MARGIN * dpr);
    else if (sharp) ctx.drawImage(this.layer!, Math.round((-MARGIN - dx) * dpr), Math.round((-MARGIN - dy) * dpr));
    else ctx.drawImage(this.layer!, (-roomX - dx) * dpr, (-roomY - dy) * dpr, this.layer!.width * s, this.layer!.height * s);
    ctx.restore();
    return usable && !sharp;
  }

  dispose() { if (this.layer) this.layer.width = this.layer.height = 0; this.layer = this.known = null; this.keys = []; }

  private paint(input: PlainInput) {
    const { view, w, h, dpr } = input, z = input.cam.zoom;
    const W = w + 2 * MARGIN, H = h + 2 * MARGIN, pw = Math.ceil(W * dpr), ph = Math.ceil(H * dpr);
    this.layer ??= document.createElement('canvas');
    if (this.layer.width !== pw || this.layer.height !== ph) { this.layer.width = pw; this.layer.height = ph; }
    const g = this.layer.getContext('2d', { alpha: false })!;
    if (this.known?.view !== view) this.known = {
      view, rivers: buildRiverNetwork(view), unmet: unmetSeats(view),
      cities: new Map(view.cities.map((c) => [tileIndex(c.pos, view.width, view.height), c])),
    };
    const cam: Camera = { ...this.at };
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.globalAlpha = 1;
    g.fillStyle = ground.unexplored;
    g.fillRect(0, 0, pw, ph);
    const x0 = cam.x - W / 2 / z, y0 = cam.y - H / 2 / z;
    const tiles = tilesInRect(x0, y0, x0 + W / z, y0 + H / z, view.width, view.height).filter((i) => view.tiles[i]!.explored && view.tiles[i]!.terrain);
    const world = () => g.setTransform(dpr * z, 0, 0, dpr * z, -x0 * z * dpr, -y0 * z * dpr);
    world();
    g.lineJoin = 'round';
    this.land(g, input, tiles, 1 / z);
    input.occupied(g, 1 / z);
    if (input.under) { g.save(); input.under.draw(g, cam, W, H); g.restore(); world(); }
    this.roads(g, view, tiles, 1 / z);
    this.works(g, input, tiles, 1 / z);
  }

  /**
   * One fill and one picture a hex. A graphics card draws many small plain shapes quickly; one shape of a thousand hexes, or a
   * clip of that kind, took it a quarter of a second.
   */
  private land(g: G, { view, hold, quiet, dpr }: PlainInput, tiles: number[], px: number) {
    const W = view.width, H = view.height, R = HEX_SIZE, far = isFar(R / px), { rivers, unmet, cities } = this.known!;
    const tile = (i: number) => view.tiles[i]!, water = (i: number) => isWaterTerrain(tile(i).terrain);
    const ownerOf = (i: number) => hold?.owner.has(i) ? hold.owner.get(i)! : tile(i).owner;
    const owners = new Map<number, number[]>(), fills = new Map<string, string>();
    for (const i of tiles) {
      const t = tile(i), owner = ownerOf(i), key = `${t.terrain}|${owner}|${t.visible}`;
      if (owner !== null) { const l = owners.get(owner); if (l) l.push(i); else owners.set(owner, [i]); }
      let fill = fills.get(key);
      if (!fill) {
        fill = landColour(t.terrain!, owner === null ? null : mapBorderColor(owner), owner === view.me, t.visible);
        fills.set(key, fill);
      }
      g.fillStyle = fill;
      g.beginPath(); hexPath(g, centerX(i, W), centerY(i, W), R + 0.35 * px); g.fill();
    }
    const faint = quiet ? 0.45 : 1;
    for (const i of tiles) {
      const t = tile(i), bare = cities.has(i) || t.landmark || t.wonder;
      const kind = !bare && MARKED.has(t.terrain!) ? t.terrain! : 'open';
      if (far && kind === 'open') continue;
      const sp = this.symbol(kind, R / px, dpr, far);
      g.globalAlpha = t.visible ? faint : faint * (1 - fog.alpha);
      g.drawImage(sp.c, centerX(i, W) - sp.ax * px, centerY(i, W) - sp.ay * px, sp.w * px, sp.h * px);
    }
    g.globalAlpha = 1;
    if (rivers) {
      const x0 = Math.min(...tiles.map((i) => centerX(i, W))) - R, x1 = Math.max(...tiles.map((i) => centerX(i, W))) + R;
      g.strokeStyle = T.river; g.lineCap = 'round'; g.lineWidth = Math.max(T.riverWidth * R, 1.4 * px);
      g.beginPath();
      for (const c of rivers.curves) if (c.maxX >= x0 && c.minX <= x1) { g.moveTo(c.p0.x, c.p0.y); g.quadraticCurveTo(c.pc.x, c.pc.y, c.p1.x, c.p1.y); }
      g.stroke();
    }
    const edges = (own: readonly number[], outside: (nb: number) => boolean, inset: number) => borderPath(own, outside, inset, W, H);
    g.lineCap = 'round';
    g.strokeStyle = ground.coast; g.lineWidth = ground.coastPx * px;
    g.stroke(edges(tiles.filter((i) => !water(i)), (nb) => nb >= 0 && tile(nb).explored && water(nb), 0));
    // Each empire's line lies on its own side, so neighbours' lines run side by side.
    for (const [owner, own] of owners) {
      const line = owner === view.me ? Math.max(empire.ownLine * R, empire.ownLinePx * px) : Math.max(empire.line * R, empire.linePx * px), pale = 1.2 * px;
      const outside = (nb: number) => nb < 0 || !tile(nb).explored || ownerOf(nb) !== owner, dashed = unmet.has(owner);
      // An empire not met yet has a dashed line, like its "?".
      if (dashed) { g.lineCap = 'butt'; g.setLineDash([R / 4, R / 4]); g.lineDashOffset = R / 8; }
      else { g.strokeStyle = ground.paper; g.lineWidth = pale; g.stroke(edges(own, outside, line + pale / 2)); }
      g.strokeStyle = mapBorderColor(owner); g.lineWidth = line; g.stroke(edges(own, outside, line / 2));
      if (dashed) { g.lineCap = 'round'; g.setLineDash([]); }
    }
  }

  /** The hex's thin outline with its trees, hills, peak, sand or frost. They stand round the middle, where units and cities go. */
  private symbol(kind: 'open' | Terrain, R: number, dpr: number, far: boolean) {
    return cached(`plain|${kind}|${R.toFixed(2)}|${dpr}`, () => {
      const size = 2 * R + 4, [c, g] = canvas(size, size, dpr), o = size / 2;
      g.translate(o, o);
      if (!far) { g.beginPath(); hexPath(g, 0, 0, R); g.strokeStyle = rgba(ground.grid, ground.gridAlpha); g.lineWidth = ground.gridPx; g.stroke(); }
      g.lineJoin = g.lineCap = 'round';
      if (kind === 'Forest') {
        g.fillStyle = T.tree; g.beginPath();
        for (const [x, y, k] of far ? [[0, 0.1, 1.5]] : [[-0.5, -0.22, 1], [0.48, -0.3, 1], [-0.32, 0.5, 1], [0.44, 0.42, 1]]) {
          const s = 0.17 * R * k!, cx = x! * R, cy = y! * R;
          g.moveTo(cx, cy - 1.5 * s); g.lineTo(cx + s, cy + 0.7 * s); g.lineTo(cx - s, cy + 0.7 * s); g.closePath();
        }
        g.fill();
      } else if (kind === 'Hills') {
        g.strokeStyle = T.hill; g.lineWidth = Math.max(0.06 * R, T.linePx); g.beginPath();
        for (const [x, y, k] of far ? [[0, 0.1, 1.5]] : [[-0.42, -0.28, 1], [0.42, 0.5, 1]]) {
          const s = 0.24 * R * k!, cx = x! * R, cy = y! * R;
          g.moveTo(cx - s, cy); g.quadraticCurveTo(cx, cy - 1.5 * s, cx + s, cy);
        }
        g.stroke();
      } else if (kind === 'Desert') {
        g.fillStyle = T.sand; g.beginPath();
        for (const [x, y] of far ? [[0, 0]] : [[-0.42, -0.36], [0.46, 0.4], [0.3, 0.56]]) { const s = (far ? 0.12 : 0.055) * R; g.moveTo(x! * R + s, y! * R); g.arc(x! * R, y! * R, Math.max(s, 1), 0, Math.PI * 2); }
        g.fill();
      } else if (kind === 'Tundra') {
        g.strokeStyle = T.frost; g.lineWidth = Math.max(0.06 * R, T.linePx); g.beginPath();
        for (const [x, y] of far ? [[0, 0]] : [[-0.42, -0.36], [0.42, 0.46]]) { g.moveTo((x! - 0.2) * R, y! * R); g.lineTo((x! + 0.2) * R, y! * R); }
        g.stroke();
      } else if (kind === 'Mountains') {
        const half = 0.62 * R, top = -0.52 * R, high = 0.94 * R, d = 0.36;
        g.fillStyle = T.peak; g.beginPath(); g.moveTo(0, top); g.lineTo(half, top + high); g.lineTo(-half, top + high); g.closePath(); g.fill();
        g.fillStyle = T.snow; g.beginPath(); g.moveTo(0, top); g.lineTo(half * d, top + high * d); g.lineTo(0, top + high * d * 0.7); g.lineTo(-half * d, top + high * d); g.closePath(); g.fill();
      }
      return { c, ax: o, ay: o, w: size, h: size };
    });
  }

  private roads(g: G, view: PlayerView, tiles: number[], px: number) {
    const seen = new Path2D(), remembered = new Path2D();
    let any = false;
    for (const i of tiles) {
      const t = view.tiles[i]!, mask = t.road ?? 0;
      if (!mask) continue;
      const p = t.visible ? seen : remembered, x = centerX(i, view.width), y = centerY(i, view.width);
      // The rules' directions (hex.ts) run E, NE, NW, W, SW, SE; the grid's edges run the other way round.
      for (let d = 0; d < 6; d++) if (mask & (1 << d)) {
        const e = (6 - d) % 6, a = CORNERS[e]!, b = CORNERS[(e + 1) % 6]!;
        p.moveTo(x, y); p.lineTo(x + (a[0] + b[0]) / 2 * HEX_SIZE, y + (a[1] + b[1]) / 2 * HEX_SIZE);
        any = true;
      }
    }
    if (!any) return;
    g.save();
    const wide = Math.max(road.width * HEX_SIZE, road.widthPx * px);
    g.lineCap = 'round';
    for (const [p, alpha] of [[remembered, 0.55], [seen, 1]] as const) {
      g.globalAlpha = alpha;
      g.strokeStyle = road.edge; g.lineWidth = wide + 2 * px; g.stroke(p);
      g.strokeStyle = road.ink; g.lineWidth = wide; g.stroke(p);
    }
    g.restore();
  }

  /** Cities, wonders, improvements, camps and ruins, each as one symbol. */
  private works(g: G, { view, hold, dpr, yields }: PlainInput, tiles: number[], px: number) {
    const W = view.width, R = HEX_SIZE, far = isFar(R / px), { cities } = this.known!;
    const badge = (i: number, icon: string, o: { rim?: string; dashed?: boolean; harm?: boolean; big?: boolean; small?: boolean; dx?: number; dy?: number } = {}) => {
      const t = view.tiles[i]!, r = Math.max((o.small ? M.small : M.radius) * R * (o.big ? 1.45 : 1), M.radiusPx * px), x = centerX(i, W) + (o.dx ?? 0) * R, y = centerY(i, W) + (o.dy ?? 0) * R;
      g.save();
      g.globalAlpha = t.visible ? 1 : 0.7;
      g.beginPath(); g.arc(x, y, r, 0, Math.PI * 2);
      g.fillStyle = M.disc; g.fill();
      g.strokeStyle = o.rim ?? rgba(M.ink, 0.55); g.lineWidth = (o.rim ? 2 : 1) * px;
      if (o.dashed) g.setLineDash([3 * px, 2 * px]);
      g.stroke(); g.setLineDash([]);
      this.icon(g, icon, M.ink, x, y, r * 1.45, px, dpr);
      if (o.harm) { const s = r * 0.7; g.strokeStyle = M.harm; g.lineWidth = 2 * px; g.lineCap = 'round'; g.beginPath(); g.moveTo(x - s, y - s); g.lineTo(x + s, y + s); g.moveTo(x + s, y - s); g.lineTo(x - s, y + s); g.stroke(); }
      g.restore();
    };
    const building = sitesOf(view), rising = new Set(building.filter((s) => s.walls).map((s) => s.tile));
    const sites = new Map(building.filter((s) => !s.walls).map((s) => [s.tile, s])), tombs = new Map(tombPieces(view).map((t) => [t.tile, t]));
    const landmarks = new Map(landmarksOf(view).map((l) => [l.tile, l]));
    const camps = new Set((view.barbarian_camps ?? []).map((c) => tileIndex(c.pos, W, view.height)));
    const held = new Map<number, number>();
    for (const u of view.units) { const i = tileIndex(u.pos, W, view.height); held.set(i, (held.get(i) ?? 0) + 1); }
    for (const i of tiles) {
      const t = view.tiles[i]!, c = cities.get(i);
      // Zoomed out, a city is the seal that goes with its name (render.ts).
      if (c) { if (!far) this.city(g, view, c, hold?.cityOwner.get(c.id) ?? c.owner, centerX(i, W), centerY(i, W), px, dpr, rising.has(i)); continue; }
      const l = landmarks.get(i), s = sites.get(i), tomb = tombs.get(i);
      if (l) badge(i, buildingIconName(l.building), { rim: M.gilt, big: true });
      else if (s) badge(i, buildingIconName(s.building), { rim: M.gilt, big: true, dashed: true });
      else if (tomb) badge(i, 'goal-royal-tomb', { rim: M.gilt, big: true, dashed: tomb.k < 1 });
      else if (camps.has(i)) badge(i, 'ui-camp', { rim: M.harm, big: true });
      else if (t.ruin) badge(i, 'ruin', { rim: M.gilt });
      if (t.improvement && !far && !l && !camps.has(i) && !t.ruin) {
        // Clear of a unit, of two side by side, of the yields along the hex's foot, and of a wonder or tomb rising on the same land.
        const at = held.get(i)! > 1 ? { small: true, dy: 0.7 } : held.has(i) || s || tomb ? { small: true, dx: 0.6, dy: 0.42 } : yields ? { small: true, dx: 0.55, dy: -0.3 } : { dy: 0.42 };
        badge(i, `improvement-${t.improvement.kind.toLowerCase()}`, { ...at, harm: !!t.improvement.pillaged, rim: t.improvement.upgraded ? M.gilt : undefined });
      }
      if (t.wonder) this.wonder(g, centerX(i, W), centerY(i, W), px, t.visible);
    }
  }

  /** A natural wonder: a gilt peak that fills its hex. */
  private wonder(g: G, x: number, y: number, px: number, seen: boolean) {
    const R = HEX_SIZE;
    g.save();
    g.globalAlpha = seen ? 1 : 0.65;
    g.beginPath(); hexPath(g, x, y, R * 0.84);
    g.fillStyle = rgba(M.gilt, 0.22); g.fill();
    g.strokeStyle = M.gilt; g.lineWidth = 2.2 * px; g.stroke();
    g.beginPath(); g.moveTo(x - 0.5 * R, y + 0.3 * R); g.lineTo(x - 0.12 * R, y - 0.42 * R); g.lineTo(x + 0.12 * R, y); g.lineTo(x + 0.24 * R, y - 0.18 * R); g.lineTo(x + 0.5 * R, y + 0.3 * R); g.closePath();
    g.fillStyle = M.gilt; g.fill();
    g.restore();
  }

  private city(g: G, view: PlayerView, c: PlayerView['cities'][number], owner: number, x: number, y: number, px: number, dpr: number, rising: boolean) {
    const R = HEX_SIZE, tier = wallTierOf(c), { r, wall } = cityShape(c.population, tier, px), color = mapPlayerColor(owner);
    g.save();
    g.globalAlpha = c.visible || c.owner === view.me ? 1 : 0.8;
    drawWallsRing(g, x, y, r, wall, px, tier, rising);
    g.beginPath(); g.arc(x, y, r, 0, Math.PI * 2);
    g.fillStyle = color; g.fill();
    g.strokeStyle = C.edge; g.lineWidth = Math.max(0.06 * R, 1.5 * px); g.stroke();
    g.beginPath(); g.arc(x, y, r + g.lineWidth / 2, 0, Math.PI * 2);
    g.strokeStyle = rgba(C.ink, 0.6); g.lineWidth = px; g.stroke();
    if (c.visible) drawPopulation(g, c.population, x, y, r, symbolInk(color)); else this.icon(g, 'city', symbolInk(color), x, y, r * 1.25, px, dpr);
    g.restore();
  }

  /** An icon `size` world px wide, drawn on whole pixels of the screen. */
  private icon(g: G, name: string, color: string, x: number, y: number, size: number, px: number, dpr: number) {
    const n = Math.max(8, Math.round(size / px * dpr)), ic = tintedIcon(name, color, n);
    if (ic) g.drawImage(ic, x - size / 2, y - size / 2, size, size);
  }
}

/** What a neighbour's yields and medallions keep clear of: the city's disc, in CSS px. */
export function plainTownCovers(view: PlayerView, toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number) {
  if (isFar(hexPx)) return [];
  return view.cities.filter((c) => view.tiles[tileIndex(c.pos, view.width, view.height)]?.explored).map((c) => {
    const tile = tileIndex(c.pos, view.width, view.height), p = toScreen({ x: centerX(tile, view.width), y: centerY(tile, view.width) }), r = hexPx * 0.75;
    return { x: p.x - r, y: p.y - r, w: 2 * r, h: 2 * r, tile };
  });
}

/** The Walls' thickness round a city's disc on a map seen from far off, in px. */
export const FAR_WALL = C.farWallPx;
/** Where the Walls stand round a disc of radius `r`. `px`: one px of the screen. */
export const wallsRing = (r: number, wall: number, px: number) => (r + wall / 2 + 1.5 * px) * 1.08;

/** Walls round a city's disc: a ring of stone with its towers. Walls being built are the ring they will stand on, dashed, or a second one outside those that stand. */
export function drawWallsRing(g: G, x: number, y: number, r: number, wall: number, px: number, tier: number, rising: boolean) {
  const ring = wallsRing(r, wall, px);
  g.save();
  g.strokeStyle = g.fillStyle = C.walls;
  if (tier) {
    g.lineWidth = wall;
    g.beginPath(); hexPath(g, x, y, ring); g.stroke();
    for (const [a, b] of CORNERS) { g.beginPath(); g.arc(x + a * ring, y + b * ring, wall * 0.95, 0, Math.PI * 2); g.fill(); }
  }
  if (rising) {
    g.lineWidth = Math.max(wall * 0.7, 1.5 * px); g.setLineDash([2.7 * wall, 2 * wall]);
    g.beginPath(); hexPath(g, x, y, tier ? ring + wall / 2 + 2.5 * g.lineWidth : ring); g.stroke(); g.setLineDash([]);
  }
  g.restore();
}

/** A city's population in the middle of its disc of radius `r`. */
export function drawPopulation(g: G, population: number, x: number, y: number, r: number, ink: string, size = r * C.number) {
  g.fillStyle = ink;
  g.font = `700 ${size.toFixed(1)}px ${FONTS.atlas.sans}`;
  g.textAlign = 'center'; g.textBaseline = 'middle';
  g.fillText(String(population), x, y + size * 0.05);
}

/** A city's disc, its Walls' thickness and the ring they stand on, in world px. */
export function cityShape(population: number, tier: number, px: number) {
  const r = (C.small + (C.radius - C.small) * Math.min(1, population / 12)) * HEX_SIZE, wall = Math.max((0.06 + 0.012 * tier) * HEX_SIZE, 1.5 * px);
  return { r, wall, ring: wallsRing(r, wall, px) };
}

/**
 * A unit: its own icon on a counter in its empire's colour. A soldier's counter is square, a civilian's round. An empire not met yet
 * has a dashed edge, like its border, so its grey is never taken for Germany's.
 */
export function drawCounter(ctx: G, kind: UnitKind, military: boolean, owner: number, x: number, y: number, half: number, dpr: number, faction?: Faction, unmet = false) {
  const barbarian = owner === BARBARIAN, icon = unitIconName(kind, faction), color = barbarian ? '#2b2419' : mapPlayerColor(owner), q = Math.round(half * 2) / 2;
  const sp = cached(`counter|${icon}|${color}|${military}|${unmet}|${q}|${dpr}`, () => {
    const hw = q * U.wide, hh = q * U.high, pad = 3, [c, g] = canvas(2 * (hw + pad), 2 * (hh + pad), dpr), round = !military;
    g.translate(hw + pad, hh + pad);
    const shape = (inset: number) => {
      g.beginPath();
      if (round) g.arc(0, 0, hh + 0.5 - inset, 0, Math.PI * 2);
      else g.roundRect(-hw + inset, -hh + inset, 2 * (hw - inset), 2 * (hh - inset), Math.max(1, q * U.corner - inset));
    };
    shape(-1); g.fillStyle = U.ink; g.fill();
    shape(0); g.fillStyle = barbarian ? M.harm : U.edge; g.fill();
    shape(1.5); g.fillStyle = color; g.fill();
    if (unmet) { shape(0.75); g.strokeStyle = U.ink; g.lineWidth = 1.5; g.setLineDash([3, 3]); g.stroke(); g.setLineDash([]); }
    const size = q * U.symbol * (round ? 0.86 : 1), ic = tintedIcon(icon, symbolInk(color), Math.round(size * dpr));
    if (ic) g.drawImage(ic, -size / 2, -size / 2, size, size);
    return { c, ax: hw + pad, ay: hh + pad, w: 2 * (hw + pad), h: 2 * (hh + pad) };
  });
  ctx.drawImage(sp.c, Math.round((x - sp.ax) * dpr) / dpr, Math.round((y - sp.ay) * dpr) / dpr, sp.w, sp.h);
}

/** A unit at sea rides in a hull under its counter. */
export function drawHull(ctx: G, x: number, y: number, half: number) {
  const top = y + half * 0.72, w = half * 1.5;
  ctx.beginPath(); ctx.moveTo(x - w, top); ctx.lineTo(x + w, top); ctx.quadraticCurveTo(x + w * 0.8, top + half * 0.75, x + w * 0.45, top + half * 0.75);
  ctx.lineTo(x - w * 0.45, top + half * 0.75); ctx.quadraticCurveTo(x - w * 0.8, top + half * 0.75, x - w, top); ctx.closePath();
  ctx.fillStyle = road.ink; ctx.fill(); ctx.strokeStyle = U.edge; ctx.lineWidth = 1.2; ctx.stroke();
}
