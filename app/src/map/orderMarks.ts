// What the map marks on units and city banners from the player's queued orders.
import type { CityBuildFocus, Order, OrderError, PlayerView, ProductionItem } from '../types';
import { isExploring, cityAutomationFocus, cityAutomationPreview } from '../automation';
import { campaignOf, campaignsOf, phaseLabel, type CampaignOffer } from '../campaigns';
import { UNIT_ACTIONS, orderUnit, pendingProduction } from '../orders';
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
      { MoveUnit: 'move', MoveUnitPath: 'move', SleepUnit: 'sleep', SkipUnit: 'skip', FoundCity: 'found', DisbandUnit: 'disband', RangedAttack: 'ranged', UpgradeUnit: 'upgrade', UpgradeSiege: 'upgrade', Pillage: 'ranged' } as Record<string, PendingMark>
    )[o.type];
    if (mark) m.set(u, o.type === 'SleepUnit' && o.until_healed ? 'heal' : mark);
  }
  // A campaign's members carry its standard, whatever the planner ordered (a failing order still shows).
  for (const u of view?.units ?? []) {
    if (u.owner === view?.me && m.get(u.id) !== 'invalid' && campaignOf(u, orders) !== null) m.set(u.id, 'campaign');
  }
  return m;
}

/** One broad arrow per campaign, from its army to its city, named and with its stage; and the open offer's, as proposed. */
export function campaignArrowsFor(view: PlayerView | null, orders: readonly Order[], offer: CampaignOffer | null = null): CampaignArrow[] {
  if (!view) return [];
  const arrows: CampaignArrow[] = campaignsOf(view, orders).flatMap((c) => c.target ? [{
    from: c.members.map((u) => u.pos), to: c.target.pos,
    label: `Campaign of ${c.target.name}`, tag: phaseLabel(c),
  }] : []);
  if (offer && !offer.joining) arrows.push({ from: offer.units.map((u) => u.pos), to: offer.city.pos, label: `Campaign of ${offer.city.name}?`, tag: 'Proposed' });
  return arrows;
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
