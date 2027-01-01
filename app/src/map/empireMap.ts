// What the Empire map shows over its land (`empire.ts`): each unit's own standard, each city as a disc with its population, and
// the names. It starts from where the 3D map shows the same things, so that nothing is ever there twice or gone in between: the
// standard comes down to the ground as the piece under it shrinks, and the number and name come off the city's sign.
import { hexToPixel, pixelToHex, tileIndex } from '../hex';
import { wallTierOf } from '../data';
import { empireNameOf, knownPlayers } from '../empires';
import { tintedIcon } from '../icons';
import type { CityView, Faction, Hex, PlayerView, UnitView } from '../types';
import { at as stageAt, STAGES, stage } from './empireStages';
import { centerX, centerY, CORNERS, HEX_SIZE, neighborIndex } from './grid';
import { turned } from './empire';
import { drawBadgePulse, factionsOnMap, MARK_ICON, reachOf, type draw, type RenderInput } from './render';
import { selectionBreath } from './selectionMark';
import { drawSiegeSealRing } from './siegeMark';
import LOOK from './mapLook.json' with { type: 'json' };
import { sitesOf } from './constructionSites';
import { borderPath, drawPopulation, drawWallsRing, FAR_WALL, wallsRing } from './plainMap';
import { countRect, coveredBy, drawCount, gather, type Stand } from './unitGroups';
import { drawSprite, FONTS, nameSprite } from './sprites';
import { ATLAS, mapBorderColor, mapPlayerColor } from './style';
import { badgeRadius, badgeRect, drawPieceBadge, leftMark, pieceRank, pieceShape, pieceSpot } from './tableMarks';
import { fightsIn } from './signFade';
import { attackableEnemies } from './unitEra';
import { symbolInk } from './unitStandard';
import { worldToScreen, type Point } from './view';

type Drawn = ReturnType<typeof draw>;
/** Where each city's sign last stood to its town, in px: the signs go before their numbers are down. */
const signsAt = new Map<number, { x: number; y: number; w: number; h: number }>();
/** The ink at the edge of an empire's land, in px. */
const INK_PX = 1;
/** Half the way between two standards on one hex, and how far past the edge of a city's disc the first of them stands, in px. */
const APART = 8, BESIDE = 4;
const T = ATLAS.tone;
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const discRadius = (c: CityView, mine: boolean) => Math.min(13, (mine ? 9.5 : 8.5) + c.population * 0.25);
/** How large a unit's flag is for the share `k` of its way to the Empire map. */
const flagRadius = (hexPx: number, k: number) => Math.round(badgeRadius(hexPx) * mix(1, 0.88, k) * 2) / 2;
/** The cities with Walls being built. */
const wallsRising = (view: PlayerView) => new Set(sitesOf(view).filter((s) => s.walls).map((s) => s.city));
/** How far a city's mark goes from its middle, its Walls included. */
const reach = (c: CityView, mine: boolean, rising: boolean) => { const r = discRadius(c, mine); return wallTierOf(c) || rising ? wallsRing(r, FAR_WALL, 1) + FAR_WALL : r; };

/** An empire's name, in one line or two, around its place. */
interface Named { lines: string[]; owner: number; x: number; y: number; px: number }
/** From one line of it to the next, in its height. */
const LINE = 1.1;
/** The width of a letter of an empire's name with the space after it, in its height. */
const WIDE = 0.74;
/** That space: wide in a large name, and closer in a small one, which must fit a small land. */
const gap = (px: number) => px > 14 ? 0.24 : 0.1;
/** Units of an empire that stand close together at the end share one standard: it stands at `x`, `y` px from the middle of the hex of `lead`, and counts them. */
interface Group { lead: UnitView; x: number; y: number; ids: number[] }
/** Where a unit's standard would be by itself: `dx`, `dy` px from the middle of its hex. */
interface Spread extends Stand { u: UnitView; dx: number; dy: number }
interface Plan { factions: ReadonlyMap<number, Faction>; spread: Spread[]; groups: { key: string; of: Map<number, Group> } | null; towns: Map<string, number>; named: Map<number, Point>; empires: Named[] }
const plans = new WeakMap<PlayerView, { zoom: number; turn: number; watching: boolean; plan: Plan }>();

/** What does not change while the view moves, so that no name comes or goes under way: which cities have room for a name at the zoom `far` and on which side, and where each empire's own name lies on a map turned by `turn`. */
function planOf(view: PlayerView, far: number, turn: number, watching: boolean): Plan {
  const known = plans.get(view);
  if (known?.zoom === far && known.turn === turn && known.watching === watching) return known.plan;
  const factions = factionsOnMap(view), key = (h: Hex) => `${h.q},${h.r}`, rising = wallsRising(view), round = (c: CityView) => reach(c, c.owner === view.me, rising.has(c.id)), towns = new Map(view.cities.map((c) => [key(c.pos), round(c)]));
  const at = new Map<string, UnitView[]>();
  for (const u of view.units) { const k = key(u.pos); const list = at.get(k); if (list) list.push(u); else at.set(k, [u]); }
  // The same places as at the zoom `far`, looking straight down.
  const taken: { x: number; y: number; w: number; h: number }[] = [], place = (h: Hex) => { const p = turned(hexToPixel(h, HEX_SIZE), turn); return { x: p.x * far, y: p.y * far }; };
  for (const c of view.cities) { const p = place(c.pos), r = round(c); taken.push({ x: p.x - r, y: p.y - r, w: 2 * r, h: 2 * r }); }
  const spread: Spread[] = [];
  for (const [hex, list] of at) {
    const town = towns.get(hex);
    list.sort((a, b) => Number(b.military) - Number(a.military) || a.id - b.id).forEach((u, i) => {
      const dx = town !== undefined ? town + BESIDE + i * 2 * APART : list.length > 1 ? (2 * i - list.length + 1) * APART : 0, dy = town !== undefined ? 5 : 0, p = place(u.pos);
      // A garrison stays with its city, and a Settler or worker is not one of the soldiers round it.
      spread.push({ id: u.id, u, x: p.x + dx, y: p.y + dy, dx, dy, kind: `${u.owner} ${u.military} ${town !== undefined ? hex : ''}` });
    });
  }
  // The empires' names keep clear of every group as it stands at rest, so that none moves when a unit is selected.
  const all = gather(spread), led = [...all.keys()], r = flagRadius(HEX_SIZE * far, 1);
  // So do the cities' names, where they can: under the city, over it, beside it, or under or over it and to one side.
  const flags = [...all].flatMap(([s, of]) => [badgeRect(s, r, s.u, factions.get(s.u.owner), false, !!leftMark(view, s.u)), ...of.length > 1 ? [countRect(of.length, s.x + r - 1, s.y - r - 3)] : []]);
  const named: Plan['named'] = new Map();
  for (const c of [...view.cities].sort((a, b) => Number(b.owner === view.me) - Number(a.owner === view.me) || b.population - a.population)) {
    const p = place(c.pos), { w } = nameSprite('atlas', c.name, 1), down = round(c) + 6, side = round(c) + w / 2 + 0.5, aside = w / 2 - round(c);
    const box = (at: Point) => ({ x: p.x + at.x - w / 2, y: p.y + at.y - 5.5, w, h: 11 });
    const open = [{ x: 0, y: down }, { x: 0, y: -down }, { x: side, y: 0 }, { x: -side, y: 0 }, ...[down, -down].flatMap((y) => [{ x: aside, y }, { x: -aside, y }])].filter((at) => !coveredBy(box(at), taken));
    const covered = open.map((at) => coveredBy(box(at), flags)), at = open[covered.indexOf(Math.min(...covered))];
    if (!at) continue;
    taken.push(box(at));
    named.set(c.id, at);
  }
  // Each empire's name lies over the largest piece of its land.
  const owners = view.tiles.map((t) => t.explored && t.owner != null ? t.owner : -1), seen = new Uint8Array(owners.length), best = new Map<number, number[]>();
  owners.forEach((owner, i) => {
    if (owner < 0 || seen[i]) return;
    const land = [i];
    seen[i] = 1;
    for (let k = 0; k < land.length; k++) for (let e = 0; e < 6; e++) {
      const n = neighborIndex(land[k]!, e, view.width, view.height);
      if (n >= 0 && !seen[n] && owners[n] === owner) { seen[n] = 1; land.push(n); }
    }
    if (land.length > (best.get(owner)?.length ?? 0)) best.set(owner, land);
  });
  // From the left to the right edge of everything each of them owns, on the turned map.
  const widths = new Map<number, { from: number; to: number }>();
  owners.forEach((owner, i) => {
    if (owner < 0) return;
    const x = turned({ x: centerX(i, view.width), y: centerY(i, view.width) }, turn).x * far, at = widths.get(owner);
    if (at) { at.from = Math.min(at.from, x); at.to = Math.max(at.to, x); } else widths.set(owner, { from: x, to: x });
  });
  const empires: Named[] = [], met = knownPlayers(view), marks = led, wide = HEX_SIZE * Math.sqrt(3) * far;
  for (const [owner, land] of best) {
    const p = view.players.find((x) => x.id === owner);
    if (!p || !factions.has(owner) || p.unmet || land.length < 5) continue;
    const text = (owner === view.me && !watching ? 'You' : empireNameOf([p], met)).toUpperCase();
    const spots = land.map((i) => { const p = turned({ x: centerX(i, view.width), y: centerY(i, view.width) }, turn); return { x: p.x * far, y: p.y * far }; });
    const mid = { x: spots.reduce((sum, s) => sum + s.x, 0) / spots.length, y: spots.reduce((sum, s) => sum + s.y, 0) / spots.length };
    const own = (x: number, y: number) => { const p = turned({ x: x / far, y: y / far }, -turn), i = tileIndex(pixelToHex(p.x, p.y, HEX_SIZE), view.width, view.height); return i >= 0 && owners[i] === owner; };
    // The places to try, the nearest to the middle of its land first: of those that fit, the first is the one.
    const tries = spots.flatMap((s) => [-0.75, -0.5, -0.25, 0, 0.25, 0.5, 0.75].flatMap((dy) => [0, wide / 2].map((dx) => {
      const y = s.y + dy * HEX_SIZE * far, x = s.x + dx;
      return { x, y, cost: Math.hypot(x - mid.x, y - mid.y) };
    }))).sort((a, b) => a.cost - b.cost);
    // No name is wider than all its land.
    const widest = widths.get(owner)!, room = widest.to - widest.from + 2 * HEX_SIZE * far;
    // As large as fits on its own land, clear of the cities, their names and the units. Where nothing does it is left out: the card of a hex and the side panel name it too.
    let found: Point | undefined;
    // The seat that tells two empires of one people apart may go under the name.
    for (const px of [30, 26, 23, 20, 17, 15, 13, 11, 10, 9]) for (const lines of new Set([text, text.replace(' · ', '\n')])) {
      if (found) break;
      const rows = lines.split('\n'), w = Math.max(...rows.map((l) => l.length)) * px * (WIDE + gap(px)), high = px * (0.8 + LINE * (rows.length - 1)), steps = Math.ceil(w / (wide * 0.5));
      if (w > room) continue;
      const onLand = (x: number, y: number, i: number) => rows.every((_, n) => own(x - w / 2 + w * i / steps, y + px * LINE * (n - (rows.length - 1) / 2)));
      found = tries.find(({ x, y }) => {
        // Its ends leave the land first.
        if (!onLand(x, y, 0) || !onLand(x, y, steps)) return false;
        for (let i = 1; i < steps; i++) if (!onLand(x, y, i)) return false;
        const box = { x: x - w / 2 - 3, y: y - high / 2 - 2, w: w + 6, h: high + 4 };
        return !taken.some((t) => t.x < box.x + box.w && t.x + t.w > box.x && t.y < box.y + box.h && t.y + t.h > box.y)
          && !marks.some((m) => Math.abs(m.x - x) < w / 2 + 10 && Math.abs(m.y - y) < high / 2 + 12);
      });
      if (found) empires.push({ lines: rows, owner, ...turned({ x: found.x / far, y: found.y / far }, -turn), px });
    }
  }
  const plan: Plan = { factions, spread, groups: null, towns, named, empires };
  plans.set(view, { zoom: far, turn, watching, plan });
  return plan;
}

/** The groups without the units that stand `alone`, which keep their own places. A unit that leaves its group takes only itself out of it and its number. */
function groupsOf(plan: Plan, alone: (u: UnitView) => boolean): Map<number, Group> {
  const by = plan.spread.filter((s) => alone(s.u)), key = by.map((s) => s.id).join();
  if (plan.groups?.key === key) return plan.groups.of;
  const of = new Map<number, Group>();
  for (const s of by) of.set(s.id, { lead: s.u, x: s.dx, y: s.dy, ids: [s.id] });
  for (const [most, all] of gather(plan.spread.filter((s) => !of.has(s.id)))) {
    const g: Group = { lead: most.u, x: most.dx, y: most.dy, ids: all.map((o) => o.id) };
    for (const o of all) of.set(o.id, g);
  }
  plan.groups = { key, of };
  return of;
}

/** Works that out ahead of the zoom, so that its first frame does not wait for it. */
export const planAhead = (view: PlayerView, far: number, turn: number, watching: boolean) => { planOf(view, far, turn, watching); };
/** The heading of the last frame. While the map turns, the names and groups stay as they were, and fall into place once it stops. */
let heading = 0, waits = false;
/** Whether they still have to, so that one more frame is needed. */
export const planWaits = () => waits;

/** An empire's name in wide capitals across its land, as an atlas sets a country's. It grows with the land. */
function drawEmpireName(ctx: CanvasRenderingContext2D, name: Named, p: Point, grown: number, alpha: number) {
  const px = name.px * grown;
  ctx.save();
  ctx.font = `600 ${px.toFixed(2)}px ${FONTS.atlas.display}`;
  ctx.letterSpacing = `${(px * gap(name.px)).toFixed(2)}px`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.lineJoin = 'round';
  ctx.globalAlpha = alpha * 0.4;
  ctx.strokeStyle = T.light; ctx.lineWidth = 3;
  const write = (how: 'strokeText' | 'fillText') => name.lines.forEach((l, i) => ctx[how](l, p.x + px * gap(name.px) / 2, p.y + px * LINE * (i - (name.lines.length - 1) / 2)));
  write('strokeText');
  ctx.globalAlpha = alpha * 0.72;
  ctx.fillStyle = `color-mix(in srgb, ${mapBorderColor(name.owner)} 50%, ${T.ink})`;
  write('fillText');
  ctx.restore();
}

/** Your own border, a little wider than the others' (`mapLook.json`). The land's own line stays under it, and this one grows out of that once the map lies flat and is seen from straight above. */
function drawOwnBorder(ctx: CanvasRenderingContext2D, { view, moments, cam }: RenderInput, on: (p: Point) => Point, grown: number) {
  if (!grown) return;
  const held = moments?.hold.owner, W = view.width, H = view.height, mine = (i: number) => i >= 0 && view.tiles[i]!.explored && (held?.has(i) ? held.get(i) : view.tiles[i]!.owner) === view.me;
  const own = view.tiles.flatMap((_, i) => mine(i) ? [i] : []), wide = LOOK.empire.ownLinePx * grown, o = on({ x: 0, y: 0 }), x = on({ x: 1, y: 0 }), y = on({ x: 0, y: 1 });
  ctx.save();
  ctx.transform(x.x - o.x, x.y - o.y, y.x - o.x, y.y - o.y, o.x, o.y);
  ctx.lineCap = ctx.lineJoin = 'round';
  ctx.strokeStyle = mapBorderColor(view.me);
  ctx.lineWidth = wide / cam.zoom;
  // Inside the ink at the land's edge.
  ctx.stroke(borderPath(own, (nb) => !mine(nb), (INK_PX + wide / 2) / cam.zoom, W, H));
  ctx.restore();
}

/** Draws it all for the share `e` and returns where each unit can be clicked. `signs`: the cities' signs as this frame drew them. */
export function drawEmpire(ctx: CanvasRenderingContext2D, inp: RenderInput, e: number, far: number, signs: Drawn['bannerHits']): Drawn['unitHits'] {
  const { view, cam, width: w, height: h, dpr } = inp, zoom = cam.zoom, hexPx = HEX_SIZE * zoom;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  if (e <= 0) return [];
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const { turn } = cam.table!, known = plans.get(view);
  waits = !!known && turn !== heading && known.turn !== turn;
  heading = turn;
  const plan = waits ? known!.plan : planOf(view, far, turn, !!inp.watching), { factions } = plan;
  const on = (p: Point) => worldToScreen(cam, w, h, p.x, p.y);
  const spot = (hex: Hex) => on(hexToPixel(hex, HEX_SIZE));
  const off = (p: Point, room: number) => p.x < -room || p.x > w + room || p.y < -room || p.y > h + room;

  drawOwnBorder(ctx, inp, on, stage(e, STAGES.rise[1], STAGES.names[1]));

  const names = stageAt(e, 'names');
  if (names > 0) for (const name of plan.empires) { const p = on(name); if (!off(p, 200)) drawEmpireName(ctx, name, p, zoom / far, names); }

  if (inp.hover) {
    const shown = stage(e, 0.3, 0.6);
    if (shown && tileIndex(inp.hover, view.width, view.height) >= 0) {
      const c = hexToPixel(inp.hover, HEX_SIZE);
      ctx.beginPath();
      for (const [x, y] of CORNERS) { const q = on({ x: c.x + x * HEX_SIZE, y: c.y + y * HEX_SIZE }); ctx.lineTo(q.x, q.y); }
      ctx.closePath();
      ctx.globalAlpha = shown;
      ctx.strokeStyle = T.light; ctx.lineWidth = 3.5; ctx.stroke();
      ctx.strokeStyle = T.ink; ctx.lineWidth = 1.5; ctx.stroke();
      ctx.globalAlpha = 1;
    }
  }

  // Units: the standard the 3D map hung over the piece comes down to the piece's own place.
  const k = stageAt(e, 'units'), r = flagRadius(hexPx, k), hits: Drawn['unitHits'] = [], edged = inp.edgeUnits;
  const veil = (id: number) => edged?.get(id)?.veil ?? 0;
  const units = [...view.units.filter((u) => !edged?.has(u.id)), ...[...edged?.values() ?? []].filter((x) => x.veil < 1 && x.lit).map((x) => x.unit)];
  const chosen = (u: UnitView) => u.id === inp.selectedUnit;
  const joined = stage(k, 0.55, 1);
  // The same ones as on the 2D map (`draw`).
  const own = view.units.find((u) => u.id === inp.selectedUnit && u.owner === view.me && u.military), targets = new Set(own && !inp.unitPos.size ? attackableEnemies(view, own, () => reachOf(view, own)).map((u) => u.id) : []);
  const groups = groupsOf(plan, (u) => chosen(u) || inp.unitPos.has(u.id) || !!inp.unitShift?.has(u.id) || !!edged?.has(u.id) || targets.has(u.id) || !!inp.doomedUnits?.has(u.id) || u.occupation_lock != null
    || !!inp.fx && fightsIn(inp.fx.plan, u.id) || !!inp.cues?.some((c) => c.unit === u.id));
  const placed = units.flatMap((u) => {
    const solid = inp.modeledUnits?.get(u.id), moving = inp.unitPos.get(u.id), g = moving ? undefined : groups.get(u.id), leads = !g || g.lead.id === u.id;
    if (!leads && k >= 1) return [];
    const mid = on(moving ?? hexToPixel((g?.lead ?? u).pos, HEX_SIZE));
    if (off(mid, 120)) return [];
    const end = { x: mid.x + (g?.x ?? 0), y: mid.y + (g?.y ?? 0) }, count = leads && g ? g.ids.length : 1, alpha = leads ? 1 : 1 - joined;
    if (k >= 1) return [{ u, p: end, count, alpha }];
    const { badge } = pieceSpot(cam, w, h, solid ?? inp.paintedUnits?.get(u.id) ?? moving ?? hexToPixel(u.pos, HEX_SIZE), pieceShape(view, u, factions.get(u.owner), solid?.home, solid?.boarding));
    return [{ u, p: { x: mix(badge.x, end.x, k), y: mix(badge.y, end.y, k) }, count, alpha }];
  });
  placed.sort((a, b) => Number(chosen(a.u)) - Number(chosen(b.u)) || Number(a.u.owner === view.me) - Number(b.u.owner === view.me) || a.p.y - b.p.y);
  const counts: (Point & { count: number; alpha: number })[] = [];
  for (const { u, p, count, alpha } of placed) {
    const faction = factions.get(u.owner), mine = u.owner === view.me, mark = inp.pendingMarks.get(u.id), left = leftMark(view, u), doomed = mine && !!inp.doomedUnits?.has(u.id);
    const order = mark ? { icon: MARK_ICON[mark], alarm: mark === 'invalid' || mark === 'disband' }
      : doomed ? { icon: 'ui-alert', alarm: true }
      : mine && u.standing_order ? { icon: u.standing_order === 'Heal' ? 'mark-heal' : u.standing_order === 'AutoFire' ? 'mark-autofire' : 'mark-sleep', alarm: false }
      : mine && u.goto ? { icon: 'mark-move', alarm: false }
      : mine && u.fortify > 0 ? { icon: 'fortify', alarm: false } : null;
    ctx.save();
    ctx.globalAlpha = (1 - veil(u.id)) * alpha;
    if (chosen(u)) drawBadgePulse(ctx, p, r, pieceRank(u, faction), selectionBreath(inp.pulseTime ?? inp.time, !!inp.reducedMotion), !!left, !!order);
    drawPieceBadge(ctx, u, p, r, dpr, faction, { doomed, order, left });
    if (count > 1 && joined) counts.push({ count, x: p.x + r - 1, y: p.y - r - 3, alpha: ctx.globalAlpha * joined });
    ctx.restore();
    if (alpha === 1 && !edged?.get(u.id)?.gone && !veil(u.id)) hits.push({ id: u.id, hex: u.pos, rect: badgeRect(p, r, u, faction, !!order, !!left) });
  }

  // Cities: the number comes off the sign and goes to the middle of the town, and its square rounds into a disc.
  const down = stageAt(e, 'cities'), here = stage(e, 0, STAGES.marks[0] + 0.03), sign = new Map(signs.map((s) => [s.city.id, s])), rising = wallsRising(view);
  const mineLast = [...view.cities].sort((a, b) => Number(a.owner === view.me) - Number(b.owner === view.me));
  for (const c of mineLast) {
    const mine = c.owner === view.me, end = spot(c.pos);
    if (off(end, 160)) continue;
    const live = down < 1 ? sign.get(c.id)?.parts[0] : undefined, r1 = discRadius(c, mine), counted = c.visible;
    if (live) signsAt.set(c.id, { x: live.x - end.x, y: live.y - end.y, w: live.w, h: live.h });
    const kept = down < 1 ? signsAt.get(c.id) : undefined, s = kept && { ...kept, x: kept.x + end.x, y: kept.y + end.y };
    // On the sign the number stands in a square after the three heads (`atlasBanner`).
    const high = s ? s.h - 2 : 2 * r1, r0 = Math.min(r1, high * 0.345), from = s && counted ? { x: s.x + 21 + r0, y: s.y + s.h / 2 } : end;
    const x = mix(from.x, end.x, down), y = mix(from.y, end.y, down), r = mix(r0, r1, down), corner = mix(1, r, stage(e, 0.08, 0.32));
    const color = mapPlayerColor(c.owner);
    // A sign of a city out of sight has no number, so its disc comes up where it will stay.
    const shown = counted ? here : stage(e, 0.12, 0.4);
    ctx.globalAlpha = shown;
    const level = inp.siege?.get(c.id);
    const walls = shown * stage(down, 0.55, 1);
    if (walls) { ctx.globalAlpha = walls; drawWallsRing(ctx, x, y, r, FAR_WALL, 1, wallTierOf(c), rising.has(c.id)); ctx.globalAlpha = shown; }
    if (level && down > 0.6) { drawSiegeSealRing(ctx, x, y, r, level, inp.pulseTime ?? inp.time, !!inp.reducedMotion); ctx.globalAlpha = shown; }
    ctx.beginPath(); ctx.roundRect(x - r - 1.6, y - r - 1.6, 2 * r + 3.2, 2 * r + 3.2, corner + 1.6);
    ctx.fillStyle = LOOK.city.ink; ctx.fill();
    ctx.beginPath(); ctx.roundRect(x - r - 0.8, y - r - 0.8, 2 * r + 1.6, 2 * r + 1.6, corner + 0.8);
    ctx.fillStyle = LOOK.city.edge; ctx.fill();
    ctx.beginPath(); ctx.roundRect(x - r + 0.8, y - r + 0.8, 2 * r - 1.6, 2 * r - 1.6, Math.max(0, corner - 0.8));
    ctx.fillStyle = color; ctx.fill();
    const size = r1 * 1.25, unknown = counted ? null : tintedIcon('city', symbolInk(color), Math.round(size * dpr));
    if (counted) drawPopulation(ctx, c.population, x, y, r, symbolInk(color), mix(8, r1 * LOOK.city.number, down));
    else if (unknown) ctx.drawImage(unknown, x - size / 2, y - size / 2, size, size);
    const name = nameSprite('atlas', c.name, dpr), place = plan.named.get(c.id), stays = place ? 1 : 1 - stage(e, 0.16, 0.36);
    if (stays > 0) {
      // On the sign it stands after the number and the people's glyph, in the sign's own size.
      const type = high / 1.73, size = mix(s ? type / 11 : 1, 1, down), start = (s ? s.x + 10 + (counted ? 19 + 2 * r0 : 0) + type * 0.95 + 4 : end.x) + (name.w / 2 - 4) * size;
      ctx.save();
      ctx.translate(mix(start, end.x + (place?.x ?? 0), down), mix(s ? s.y + s.h / 2 : end.y, end.y + (place?.y ?? reach(c, mine, rising.has(c.id)) + 6), down));
      ctx.scale(size, size);
      drawSprite(ctx, name, 0, 0, here * stays);
      ctx.restore();
    }
  }
  // Above the cities, so that none covers part of a number.
  for (const { count, x, y, alpha } of counts) { ctx.globalAlpha = alpha; drawCount(ctx, count, x, y); }
  ctx.globalAlpha = 1;
  return hits;
}
