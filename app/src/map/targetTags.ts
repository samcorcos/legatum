// Target tags on the phone's map (docs/design/phone-native/02-spec.md, "Attack and the forecast" and "Air wing"; issue
// 2112): while a unit of yours is selected, each enemy a tap would attack carries a small tag with the expected result,
// the damage as a number and a mark (✕ destroyed, ▼ your unit is lost). An aircraft aiming a strike tags what it can
// hit. The words and numbers come from the shared forecast model (forecastModel.ts), so a tag never disagrees with the
// forecast strip a tap opens. Tags are worked out once per selection and order change, never per frame.
import { aircraftAsUnit, airDefenceSpent, spotsIn, strikeRange, hasUnlimitedAirRange, teammateMayMeetDefence } from '../airWing';
import { attacksInMelee } from '../data';
import { atWar, queuedWarTeams, withQueuedWars } from '../diplomacy';
import type { GameClient } from '../client';
import { forecastModel, targetTag, type TargetTag } from '../forecastModel';
import { distance, hexEq, tileIndex } from '../hex';
import { clearShot, emptyCampAt, shootsOnTap } from '../rangedTargets';
import type { AlongsideAttack, AttackMode, BattleForecast, CityAssaultForecast, Hex, Order, PendingPromotion, PlayerView, UnitView } from '../types';
import { assaultAlongside } from './battlePreview';
import { reachTiles } from './reach';

export interface DrawnTag extends TargetTag { hex: Hex }

/** More than this many tags would bury the map; the nearest are kept. */
export const MAX_TAGS = 12;

export type Forecast = (unit: number, at: Hex, mode: AttackMode, pending?: PendingPromotion[]) => BattleForecast | null;
export type AssaultForecast = (unit: number, at: Hex, mode: AttackMode, alongside: AlongsideAttack[], pending?: PendingPromotion[]) => CityAssaultForecast | null;

/** What every phone combat surface forecasts with (the tags, the air tray, its target list): this turn's queued surprise
 * wars count as War (#2099), in the core's forecast (`pendingWars`) and in the view the model and the target search read,
 * as the map's hover and the desktop cards do. Without it a target of a War declared this turn has no forecast.
 * An aircraft's strike also counts your other strikes (`errors`: the refused orders, which don't count): one Air Defence
 * stops only one of them (#2509). */
export function warForecast(client: Pick<GameClient, 'forecast'> & Partial<Pick<GameClient, 'assault'>>, view: PlayerView, orders: readonly Order[], errors: readonly { index: number }[] = []): { view: PlayerView; forecast: Forecast; assault?: AssaultForecast } {
  const wars = queuedWarTeams(view, orders);
  const accepted = orders.filter((_, index) => !errors.some((e) => e.index === index));
  const assault: AssaultForecast | undefined = client.assault
    ? (unit, at, mode, alongside, pending) => (wars.length > 0 ? client.assault!(view.me, unit, at, mode, alongside, pending, wars) : client.assault!(view.me, unit, at, mode, alongside, pending))
    : undefined;
  return {
    view: withQueuedWars(view, wars),
    forecast: (unit, at, mode, pending) => {
      let f = wars.length > 0 ? client.forecast(view.me, unit, at, mode, pending, wars) : client.forecast(view.me, unit, at, mode, pending);
      if (f && assault && view.diplomacy?.limited && view.aircraft?.some((a) => a.id === unit)
        && view.units.some((u) => u.occupation_lock != null && hexEq(u.pos, at))) {
        const queue = assaultAlongside(view, unit, at, accepted);
        if (queue.some((a) => a.unit !== unit)) {
          const pooled = assault(unit, at, mode, queue, pending);
          if (pooled) f = { ...f, air_assault: pooled, liberated_to: pooled.liberated_to };
        }
      }
      if (!f?.air_defence) return f;
      const teammate = teammateMayMeetDefence(view, unit, at) || undefined;
      if (airDefenceSpent(view, accepted, unit, at)) return { ...f, air_defence: undefined, air_defence_spent: true, air_defence_teammate: teammate };
      // The core still says what a strike that lands would do to a fallen city's people: a stopped one does nothing.
      // A strike that may still get through keeps them aside (`landed`), for the list that says both outcomes (#2539).
      return { ...f, bombard: undefined, spill: undefined, air_defence_teammate: teammate, landed: teammate && (f.bombard || f.spill) ? { bombard: f.bombard, spill: f.spill } : undefined };
    },
    assault,
  };
}

const pendingPromotions = (orders: readonly Order[]): PendingPromotion[] =>
  orders.flatMap((o) => (o.type === 'PromoteUnit' ? [{ unit: o.unit, perk: o.perk }] : []));

/** What a tap on each tile would attack this turn, and how: a unit that fights only at range shoots what it can see
 * in range with a clear line (`shootsOnTap`); any other military unit charges what it can reach (`reachTiles`).
 * `aiming`: Ranged Attack is chosen, so an empty barbarian camp is a target too; otherwise a tap walks into it. */
export function landTargets(view: PlayerView, unit: UnitView, aiming = false): { at: Hex; mode: AttackMode }[] {
  if (unit.owner !== view.me || !unit.military || unit.occupation_lock != null || view.finished) return [];
  const spots: Hex[] = [];
  const add = (h: Hex) => { if (!spots.some((s) => hexEq(s, h))) spots.push(h); };
  for (const u of view.units) if (u.military && u.owner !== view.me && atWar(view, u.owner)) add(u.pos);
  for (const c of view.cities) if (c.owner !== view.me && atWar(view, c.owner)) add(c.pos);
  const rangedOnly = unit.ranged > 0 && !attacksInMelee(unit.kind);
  if (rangedOnly) {
    const camps = aiming ? (view.barbarian_camps ?? []).map((c) => c.pos).filter((h) => emptyCampAt(view, h) && clearShot(view, unit, h)) : [];
    return [...spots.filter((h) => shootsOnTap(view, unit, h)), ...camps].map((at) => ({ at, mode: 'Ranged' as const }));
  }
  const reach = reachTiles(view, unit);
  return spots.filter((h) => reach.has(tileIndex(h, view.width, view.height))).map((at) => ({ at, mode: 'Melee' as const }));
}

/** The nearest `MAX_TAGS` targets, each with its tag; a target core cannot forecast (it would refuse the attack) gets none. */
function tagsFrom(view: PlayerView, unit: UnitView, targets: { at: Hex; mode: AttackMode }[], orders: Order[], forecast: Forecast, assaultFn?: AssaultForecast): DrawnTag[] {
  const pending = pendingPromotions(orders);
  const out: DrawnTag[] = [];
  for (const t of [...targets].sort((a, b) => distance(unit.pos, a.at) - distance(unit.pos, b.at)).slice(0, MAX_TAGS)) {
    let f: BattleForecast | null = null;
    try { f = forecast(unit.id, t.at, t.mode, pending.length ? pending : undefined); } catch { f = null; }
    if (!f) continue;
    let assault: CityAssaultForecast | null = null;
    if (assaultFn && view.cities.some((c) => hexEq(c.pos, t.at))) {
      const alongside = assaultAlongside(view, unit.id, t.at, orders);
      if (alongside.some((a) => a.unit !== unit.id)) {
        try { assault = assaultFn(unit.id, t.at, t.mode, alongside, pending.length ? pending : undefined); } catch { assault = null; }
      }
    }
    let m: ReturnType<typeof forecastModel> | null = null;
    try { m = forecastModel(f, t.mode === 'Ranged', view, unit, t.at, orders, assault); } catch { m = null; }
    out.push({ hex: t.at, ...targetTag(f, m) });
  }
  return out;
}

/** Tags for the selected land unit. */
export function unitTags(view: PlayerView, unit: UnitView, orders: Order[], forecast: Forecast, assault?: AssaultForecast, aiming = false): DrawnTag[] {
  return tagsFrom(view, unit, landTargets(view, unit, aiming), orders, forecast, assault);
}

/** Tags for an aircraft aiming a strike: what it can hit at War (a target at Peace carries no damage, 02-spec.md). */
export function strikeTags(view: PlayerView, planeId: number, orders: Order[], forecast: Forecast, assault?: AssaultForecast): DrawnTag[] {
  const plane = view.aircraft?.find((a) => a.id === planeId && a.owner === view.me);
  const city = plane && view.cities.find((c) => c.id === plane.city);
  if (!plane || !city || view.finished) return [];
  const range = hasUnlimitedAirRange(plane.kind) ? Infinity : strikeRange(plane.kind);
  const targets = spotsIn(view, city, range, orders).hostile.filter((s) => !s.surprise).map((s) => ({ at: s.at, mode: 'Ranged' as const }));
  return tagsFrom(view, aircraftAsUnit(plane, city), targets, orders, forecast, assault);
}

/** The colours a tag is drawn in (all `tokens.css` values, from the map's style). */
export interface TagInk { bad: string; ink: string; paper: string }

/** A box on screen (CSS px, the map canvas's own coordinates). */
export interface TagBox { left: number; top: number; right: number; bottom: number }

/** Where a tag may not sit: each city's banner (by the city's hex) and the shell's floating chrome (medallions, trays). */
export interface TagRoom { banners: readonly { hex: Hex; box: TagBox }[]; keepOut: readonly TagBox[] }

const overlaps = (a: TagBox, b: TagBox) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/** Where each tag goes: above its hex, or above a city's banner so the city's name stays readable; when that spot is
 * under the shell's chrome, another banner or a tag already placed, below the hex, then beside it, then just above or
 * below any banner one of those spots hit (a target beside a city). Pure, for tests. */
export function placeTags(tags: readonly { hex: Hex; w: number }[], at: (h: Hex) => { x: number; y: number }, hexPx: number, room: TagRoom, hgt = 20): ({ x: number; y: number } | null)[] {
  const placed: TagBox[] = [];
  const box = (x: number, y: number, w: number): TagBox => ({ left: x - w / 2, right: x + w / 2, top: y - hgt / 2, bottom: y + hgt / 2 });
  return tags.map((t) => {
    const p = at(t.hex);
    const banner = room.banners.find((b) => hexEq(b.hex, t.hex));
    const above = banner ? { x: p.x, y: banner.box.top - hgt / 2 - 2 } : { x: p.x, y: p.y - Math.max(14, hexPx * 0.92) };
    const spots = [above, { x: p.x, y: p.y + Math.max(14, hexPx * 0.62) }, { x: p.x + hexPx * 0.95 + t.w / 2, y: p.y }, { x: p.x - hexPx * 0.95 - t.w / 2, y: p.y }];
    const underChrome = (b: TagBox) => room.keepOut.some((k) => overlaps(b, k));
    const onBanner = (b: TagBox) => room.banners.some((k) => overlaps(b, k.box));
    // A spot on a neighbouring city's banner gets two more: just above that banner and just below it.
    for (const s of spots.slice()) {
      for (const k of room.banners) {
        if (overlaps(box(s.x, s.y, t.w), k.box)) spots.push({ x: s.x, y: k.box.top - hgt / 2 - 2 }, { x: s.x, y: k.box.bottom + hgt / 2 + 2 });
      }
    }
    const clear = (s: { x: number; y: number }) => {
      const b = box(s.x, s.y, t.w);
      return !underChrome(b) && !onBanner(b) && !placed.some((k) => overlaps(b, k));
    };
    // Crowded: a tag may overlap another tag, then a banner, before it goes under the chrome (where no one would see it).
    const spot = spots.find(clear)
      ?? spots.find((s) => { const b = box(s.x, s.y, t.w); return !underChrome(b) && !onBanner(b); })
      ?? spots.find((s) => !underChrome(box(s.x, s.y, t.w)))
      ?? null;
    if (spot) placed.push(box(spot.x, spot.y, t.w));
    return spot;
  });
}

/** A mark's width and the space between it and the number, in px (the Rust map's `TAG_MARK_W` and `TAG_SPACE_W`). */
const MARK_W = 9, MARK_GAP = 3.5;

/** A tag's words apart from its marks. The map's lettering has no ▼ or ✕, so both are drawn as shapes: a font each
 * system picks for itself would give them another size and weight on every device (#2637). */
export function tagParts(t: Pick<TargetTag, 'text' | 'tone'>): { down: boolean; words: string; cross: boolean } {
  const cross = t.text.endsWith('✕');
  return { down: t.tone === 'loss', words: cross ? t.text.slice(0, -1).trimEnd() : t.text, cross };
}

/**
 * Draw each tag above its hex (above a city's banner): a small rounded slip, the number in 12 px bold. Damage is red, a
 * kill is ink with ✕, a fight your unit loses is paper with a red ▼, a strike an Air Defence stops is paper with ink. A
 * tag with nowhere clear of the chrome is not drawn (the target list and the tap still give it). Static: nothing here
 * animates, so Map animations off changes nothing.
 */
export function drawTargetTags(ctx: CanvasRenderingContext2D, tags: readonly DrawnTag[], at: (h: Hex) => { x: number; y: number }, hexPx: number, font: string, ink: TagInk, bounds: { w: number; h: number }, room: TagRoom = { banners: [], keepOut: [] }) {
  if (!tags.length) return;
  ctx.save();
  ctx.font = `700 12px ${font}`;
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  const hgt = 20;
  const parts = tags.map((t) => {
    const p = tagParts(t), gap = p.words ? MARK_GAP : 0, words = p.words ? ctx.measureText(p.words).width : 0;
    return { ...p, gap, wordsW: words, total: words + (Number(p.down) + Number(p.cross)) * (MARK_W + gap) };
  });
  const widths = parts.map((p) => Math.ceil(p.total) + 12);
  const spots = placeTags(tags.map((t, i) => ({ hex: t.hex, w: widths[i] })), at, hexPx, room, hgt);
  tags.forEach((t, i) => {
    const spot = spots[i], w = widths[i];
    if (!spot) return;
    const { x, y } = spot;
    if (x < -w || x > bounds.w + w || y < -hgt || y > bounds.h + hgt) return;
    const paper = t.tone === 'loss' || t.tone === 'stopped';
    const bg = t.tone === 'kill' ? ink.ink : paper ? ink.paper : ink.bad;
    const fg = t.tone === 'loss' ? ink.bad : t.tone === 'stopped' ? ink.ink : ink.paper;
    ctx.beginPath();
    ctx.roundRect(x - w / 2, y - hgt / 2, w, hgt, hgt / 2);
    ctx.fillStyle = bg;
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = t.tone === 'loss' ? ink.bad : t.tone === 'stopped' ? ink.ink : ink.paper;
    ctx.stroke();
    ctx.fillStyle = fg;
    const p = parts[i], my = y + 0.5;
    let left = x - p.total / 2;
    if (p.down) {
      const cx = left + MARK_W / 2, s = 3.6;
      ctx.beginPath();
      ctx.moveTo(cx - s, my - s * 0.8);
      ctx.lineTo(cx + s, my - s * 0.8);
      ctx.lineTo(cx, my + s);
      ctx.closePath();
      ctx.fill();
      left += MARK_W + p.gap;
    }
    if (p.words) ctx.fillText(p.words, left, my);
    if (p.cross) {
      const cx = left + p.wordsW + p.gap + MARK_W / 2, s = 3.2;
      ctx.beginPath();
      ctx.moveTo(cx - s, my - s);
      ctx.lineTo(cx + s, my + s);
      ctx.moveTo(cx + s, my - s);
      ctx.lineTo(cx - s, my + s);
      ctx.lineWidth = 1.8;
      ctx.strokeStyle = fg;
      ctx.stroke();
    }
  });
  ctx.restore();
}
