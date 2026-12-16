// Target tags on the phone's map (docs/design/phone-native/02-spec.md, "Attack and the forecast" and "Air wing"; issue
// 2112): while a unit of yours is selected, each enemy a tap would attack carries a small tag with the expected result,
// the damage as a number and a mark (✕ destroyed, ▼ your unit is lost). An aircraft aiming a strike tags what it can
// hit. The words and numbers come from the shared forecast model (forecastModel.ts), so a tag never disagrees with the
// forecast strip a tap opens. Tags are worked out once per selection and order change, never per frame.
import { aircraftAsUnit, spotsIn, strikeRange, hasUnlimitedAirRange } from '../airWing';
import { attacksInMelee } from '../data';
import { atWar } from '../diplomacy';
import { forecastModel, targetTag, type TargetTag } from '../forecastModel';
import { distance, hexEq, tileIndex } from '../hex';
import { emptyCampAt, shootsOnTap } from '../rangedTargets';
import type { AttackMode, BattleForecast, Hex, Order, PendingPromotion, PlayerView, UnitView } from '../types';
import { reachTiles } from './reach';

export interface DrawnTag extends TargetTag { hex: Hex }

/** More than this many tags would bury the map; the nearest are kept. */
export const MAX_TAGS = 12;

type Forecast = (unit: number, at: Hex, mode: AttackMode, pending?: PendingPromotion[]) => BattleForecast | null;

const pendingPromotions = (orders: readonly Order[]): PendingPromotion[] =>
  orders.flatMap((o) => (o.type === 'PromoteUnit' ? [{ unit: o.unit, perk: o.perk }] : []));

/** What a tap on each tile would attack this turn, and how: a unit that fights only at range shoots what it can see
 * in range with a clear line (`shootsOnTap`); any other military unit charges what it can reach (`reachTiles`). */
export function landTargets(view: PlayerView, unit: UnitView): { at: Hex; mode: AttackMode }[] {
  if (unit.owner !== view.me || !unit.military || unit.occupation_lock != null || view.finished) return [];
  const spots: Hex[] = [];
  const add = (h: Hex) => { if (!spots.some((s) => hexEq(s, h))) spots.push(h); };
  for (const u of view.units) if (u.military && u.owner !== view.me && atWar(view, u.owner)) add(u.pos);
  for (const c of view.cities) if (c.owner !== view.me && atWar(view, c.owner)) add(c.pos);
  const rangedOnly = unit.ranged > 0 && !attacksInMelee(unit.kind);
  if (rangedOnly) {
    for (const c of view.barbarian_camps ?? []) if (emptyCampAt(view, c.pos)) add(c.pos);
    return spots.filter((h) => shootsOnTap(view, unit, h)).map((at) => ({ at, mode: 'Ranged' as const }));
  }
  const reach = reachTiles(view, unit);
  return spots.filter((h) => reach.has(tileIndex(h, view.width, view.height))).map((at) => ({ at, mode: 'Melee' as const }));
}

/** The nearest `MAX_TAGS` targets, each with its tag; a target core cannot forecast (it would refuse the attack) gets none. */
function tagsFrom(view: PlayerView, unit: UnitView, targets: { at: Hex; mode: AttackMode }[], orders: Order[], forecast: Forecast): DrawnTag[] {
  const pending = pendingPromotions(orders);
  const out: DrawnTag[] = [];
  for (const t of [...targets].sort((a, b) => distance(unit.pos, a.at) - distance(unit.pos, b.at)).slice(0, MAX_TAGS)) {
    let f: BattleForecast | null = null;
    try { f = forecast(unit.id, t.at, t.mode, pending.length ? pending : undefined); } catch { f = null; }
    if (!f) continue;
    let m: ReturnType<typeof forecastModel> | null = null;
    try { m = forecastModel(f, t.mode === 'Ranged', view, unit, t.at, orders); } catch { m = null; }
    out.push({ hex: t.at, ...targetTag(f, m) });
  }
  return out;
}

/** Tags for the selected land unit. */
export function unitTags(view: PlayerView, unit: UnitView, orders: Order[], forecast: Forecast): DrawnTag[] {
  return tagsFrom(view, unit, landTargets(view, unit), orders, forecast);
}

/** Tags for an aircraft aiming a strike: what it can hit at War (a target at Peace carries no damage, 02-spec.md). */
export function strikeTags(view: PlayerView, planeId: number, orders: Order[], forecast: Forecast): DrawnTag[] {
  const plane = view.aircraft?.find((a) => a.id === planeId && a.owner === view.me);
  const city = plane && view.cities.find((c) => c.id === plane.city);
  if (!plane || !city || view.finished) return [];
  const range = hasUnlimitedAirRange(plane.kind) ? Infinity : strikeRange(plane.kind);
  const targets = spotsIn(view, city, range, orders).hostile.filter((s) => !s.surprise).map((s) => ({ at: s.at, mode: 'Ranged' as const }));
  return tagsFrom(view, aircraftAsUnit(plane, city), targets, orders, forecast);
}

/** The colours a tag is drawn in (all `tokens.css` values, from the map's style). */
export interface TagInk { bad: string; ink: string; paper: string }

/**
 * Draw each tag above its hex: a small rounded slip, the number in 12 px bold. Damage is red, a kill is ink with ✕, and a
 * fight your unit loses is paper with a red ▼. Static: nothing here animates, so Map animations off changes nothing.
 */
export function drawTargetTags(ctx: CanvasRenderingContext2D, tags: readonly DrawnTag[], at: (h: Hex) => { x: number; y: number }, hexPx: number, font: string, ink: TagInk, bounds: { w: number; h: number }) {
  if (!tags.length) return;
  ctx.save();
  ctx.font = `700 12px ${font}`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.lineJoin = 'round';
  const hgt = 20;
  for (const t of tags) {
    const p = at(t.hex);
    const text = t.tone === 'loss' ? `▼ ${t.text}` : t.text;
    const w = Math.ceil(ctx.measureText(text).width) + 12;
    const x = p.x, y = p.y - Math.max(14, hexPx * 0.92);
    if (x < -w || x > bounds.w + w || y < -hgt || y > bounds.h + hgt) continue;
    const bg = t.tone === 'kill' ? ink.ink : t.tone === 'loss' ? ink.paper : ink.bad;
    const fg = t.tone === 'loss' ? ink.bad : ink.paper;
    ctx.beginPath();
    ctx.roundRect(x - w / 2, y - hgt / 2, w, hgt, hgt / 2);
    ctx.fillStyle = bg;
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = t.tone === 'loss' ? ink.bad : ink.paper;
    ctx.stroke();
    ctx.fillStyle = fg;
    ctx.fillText(text, x, y + 0.5);
  }
  ctx.restore();
}
