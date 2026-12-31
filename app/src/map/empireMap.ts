// What the Empire map shows over its land (`empire.ts`): each unit's own standard, each city as a disc with its population, and
// the names. It starts from where the 3D map shows the same things, so that nothing is ever there twice or gone in between: the
// standard comes down to the ground as the piece under it shrinks, and the number and name come off the city's sign.
import { hexToPixel, pixelToHex, tileIndex } from '../hex';
import { factionName } from '../data';
import type { CityView, Faction, Hex, PlayerView, UnitView } from '../types';
import { at as stageAt, STAGES, stage } from './empireStages';
import { CORNERS, HEX_SIZE, neighborIndex } from './grid';
import { drawBadgePulse, factionsOnMap, MARK_ICON, type draw, type RenderInput } from './render';
import { selectionBreath } from './selectionMark';
import { drawSiegeSealRing } from './siegeMark';
import { drawSprite, FONTS, nameSprite } from './sprites';
import { ATLAS, mapBorderColor, mapPlayerColor } from './style';
import { badgeRadius, badgeRect, drawPieceBadge, leftMark, pieceRank, pieceShape, pieceSpot } from './tableMarks';
import { symbolInk } from './unitStandard';
import { worldToScreen, type Point } from './view';

type Drawn = ReturnType<typeof draw>;
/** Half the way between two standards on one hex, and how far past the edge of a city's disc the first of them stands, in px. */
const APART = 8, BESIDE = 4;
const T = ATLAS.tone;
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const discRadius = (c: CityView, mine: boolean) => Math.min(13, (mine ? 9.5 : 8.5) + c.population * 0.25);

interface Named { text: string; owner: number; x: number; y: number; px: number }
/** The width of a letter of an empire's name with the space after it, in its height. */
const WIDE = 0.74;
/** That space: wide in a large name, and closer in a small one, which must fit a small land. */
const gap = (px: number) => px > 14 ? 0.24 : 0.1;
interface Plan { factions: ReadonlyMap<number, Faction>; stacks: Map<number, { i: number; n: number }>; towns: Map<string, number>; named: Set<number>; empires: Named[] }
const plans = new WeakMap<PlayerView, { zoom: number; plan: Plan }>();

/** What does not change while the view moves, so that no name comes or goes under way: which cities have room for a name at the zoom `far`, and where each empire's own name lies. */
function planOf(view: PlayerView, far: number): Plan {
  const known = plans.get(view);
  if (known?.zoom === far) return known.plan;
  const factions = factionsOnMap(view), key = (h: Hex) => `${h.q},${h.r}`, towns = new Map(view.cities.map((c) => [key(c.pos), discRadius(c, c.owner === view.me)]));
  const stacks: Plan['stacks'] = new Map(), at = new Map<string, UnitView[]>();
  for (const u of view.units) { const k = key(u.pos); const list = at.get(k); if (list) list.push(u); else at.set(k, [u]); }
  for (const list of at.values()) list.sort((a, b) => Number(b.military) - Number(a.military) || a.id - b.id).forEach((u, i) => stacks.set(u.id, { i, n: list.length }));
  // The same places as at the zoom `far`, looking straight down.
  const taken: { x: number; y: number; w: number; h: number }[] = [], place = (h: Hex) => { const p = hexToPixel(h, HEX_SIZE); return { x: p.x * far, y: p.y * far }; };
  for (const c of view.cities) { const p = place(c.pos), r = discRadius(c, c.owner === view.me); taken.push({ x: p.x - r, y: p.y - r, w: 2 * r, h: 2 * r }); }
  const named: Plan['named'] = new Set();
  for (const c of [...view.cities].sort((a, b) => Number(b.owner === view.me) - Number(a.owner === view.me) || b.population - a.population)) {
    const p = place(c.pos), { w } = nameSprite('atlas', c.name, 1), box = { x: p.x - w / 2, y: p.y + discRadius(c, c.owner === view.me) - 1, w, h: 14 };
    if (c.owner !== view.me && taken.some((t) => t.x < box.x + box.w && t.x + t.w > box.x && t.y < box.y + box.h && t.y + t.h > box.y)) continue;
    taken.push(box);
    named.add(c.id);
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
  const empires: Named[] = [], marks = view.units.map((u) => place(u.pos)), wide = HEX_SIZE * Math.sqrt(3) * far;
  for (const [owner, land] of best) {
    const p = view.players.find((x) => x.id === owner), faction = factions.get(owner);
    if (!p || !faction || p.unmet || land.length < 5) continue;
    const text = (owner === view.me ? 'You' : factionName(faction)).toUpperCase();
    const spots = land.map((i) => ({ x: (i % view.width + 0.5 * (Math.floor(i / view.width) & 1)) * wide, y: Math.floor(i / view.width) * HEX_SIZE * 1.5 * far }));
    const mid = { x: spots.reduce((sum, s) => sum + s.x, 0) / spots.length, y: spots.reduce((sum, s) => sum + s.y, 0) / spots.length };
    const own = (x: number, y: number) => { const i = tileIndex(pixelToHex(x / far, y / far, HEX_SIZE), view.width, view.height); return i >= 0 && owners[i] === owner; };
    // As large as fits on its own land, clear of the cities and their names, and of the units where it can be.
    let found = null as (Point & { px: number; cost: number }) | null;
    for (const px of [30, 26, 23, 20, 17, 15, 13, 11]) {
      const w = text.length * px * (WIDE + gap(px)), high = px * 0.8, steps = Math.ceil(w / (wide * 0.5));
      for (const s of spots) for (const dy of [-0.5, 0, 0.5]) {
        const y = s.y + dy * HEX_SIZE * far, x = s.x;
        let out = 0;
        for (let i = 0; i <= steps; i++) if (!own(x - w / 2 + w * i / steps, y)) out++;
        const last = px === 11;
        if (out > (last ? steps * 0.4 : 0)) continue;
        const box = { x: x - w / 2 - 3, y: y - high / 2 - 2, w: w + 6, h: high + 4 };
        const over = taken.filter((t) => t.x < box.x + box.w && t.x + t.w > box.x && t.y < box.y + box.h && t.y + t.h > box.y).length;
        if (over && !last) continue;
        const under = marks.filter((m) => Math.abs(m.x - x) < w / 2 + 6 && Math.abs(m.y - y) < high / 2 + 8).length;
        const cost = Math.hypot(x - mid.x, y - mid.y) + under * 25 + (over + out) * 60;
        if (!found || cost < found.cost) found = { x, y, px, cost };
      }
      if (found && (found.cost < 60 || px <= 17)) break;
    }
    if (found) empires.push({ text, owner, x: found.x / far, y: found.y / far, px: found.px });
  }
  const plan = { factions, stacks, towns, named, empires };
  plans.set(view, { zoom: far, plan });
  return plan;
}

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
  ctx.strokeText(name.text, p.x + px * gap(name.px) / 2, p.y);
  ctx.globalAlpha = alpha * 0.9;
  ctx.fillStyle = `color-mix(in srgb, ${mapBorderColor(name.owner)} 50%, ${T.ink})`;
  ctx.fillText(name.text, p.x + px * gap(name.px) / 2, p.y);
  ctx.restore();
}

/** Draws it all for the share `e` and returns where each unit can be clicked. `signs`: the cities' signs as this frame drew them. */
export function drawEmpire(ctx: CanvasRenderingContext2D, inp: RenderInput, e: number, far: number, signs: Drawn['bannerHits']): Drawn['unitHits'] {
  const { view, cam, width: w, height: h, dpr } = inp, zoom = cam.zoom, hexPx = HEX_SIZE * zoom;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  if (e <= 0) return [];
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const plan = planOf(view, far), { factions } = plan;
  const on = (p: Point) => worldToScreen(cam, w, h, p.x, p.y);
  const spot = (hex: Hex) => on(hexToPixel(hex, HEX_SIZE));
  const off = (p: Point, room: number) => p.x < -room || p.x > w + room || p.y < -room || p.y > h + room;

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
  const k = stageAt(e, 'units'), r = badgeRadius(hexPx) * mix(1, 0.88, k), hits: Drawn['unitHits'] = [], edged = inp.edgeUnits;
  const veil = (id: number) => edged?.get(id)?.veil ?? 0;
  const units = [...view.units.filter((u) => !edged?.has(u.id)), ...[...edged?.values() ?? []].filter((x) => x.veil < 1 && x.lit).map((x) => x.unit)];
  const chosen = (u: UnitView) => u.id === inp.selectedUnit;
  const placed = units.flatMap((u) => {
    const solid = inp.modeledUnits?.get(u.id), moving = inp.unitPos.get(u.id), town = plan.towns.get(`${u.pos.q},${u.pos.r}`), { i, n } = plan.stacks.get(u.id) ?? { i: 0, n: 1 };
    const mid = on(moving ?? hexToPixel(u.pos, HEX_SIZE));
    if (off(mid, 90)) return [];
    const end = town ? { x: mid.x + town + BESIDE + i * 2 * APART, y: mid.y + 5 } : { x: mid.x + (n > 1 ? (2 * i - n + 1) * APART : 0), y: mid.y };
    if (k >= 1) return [{ u, p: end }];
    const { badge } = pieceSpot(cam, w, h, solid ?? inp.paintedUnits?.get(u.id) ?? moving ?? hexToPixel(u.pos, HEX_SIZE), pieceShape(view, u, factions.get(u.owner), solid?.home, solid?.boarding));
    return [{ u, p: { x: mix(badge.x, end.x, k), y: mix(badge.y, end.y, k) } }];
  });
  placed.sort((a, b) => Number(chosen(a.u)) - Number(chosen(b.u)) || Number(a.u.owner === view.me) - Number(b.u.owner === view.me) || a.p.y - b.p.y);
  for (const { u, p } of placed) {
    const faction = factions.get(u.owner), mine = u.owner === view.me, mark = inp.pendingMarks.get(u.id), left = leftMark(view, u), doomed = mine && !!inp.doomedUnits?.has(u.id);
    const order = mark ? { icon: MARK_ICON[mark], alarm: mark === 'invalid' || mark === 'disband' }
      : doomed ? { icon: 'ui-alert', alarm: true }
      : mine && u.standing_order ? { icon: u.standing_order === 'Heal' ? 'mark-heal' : u.standing_order === 'AutoFire' ? 'mark-autofire' : 'mark-sleep', alarm: false }
      : mine && u.goto ? { icon: 'mark-move', alarm: false }
      : mine && u.fortify > 0 ? { icon: 'fortify', alarm: false } : null;
    ctx.save();
    ctx.globalAlpha = 1 - veil(u.id);
    if (chosen(u)) drawBadgePulse(ctx, p, r, pieceRank(u, faction), selectionBreath(inp.pulseTime ?? inp.time, !!inp.reducedMotion), !!left, !!order);
    drawPieceBadge(ctx, u, p, r, dpr, faction, { doomed, order, left });
    ctx.restore();
    if (!edged?.get(u.id)?.gone && !veil(u.id)) hits.push({ id: u.id, hex: u.pos, rect: badgeRect(p, r, u, faction, !!order, !!left) });
  }

  // Cities: the number comes off the sign and goes to the middle of the town, and its square rounds into a disc.
  const down = stageAt(e, 'cities'), here = stage(e, 0, STAGES.marks[0] + 0.03), sign = new Map(signs.map((s) => [s.city.id, s]));
  const mineLast = [...view.cities].sort((a, b) => Number(a.owner === view.me) - Number(b.owner === view.me));
  for (const c of mineLast) {
    const mine = c.owner === view.me, end = spot(c.pos);
    if (off(end, 160)) continue;
    const s = down < 1 ? sign.get(c.id)?.parts[0] : undefined, r1 = discRadius(c, mine);
    // On the sign the number stands in a square after the three heads (`atlasBanner`).
    const high = s ? s.h - 2 : 2 * r1, r0 = Math.min(r1, high * 0.345), from = s ? { x: s.x + 21 + r0, y: s.y + s.h / 2 } : end;
    const x = mix(from.x, end.x, down), y = mix(from.y, end.y, down), r = mix(r0, r1, down), corner = mix(1, r, stage(e, 0.08, 0.32));
    const color = mapPlayerColor(c.owner);
    ctx.globalAlpha = here;
    const level = inp.siege?.get(c.id);
    if (level && down > 0.6) { drawSiegeSealRing(ctx, x, y, r, level, inp.pulseTime ?? inp.time, !!inp.reducedMotion); ctx.globalAlpha = here; }
    ctx.beginPath(); ctx.roundRect(x - r - 1.6, y - r - 1.6, 2 * r + 3.2, 2 * r + 3.2, corner + 1.6);
    ctx.fillStyle = T.ink; ctx.fill();
    ctx.beginPath(); ctx.roundRect(x - r - 0.8, y - r - 0.8, 2 * r + 1.6, 2 * r + 1.6, corner + 0.8);
    ctx.fillStyle = T.light; ctx.fill();
    ctx.beginPath(); ctx.roundRect(x - r + 0.8, y - r + 0.8, 2 * r - 1.6, 2 * r - 1.6, Math.max(0, corner - 0.8));
    ctx.fillStyle = color; ctx.fill();
    ctx.fillStyle = symbolInk(color);
    ctx.font = `700 ${mix(8, r1 * 1.08, down).toFixed(1)}px ${FONTS.atlas.sans}`;
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(String(c.population), x, y + 0.5);
    const name = nameSprite('atlas', c.name, dpr), stays = plan.named.has(c.id) ? 1 : 1 - stage(e, 0.16, 0.36);
    if (stays > 0) {
      // On the sign it stands after the number and the people's glyph, in the sign's own size.
      const type = high / 1.73, size = mix(s ? type / 11 : 1, 1, down), start = from.x + r0 + 8 + type * 0.95 + (name.w / 2 - 4) * size;
      ctx.save();
      ctx.translate(mix(start, end.x, down), mix(from.y, end.y + r1 + 6, down));
      ctx.scale(size, size);
      drawSprite(ctx, name, 0, 0, here * stays);
      ctx.restore();
    }
  }
  ctx.globalAlpha = 1;
  return hits;
}
