// What the map marks on units and city banners from the player's queued orders.
import { plannedGrowth } from '../citiesOverview';
import type { GrowthProgress } from '../cityProgress';
import type { CityBuildFocus, CityDispositionChoice, CityView, Hex, Order, OrderError, PlayerView, ProductionItem } from '../types';
import { isExploring, cityAutomationFocus, cityAutomationPreview } from '../automation';
import { campaignOf, campaignsOf, phaseLabel } from '../campaigns';
import { UNIT_ACTIONS, airOrderPlane, orderUnit, pendingProduction } from '../orders';
import { effectiveProvinceOverride, pendingDispositionOrder, provinceWillScheduleBuild } from '../provinces';
import { airState, isFighter, type Hold } from '../airWing';
import type { CampaignArrow, PendingMark } from './render';

/** The badge each own unit wears for the order it was given this turn ('invalid' when the order will fail). */
export function pendingMarksFor(view: PlayerView | null, orders: readonly Order[], errors: readonly OrderError[] | undefined): Map<number, PendingMark> {
  const m = new Map<number, PendingMark>();
  for (const u of view?.units ?? []) if (u.owner === view?.me && isExploring(u, orders as Order[])) m.set(u.id, 'explore');
  for (const [i, o] of orders.entries()) {
    const u = orderUnit(o);
    if (u === null) continue;
    if (UNIT_ACTIONS.has(o.type) && errors?.some((e) => e.index === i)) { m.set(u, 'invalid'); continue; }
    const mark = (
      { MoveUnit: 'move', MoveUnitPath: 'move', SleepUnit: 'sleep', SkipUnit: 'skip', FoundCity: 'found', DisbandUnit: 'disband', RangedAttack: 'ranged', UpgradeUnit: 'upgrade', UpgradeSiege: 'upgrade', RemoveSiege: 'upgrade', Pillage: 'ranged' } as Record<string, PendingMark>
    )[o.type];
    if (mark) m.set(u, o.type === 'SleepUnit' && o.until_healed ? 'heal' : mark);
  }
  // A campaign's members carry its standard, whatever the planner ordered (a failing order still shows).
  for (const u of view?.units ?? []) {
    if (u.owner === view?.me && m.get(u.id) !== 'invalid' && campaignOf(u, orders) !== null) m.set(u.id, 'campaign');
  }
  return m;
}

/** One broad arrow per campaign, from its army to its city, named and with its stage. */
export function campaignArrowsFor(view: PlayerView | null, orders: readonly Order[]): CampaignArrow[] {
  if (!view) return [];
  return campaignsOf(view, orders).flatMap((c) => c.target ? [{
    from: c.members.map((u) => u.pos), to: c.target.pos,
    label: `Campaign against ${c.target.name}`, tag: phaseLabel(c),
  }] : []);
}

/** A delegated city whose focus excludes every build waits for the player: its banner shows the red Build prompt, not "Auto". */
export function cityFocusesFor(view: PlayerView | null, orders: readonly Order[]): Map<number, CityBuildFocus | null> {
  const unchosen = new Set(view ? cityAutomationPreview(view, orders as Order[])?.unchosen_cities ?? [] : []);
  return new Map<number, CityBuildFocus | null>((view?.cities ?? []).filter((c) => c.owner === view?.me)
    .map((c) => [c.id, unchosen.has(c.id) ? null : cityAutomationFocus(c.id, view!, orders as Order[])]));
}

/** A city told what to build this turn shows it on its banner at once, not the red Build prompt until the turn resolves. */
export function cityBuildsFor(view: PlayerView | null, orders: readonly Order[]): Map<number, ProductionItem> {
  const m = new Map<number, ProductionItem>();
  for (const c of view?.cities ?? []) {
    const item = c.owner === view?.me ? pendingProduction(orders as Order[], c.id) : null;
    if (item) m.set(c.id, item);
  }
  return m;
}

/** An own city as this turn's orders leave it (a Raze toggled, the Royal Tomb built or paused, conquest disposition), and its growth then. */
export interface CityPlan { city: CityView; growth: GrowthProgress; provinceManaged?: boolean; pendingDisposition?: CityDispositionChoice | null }
/** Own cities whose growth forecast or provincial/disposition banner state this turn's orders change. */
export function cityPlansFor(view: PlayerView | null, orders: readonly Order[]): Map<number, CityPlan> {
  const m = new Map<number, CityPlan>();
  for (const c of view?.cities ?? []) {
    if (c.owner !== view!.me || !c.detail) continue;
    const { growth, changed, razing, city } = plannedGrowth(view!, c, orders);
    const pendingDisp = pendingDispositionOrder(orders, c.id)?.disposition ?? null;
    const effOverride = effectiveProvinceOverride(c, orders);
    const provinceManaged = provinceWillScheduleBuild(view!, c, orders);
    const standingProvinceManaged = provinceWillScheduleBuild(view!, c, []);
    const overrideChanged = effOverride !== Boolean(c.detail.province_manual_override);
    if (growth && (changed || razing !== !!c.razing || city !== c || pendingDisp !== null || overrideChanged || provinceManaged !== standingProvinceManaged)) {
      const nextDetail = overrideChanged
        ? { ...city.detail!, province_manual_override: effOverride }
        : city.detail;
      m.set(c.id, {
        growth,
        city: { ...city, razing, detail: nextDetail },
        provinceManaged,
        pendingDisposition: pendingDisp,
      });
    }
  }
  return m;
}

/** A planned air order on the map: a line from the base city to the target (a strike or a recon) or to the new base. */
export interface AirOrderLine { from: Hex; to: Hex; attack: boolean; air: 'strike' | 'recon' | 'rebase'; plane: number }

/**
 * Every accepted strike, recon and rebase, drawn like a land unit's queued move or shot (user, 2026-12-16: the order
 * moves the selection on, so the map has to keep the answer). A refused order draws nothing: its wing mark says so.
 */
export function airOrderLines(view: PlayerView | null, orders: readonly Order[], errors: readonly OrderError[] | undefined): AirOrderLine[] {
  if (!view) return [];
  const lines: AirOrderLine[] = [];
  for (const [i, o] of orders.entries()) {
    if (o.type !== 'AirStrike' && o.type !== 'AirRecon' && o.type !== 'Rebase') continue;
    if (errors?.some((e) => e.index === i)) continue;
    const plane = view.aircraft?.find((a) => a.id === o.plane && a.owner === view.me);
    const base = plane && view.cities.find((c) => c.id === plane.city);
    if (!plane || !base) continue;
    const to = o.type === 'Rebase' ? view.cities.find((c) => c.id === o.to)?.pos : o.target;
    if (to) lines.push({ from: base.pos, to, attack: o.type === 'AirStrike', air: o.type === 'AirStrike' ? 'strike' : o.type === 'AirRecon' ? 'recon' : 'rebase', plane: plane.id });
  }
  return lines;
}

/** The badge a city's air wing wears for the answers its aircraft have this turn; `guard` is a Fighter told to stay on guard. */
export type WingMark = PendingMark | 'guard';
const WING_FIRST: WingMark[] = ['invalid', 'disband', 'upgrade', 'ranged', 'explore', 'move', 'heal', 'guard', 'sleep', 'skip'];

/**
 * One badge per own city with aircraft, beside the wing's banner disc: the most telling answer among its aircraft (a
 * refused order first, then a strike, recon or rebase, then Heal, guard, Wait and Skip). No badge while none is answered.
 */
export function wingMarksFor(view: PlayerView | null, orders: readonly Order[], errors: readonly OrderError[] | undefined, held: Hold | undefined): Map<number, WingMark> {
  const out = new Map<number, WingMark>();
  if (!view) return out;
  const accepted = orders.filter((_, i) => !errors?.some((e) => e.index === i)) as Order[];
  for (const plane of view.aircraft ?? []) {
    if (plane.owner !== view.me) continue;
    const city = view.cities.find((c) => c.id === plane.city);
    if (!city) continue;
    const index = orders.findIndex((o) => airOrderPlane(o) === plane.id);
    const o = orders[index];
    let mark: WingMark | null = null;
    if (o && errors?.some((e) => e.index === index)) mark = 'invalid';
    else if (o) mark = ({ DisbandUnit: 'disband', UpgradeAircraft: 'upgrade', AirStrike: 'ranged', AirHeal: 'heal', AirRecon: 'explore', Rebase: 'move' } as Record<string, WingMark>)[o.type] ?? null;
    else {
      const state = airState(view, city, plane, accepted, held);
      if (state.kind === 'guard' || state.kind === 'idle') {
        // A Fighter held or waiting stays on guard; a Bomber waits (asleep) or skips this turn.
        mark = state.healing ? 'heal' : !state.held && !state.asleep ? null : isFighter(plane.kind) ? 'guard' : state.asleep ? 'sleep' : 'skip';
      }
    }
    if (!mark) continue;
    const now = out.get(city.id);
    if (!now || WING_FIRST.indexOf(mark) < WING_FIRST.indexOf(now)) out.set(city.id, mark);
  }
  return out;
}
