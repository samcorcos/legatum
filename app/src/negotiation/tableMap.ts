// Where the negotiating table's labels stand on the live map. Pure: screen boxes in, places out.
import { distance, hexToPixel } from '../hex';
import { HEX_SIZE } from '../map/grid';
import type { Point } from '../map/view';
import type { CityId, CityView, PlayerView, TeamId } from '../types';
import { unmetTeam } from '../empires';

export interface Box { x: number; y: number; w: number; h: number }
export interface LabelSize { w: number; h: number }
export interface Label { id: CityId; at: Point; full: LabelSize; crest: LabelSize }
export interface Placed { x: number; y: number; folded: boolean }

const GAP = 4;
const meets = (a: Box, b: Box, gap = GAP) => a.x < b.x + b.w + gap && b.x < a.x + a.w + gap && a.y < b.y + b.h + gap && b.y < a.y + a.h + gap;
const within = (a: Box, room: Box) => a.x >= room.x && a.y >= room.y && a.x + a.w <= room.x + room.w && a.y + a.h <= room.y + room.h;

/** Every label gets its crest beside its town first; then each opens to its full name where that covers nothing else. A
 * town with no clear place is left out: the tray lists every city. Places are label centres. */
export function placeLabels(labels: readonly Label[], room: Box, blocks: readonly Box[], hexPx: number): Map<CityId, Placed> {
  const boxes = new Map<CityId, Box>();
  const towns = labels.map((l) => ({ id: l.id, x: l.at.x - 9, y: l.at.y - 9, w: 18, h: 18 }));
  const spots = ({ at }: Label, { w, h }: LabelSize): Box[] => {
    const up = hexPx * 0.62 + h / 2, side = hexPx * 0.8 + w / 2;
    return [[0, -up], [0, up], [side, 0], [-side, 0], [side * 0.7, -up], [-side * 0.7, -up]].map(([dx, dy]) => ({ x: at.x + dx! - w / 2, y: at.y + dy! - h / 2, w, h }));
  };
  const clear = (id: CityId, box: Box) => within(box, room) && !blocks.some((b) => meets(box, b))
    && !towns.some((t) => t.id !== id && meets(box, t, 0)) && ![...boxes].some(([other, b]) => other !== id && meets(box, b));
  const placed = new Map<CityId, Placed>();
  for (const folded of [true, false]) for (const l of labels) {
    if (!folded && !boxes.has(l.id)) continue;
    const size = folded ? l.crest : l.full;
    const box = spots(l, size).find((b) => clear(l.id, b));
    if (!box) continue;
    boxes.set(l.id, box);
    placed.set(l.id, { x: box.x + size.w / 2, y: box.y + size.h / 2, folded });
  }
  return placed;
}

export interface Arrow { team: TeamId; x: number; y: number; /** Degrees: where it points. */ turn: number }
/** A neighbour who could join stands at the edge of the clear map, on the side its nearest city is, pointing in. */
export function placeArrows(from: readonly { team: TeamId; at: Point }[], room: Box, taken: readonly Box[], size = 46): Arrow[] {
  const half = size / 2 + 4, cx = room.x + room.w / 2, cy = room.y + room.h / 2, boxes = [...taken], out: Arrow[] = [];
  for (const { team, at } of from) {
    const dx = at.x - cx, dy = at.y - cy;
    if (!Number.isFinite(dx + dy) || Math.hypot(dx, dy) < 1) continue;
    const reach = Math.min((room.w / 2 - half) / Math.max(0.001, Math.abs(dx)), (room.h / 2 - half) / Math.max(0.001, Math.abs(dy)));
    const x = cx + dx * reach, y = cy + dy * reach, onSide = Math.abs(Math.abs(dx * reach) - (room.w / 2 - half)) < 1;
    for (const slide of [0, 40, -40, 80, -80, 120, -120]) {
      const p = onSide ? { x, y: y + slide } : { x: x + slide, y };
      const box = { x: p.x - half, y: p.y - half, w: 2 * half, h: 2 * half };
      if (!within(box, room) || boxes.some((b) => meets(box, b))) continue;
      boxes.push(box);
      out.push({ team, ...p, turn: Math.atan2(cy - p.y, cx - p.x) * 180 / Math.PI });
      break;
    }
  }
  return out;
}

export const cityPoint = (c: Pick<CityView, 'pos'>): Point => hexToPixel(c.pos, HEX_SIZE);
/** The points a frame must hold for these cities to stand clear in it, their ring of land included. */
export const framePoints = (cities: readonly CityView[]): Point[] => cities.flatMap((c) => {
  const p = cityPoint(c), r = HEX_SIZE * 1.3;
  return [{ x: p.x - r, y: p.y - r }, { x: p.x + r, y: p.y + r }];
});

const citiesOf = (view: PlayerView, team: TeamId) => view.cities.filter((c) => view.players.find((p) => p.id === c.owner)?.team === team);
/** The cities you know where two empires' lands come closest: what the map shows when no city is on the table. */
export function meetingCities(view: PlayerView, team: TeamId, from: TeamId = view.team): CityView[] {
  if (unmetTeam(view, team) || unmetTeam(view, from)) return [];
  const pairs = citiesOf(view, from).flatMap((a) => citiesOf(view, team).map((b) => ({ a, b, d: distance(a.pos, b.pos) })));
  const best = pairs.sort((x, y) => x.d - y.d || x.a.id - y.a.id || x.b.id - y.b.id)[0];
  return best ? [best.a, best.b] : [];
}
/** `team`'s city you know nearest to a place. */
export function nearestCity(view: PlayerView, team: TeamId, to: CityView): CityView | undefined {
  if (unmetTeam(view, team)) return undefined;
  return citiesOf(view, team).sort((a, b) => distance(a.pos, to.pos) - distance(b.pos, to.pos) || a.id - b.id)[0];
}
