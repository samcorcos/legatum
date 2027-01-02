import { campHex } from './hire';
import { actHeadline } from './limitedWars';
import type { CityView, Event, Faction, Hex, Order, OrderError, PeaceProposal, PlayerView } from './types';
import { goldForViewer } from './deals';
import { acceptedOrders, UNIT_ACTIONS, pendingPromoteOrder, pendingUnitOrder, productionQueue, productionRefusal, researchChosen, shortRefusal, unitOrPlaneHex, unitsNeedingOrders } from './orders';
import { nearest, sweepNext, sweepOrder } from './sweep';
import type { ReleasedUnit } from './releasedGarrison';
import { idleCitiesNeedingProduction, waitingBuild, type WaitingBuild } from './ui/forecastWarnings';
import { incomingCalls, incomingOffers, joinLapse, offerSettledBy, proposalCounterparty, teamName, withLocalDiplomacy } from './diplomacy';
import { peaceScope } from './peaceScope';
import { ageName, eraName, itemName, sameItem } from './data';
import { disbandUnitLabel } from './ui/forecastWarnings';
import { freeTechTarget } from './goalActions';
import { citiesUnderAttack } from './siege';
import { aircraftNeedingOrders, type Hold } from './airWing';
import { hasUnlimitedAirRange, isFighter, strikeRange } from './airText';
import { cityChoices, missionOrder, missionWork, standingView, wonderWaits, type Slot } from './missions/model';
import { pluralName, verbFor } from './plural';
import { withThe } from './resources';
import { lastCitiesOccupied, lastCityWarning, warFront } from './limitedWars';
import { empireMembers } from './empires';
import { foundCityUnitBlocker } from './settlement';
import { newForgeAsks, type AskedForges } from './governorAsk';
import { pendingSpend, type PendingSpend } from './ui/productionPurchases';
import { FORGE } from './provinces';

/** A camp that hires out soldiers (`hire.ts`) is only ever where the player is, never a pending decision. */
export type DecisionTarget = { kind: 'camp'; id: number } | { kind: 'unit' | 'city' | 'siege' | 'promotion'; id: number } | { kind: 'air'; id: number; city?: number } | { kind: 'mission'; slot: Slot } | { kind: 'research' } | { kind: 'freeTechs' } | { kind: 'diplomacy'; id: number; team: number; /** A call to arms, not an offer. */ call?: true }
  | { kind: 'treasury'; target: { kind: 'unit' | 'city'; id: number } | null };
/** `issue`: why the unit's queued order fails; `fix`: that as one sentence naming the unit. */
/** `healed`: a unit whose Heal order ended at full health in the turn that just resolved. */
export type PendingDecision = Exclude<DecisionTarget, { kind: 'camp' }> & { label: string; issue?: string; fix?: string; healed?: boolean;
  /** The unit must make progress out of closed land this turn. */
  leaving?: boolean;
  /** The city whose occupation lock just lifted: this unit was holding it and asks for orders once. */
  released?: string;
  /** `city`: its governor asks whether to build a Forge, which is not an idle city. */
  asks?: boolean;
  /** The city's build was refused this turn ("Musketman can't start: Needs 10 Niter"): choose another. */
  refused?: string;
  /** `siege` for a city already taken: every city you own is occupied, and an order could still save you. */
  occupied?: boolean };

/**
 * Why a waiting queue head can't start, as a short row. Core keeps a head waiting for materials or
 * for room, and drops one the city can no longer build. Null when nothing blocks it: it starts by itself
 * when the turn ends (#2045).
 */
function waitingReason(city: CityView, { item, block }: WaitingBuild, faction?: Faction): string | null {
  const short = block?.kind === 'resource' ? block.why.match(/^[^:(.]+/)?.[0].trim() : undefined;
  const why = item.kind === 'Unit' && item.unit === 'Settler' && city.population < 2 ? 'it needs population 2'
    : !block ? null
    : block.kind === 'gone' ? 'choose another build'
    : block.kind === 'room' ? 'no room for it'
    : short ? `${short.charAt(0).toLowerCase()}${short.slice(1)}` : null;
  return why && `${city.name} can't start its ${itemName(item, faction)}: ${why}`;
}

/** The same words the missions' own lists use for a mission that waits for its world wonder. */
export const WONDER_CHOICE = 'Start the wonder';
/**
 * An idle city chooses a build; a waiting queue says what it waits for. Null when its queue starts by
 * itself: nothing to decide.
 */
function cityDecisionLabel(view: PlayerView, city: CityView, orders: Order[], spend: () => PendingSpend): string | null {
  const waiting = city.detail?.production_queue?.length ? waitingBuild(view, city, spend()) : null;
  // Its mission gives it work by itself.
  if (!waiting && missionWork(view, city.id, orders)) return null;
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const blocked = waiting ? waitingReason(city, waiting, faction) : null;
  if (waiting && !blocked) return null;
  return blocked ?? (wonderWaits(view, city.id, orders) ? `${WONDER_CHOICE} in ${city.name}` : `Choose what ${city.name} builds`);
}

/**
 * Next turn's treasury goes negative and core will disband a unit (rules unchanged). The forecast
 * ignores this turn's orders, so a pending map-unit disband, or a production change away from the
 * unit a city is completing, counts as dealing with it. Aircraft do not cost upkeep.
 */
function treasuryDecision(view: PlayerView, orders: Order[]): PendingDecision | null {
  const forecast = view.economy.bankruptcy;
  const disband = forecast?.disband;
  if (!forecast || forecast.gold.total >= 0 || !disband) return null;
  if (orders.some((o) => o.type === 'DisbandUnit' && view.units.some((u) => u.id === o.unit && u.owner === view.me))) return null;
  const city = disband.city !== null ? view.cities.find((c) => c.id === disband.city) : undefined;
  if (city?.detail) {
    const next = productionQueue(orders, city.id, city.detail.producing, city.detail.production_queue)[0] ?? null;
    if (!sameItem(next, { kind: 'Unit', unit: disband.kind })) return null;
  }
  const target = city ? { kind: 'city' as const, id: city.id } : disband.unit !== null ? { kind: 'unit' as const, id: disband.unit } : null;
  return { kind: 'treasury', target,
    label: `Treasury ${forecast.gold.total} next turn: ${disbandUnitLabel(view)} will be disbanded; change production or upkeep` };
}

/** The latest resolution's events per seat; a heal that finished in it names itself in the queue. */
type LocalReport = { events: Event[][]; released?: ReleasedUnit[][] } | null;

/** This seat's units the occupation lock released in the turn that just resolved (unanswered ones stay in the queue). */
function releasedUnits(view: PlayerView, orders: Order[], local?: { humans: number[]; seat?: number; report?: LocalReport }): ReleasedUnit[] {
  const seat = local?.seat ?? local?.humans.indexOf(view.me) ?? -1;
  return (local?.report?.released?.[seat] ?? []).filter((r) => {
    const unit = view.units.find((u) => u.id === r.unit);
    return unit?.owner === view.me && unit.exit_path?.length !== 0 && unit.occupation_lock == null && !pendingUnitOrder(orders, r.unit);
  });
}

/** Units whose Heal order ended at full health in the turn that just resolved (this seat's own notices). */
function healedUnits(view: PlayerView, local?: { humans: number[]; seat?: number; report?: LocalReport }): Set<number> {
  const seat = local?.seat ?? local?.humans.indexOf(view.me) ?? -1;
  const events = local?.report?.events?.[seat] ?? [];
  return new Set(events.flatMap((e) => (e.type === 'UnitHealed' && e.owner === view.me ? [e.unit] : [])));
}

/** Whether an order of yours could still keep you in the game while armies occupy `held`, every city you own. */
function canSaveLastCity(view: PlayerView, held: readonly CityView[]): boolean {
  const own = view.units.filter((u) => u.owner === view.me);
  // Killing the garrison is enough, so aircraft based with an ally count. A Scout can't fight, and a unit
  // holding a captured city can neither move nor shoot.
  if (own.some((u) => u.military && u.kind !== 'Scout' && u.occupation_lock == null) || view.aircraft?.some((a) => a.owner === view.me)) return true;
  const fronts = held.flatMap((c) => {
    const team = view.players.find((p) => p.id === c.owner)?.team, front = team === undefined ? undefined : warFront(view, team);
    return front ? [front] : [];
  });
  // With no turn to spare, only a Settler that can found a city where it stands helps.
  const now = fronts.length === held.length && fronts.every((f) => f.imposed_on);
  if (own.some((u) => u.kind === 'Settler' && (!now || foundCityUnitBlocker(view, u) === null))) return true;
  // An AI that can impose its own terms refuses every offer (`settlement.rs::settlement_answer`).
  return fronts.some((f) => !view.diplomacy.proposals.some((p) => p.from === view.team && p.to === f.enemy)
    && (!f.imposed_on || empireMembers(view, f.enemy).some((p) => p.alive && p.is_human)));
}

/**
 * A city an enemy can strike next turn that the player has not opened this turn (user, 2026-10-08:
 * "a city under attack is never a surprise"). Opening the city, from This Turn, the banner or the
 * Cities list, answers it; it stays in This Turn and on the map while the siege lasts. When armies occupy every city you
 * own and an order could still save you, that comes first (#4448).
 */
function siegeDecisions(view: PlayerView, seen: { turn: number; cities: number[] } | undefined): PendingDecision[] {
  const opened = seen?.turn === view.turn ? seen.cities : [];
  const held = lastCitiesOccupied(view);
  const last = held.length ? lastCityWarning(view, held) : null;
  const occupied: PendingDecision[] = last && !opened.includes(last.city.id) && canSaveLastCity(view, held)
    ? [{ kind: 'siege', id: last.city.id, occupied: true, label: `${last.title}. ${last.danger}` }] : [];
  return [...occupied, ...citiesUnderAttack(view, null)
    .filter((a) => a.kind === 'attack' && a.attackers.length > 0 && !opened.includes(a.cityId))
    .map((a): PendingDecision => ({ kind: 'siege', id: a.cityId, label: `${a.name} is under attack: ${a.forecast.text.charAt(0).toLowerCase()}${a.forecast.text.slice(1)}` }))];
}

/**
 * An incoming offer as a pending decision (the turn button and the advisor's "Answer this first"):
 * named by its kind, with any Gold it carries from the viewer's side.
 */
export function offerDecisionLabel(view: PlayerView, p: PeaceProposal): string {
  const g = goldForViewer(view, p);
  const gold = g > 0 ? ` · pays ${g} Gold` : g < 0 ? ` · asks ${-g} Gold` : '';
  if (p.kind === 'Alliance') return `Alliance offer from ${withThe(teamName(view, proposalCounterparty(view, p, view.team)))}${gold} · answer by turn ${p.respond_by}`;
  if (p.kind === 'OpenBorders') return `Open Borders with ${withThe(teamName(view, proposalCounterparty(view, p, view.team)))}: your units may enter each other’s land${gold} · answer by turn ${p.respond_by}`;
  if (p.kind === 'Trade') return `Trade offer with ${withThe(teamName(view, proposalCounterparty(view, p, view.team)))}${gold} · answer by turn ${p.respond_by}`;
  return `${actHeadline(view, p) ?? peaceScope(view, p).title}${gold} · answer by turn ${p.respond_by}`;
}

/** The tree opens on the first possible route. Only an accepted start answers the choice.
 * A refused route may have no legal city until next turn, so don't insist on it. */
export function missionDecision(view: PlayerView, orders: readonly Order[], valid: readonly Order[]): Extract<PendingDecision, { kind: 'mission' }> | null {
  const chapter = view.mission_choice;
  if (!chapter || view.finished || view.continued_after_victory || view.observer) return null;
  if (valid.some((o) => o.type === 'PursueMission' && o.chapter === chapter && o.city !== null)) return null;
  const start = standingView(view);
  for (const m of start.missions ?? []) {
    if (m.player !== view.me || m.chapter !== chapter || m.status !== 'available') continue;
    const refused = missionOrder(orders, m);
    if (refused && refused.city !== null) continue;
    const slot = { chapter, route: m.route };
    if (cityChoices(start, { ...slot, view: m, state: m.status }, valid).some((c) => !c.blocker)) {
      return { kind: 'mission', slot, label: `Choose a mission for the ${ageName(eraName(chapter))}` };
    }
  }
  return null;
}

/** The cycle and End Turn review share one list. Invalid orders never hide a decision. */
export function pendingDecisions(view: PlayerView, orders: Order[], errors: OrderError[] = [], local?: { humans: number[]; orders: Order[][]; errors: OrderError[][]; siegeSeen?: Record<number, { turn: number; cities: number[] }>; airHeld?: Record<number, Hold>; forgeAsked?: AskedForges; seat?: number; report?: LocalReport; selection?: { kind: string; id?: number } | null }): PendingDecision[] {
  const healed = healedUnits(view, local);
  if (view.finished || view.players.find((p) => p.id === view.me)?.alive === false) return [];
  const valid = acceptedOrders(orders, errors);
  const mission = missionDecision(view, orders, valid);
  let spent: PendingSpend | undefined;
  const spend = () => (spent ??= pendingSpend(view, valid));
  const failedActions = new Map<number, OrderError>();
  for (const error of errors) {
    const order = orders[error.index];
    if (order && 'unit' in order && UNIT_ACTIONS.has(order.type)) failedActions.set(order.unit, error);
  }
  const units = unitsNeedingOrders(view, valid, failedActions);
  const idleCityDecisions: PendingDecision[] = idleCitiesNeedingProduction(view, valid)
    .sort((a, b) => a.id - b.id)
    .flatMap((c): PendingDecision[] => {
      // A build the engine refused leaves the city idle: say why, or the player sees their pick and a prompt that ignores it.
      const refusal = productionRefusal(orders, errors, c.id);
      const refused = (refusal && shortRefusal(refusal)) || undefined;
      const label = refused ? `${c.name}: ${refused}` : cityDecisionLabel(view, c, valid, spend);
      return label ? [{ kind: 'city', id: c.id, label, ...(refused ? { refused } : {}) }] : [];
    });
  const planned = view.diplomacy ? withLocalDiplomacy(view, local?.humans ?? [view.me], local?.orders ?? [valid], local?.errors) : view;
  const plans = view.diplomacy ? planned.diplomacy.queued : [];
  return [
    // Answered, or ended by a queued war or exit toward its sender: no longer a decision.
    ...incomingOffers(view).filter((p) => !offerSettledBy(view, plans, p))
      .sort((a, b) => a.id - b.id).map((p): PendingDecision => ({ kind: 'diplomacy', id: p.id, team: proposalCounterparty(view, p, view.team),
        label: offerDecisionLabel(view, p) })),
    // No answer needed if a declaration, an Alliance exit or an earlier Join makes the call lapse before Join.
    ...incomingCalls(view).filter((c) => !joinLapse(planned, c) && !plans.some((q) => q.order.type === 'RespondToProposal' && q.order.proposal === c.id))
      .sort((a, b) => a.id - b.id).map((c): PendingDecision => ({ kind: 'diplomacy', id: c.id, team: c.ally, call: true,
        label: `Call to arms: ${withThe(teamName(view, c.ally))} ${verbFor(teamName(view, c.ally), 'ask')} you to join ${pluralName(teamName(view, c.ally)) ? 'their' : 'its'} war on ${withThe(teamName(view, c.target))} · answer by turn ${c.respond_by}` })),
    // A rival's broadcast left free technologies to choose: the prompt persists until they are chosen.
    ...siegeDecisions(view, local?.siegeSeen?.[view.me]),
    ...(view.actions?.free_techs && !valid.some((o) => o.type === 'Action' && o.action.action === 'ChooseFreeTechs')
      ? [{ kind: 'freeTechs' as const, label: `Choose ${freeTechTarget(view)} free ${freeTechTarget(view) === 1 ? 'technology' : 'technologies'}` }] : []),
    ...view.units
      .filter((u) => u.owner === view.me && u.promotion_choices != null && !pendingPromoteOrder(valid, u.id))
      .sort((a, b) => a.id - b.id)
      .map((u): PendingDecision => {
        const name = itemName({ kind: 'Unit', unit: u.kind }, view.players.find((p) => p.id === u.owner)?.faction);
        return { kind: 'promotion', id: u.id, label: `Promote ${name}: choose a veteran specialization` };
      }),
    // Aircraft climb their own air ladder, the same free action from the hangar.
    ...(view.aircraft ?? [])
      .filter((a) => a.owner === view.me && a.promotion_choices != null && !pendingPromoteOrder(valid, a.id))
      .sort((a, b) => a.id - b.id)
      .map((a): PendingDecision => {
        const name = itemName({ kind: 'Unit', unit: a.kind }, view.players.find((p) => p.id === a.owner)?.faction);
        return { kind: 'promotion', id: a.id, label: `Promote ${name}: choose an air specialization` };
      }),
    ...[treasuryDecision(view, valid)].filter((d): d is PendingDecision => d !== null),
    // The founding decision is already made: the first playable choice is the capital's build.
    ...(view.turn === 1 ? idleCityDecisions : []),
    ...units.map((u): PendingDecision => {
      const issue = failedActions.get(u.id);
      const unitName = itemName({ kind: 'Unit', unit: u.kind }, view.players.find((p) => p.id === u.owner)?.faction);
      const name = `${unitName} #${u.id}`;
      const fix = issue ? `${unitName}: ${issue.message}${/[.!?]$/.test(issue.message) ? '' : '.'}` : undefined;
      return { kind: 'unit', id: u.id, issue: issue?.message, fix, ...(u.exit_path ? { leaving: true } : {}), ...(healed.has(u.id) && !fix ? { healed: true } : {}),
        label: fix ? `${fix} Change or remove its order.` : u.exit_path ? `${name}: must leave closed land` : `${name}: ${healed.has(u.id) ? 'healed to full, needs orders' : 'needs orders'}` };
    }),
    // A garrison the occupation lock fortified for you asks for orders once when its city is secure.
    ...releasedUnits(view, valid, local)
      .filter((r) => !units.some((u) => u.id === r.unit))
      .map((r): PendingDecision => ({ kind: 'unit', id: r.unit, released: r.city,
        label: `${itemName({ kind: 'Unit', unit: view.units.find((u) => u.id === r.unit)!.kind }, view.players.find((p) => p.id === view.me)?.faction)} #${r.unit}: ${r.city} is secure, needs orders` })),
    // An aircraft with no order, hold or sleep yet needs orders like any unit, with a target in reach or not.
    ...aircraftNeedingOrders(view, valid, local?.airHeld?.[view.me]).map(({ plane, city, targets }): PendingDecision => {
      const name = itemName({ kind: 'Unit', unit: plane.kind }, view.players.find((p) => p.id === view.me)?.faction);
      const found = `${name} in ${city.name}: ${targets} target${targets === 1 ? '' : 's'}`, stay = isFighter(plane.kind) ? 'establish air superiority' : 'hold';
      return { kind: 'air', id: plane.id, city: city.id,
        label: !targets ? `${name} in ${city.name}: needs orders`
          : hasUnlimitedAirRange(plane.kind) ? `${found} visible, strike or ${stay}`
          : `${found} within ${strikeRange(plane.kind)} tiles, strike or ${stay}` };
    }),
    // Starting a mission can give an idle city its build.
    ...(mission ? [mission] : []),
    ...(view.turn === 1 ? [] : idleCityDecisions),
    // A governor's question joins the cities, and holds the turn only until its city has been opened.
    ...newForgeAsks(view, orders, errors, local?.forgeAsked).map((c): PendingDecision => ({ kind: 'city', id: c.id, asks: true,
      label: `${c.name}: the governor asks to build a ${itemName(FORGE, view.players.find((p) => p.id === view.me)?.faction)}` })),
    ...(!researchChosen(valid, view.research) && view.research.available.length
      ? [{ kind: 'research' as const, label: 'Choose research: the queue is empty' }] : []),
  ];
}

/**
 * The queue's priority classes, lowest first. Units and aircraft share one class, so the queue never leaves an area
 * to finish every land unit before coming back for the planes based there (user, 2026-12-16).
 */
const RANK = { diplomacy: -2, siege: -1.8, goal: -1.6, freeTechs: -1.5, promotion: -1.4, treasury: -1, unit: 0, air: 0, mission: 0.5, city: 1, camp: 1, research: 2 } as const;

/** Whether two decisions are in the same priority class (a unit and an aircraft are). */
export const sameTier = (a: DecisionTarget | null | undefined, b: DecisionTarget | null | undefined) => !!a && !!b && RANK[a.kind] === RANK[b.kind];

/** Where a decision sits on the map: a unit's tile, an aircraft's base city, a city; null for the rest. */
export function decisionHex(view: PlayerView | undefined, d: DecisionTarget | null): Hex | null {
  if (!view || !d) return null;
  if (d.kind === 'unit' || d.kind === 'air' || d.kind === 'promotion') return unitOrPlaneHex(view, d.id);
  if (d.kind === 'city' || d.kind === 'siege') return view.cities.find((c) => c.id === d.id)?.pos ?? null;
  if (d.kind === 'camp') return campHex(view, d.id);
  if (d.kind === 'treasury') return decisionHex(view, d.target);
  return null;
}

/**
 * Whether a decision is made on the close map, so that it leaves the Empire view: orders for a unit or an aircraft, a
 * promotion and a city under attack. Production, research, offers and the treasury open in the view the player is in.
 */
export function needsCloseMap(d: DecisionTarget): boolean {
  if (d.kind === 'treasury') return d.target?.kind === 'unit';
  return d.kind === 'unit' || d.kind === 'air' || d.kind === 'promotion' || d.kind === 'siege';
}

const sameDecision = (a: DecisionTarget, b: DecisionTarget) => a.kind === b.kind && (!('id' in a) || ('id' in b && a.id === b.id));
const spots = (view: PlayerView | undefined, list: PendingDecision[]) => list.map((d) => ({ id: 'id' in d ? d.id : 0, at: decisionHex(view, d), kind: d.kind, d }));
const tierOf = (view: PlayerView | undefined, list: PendingDecision[], rank: number) => spots(view, list.filter((d) => RANK[d.kind] === rank));

/**
 * Where the queue's top priority class picks up from `near` (the selection): the decision after it on the tour if it is
 * one of them, else the one nearest to it, or with nothing selected the start of the sweep.
 */
export function topDecision(list: PendingDecision[], near: DecisionTarget | null, view?: PlayerView): PendingDecision | null {
  if (!list.length) return null;
  const top = tierOf(view, list, RANK[list[0].kind]);
  return sweepNext(top, near ? top.find((s) => sameDecision(s.d, near)) : undefined, decisionHex(view, near), near?.kind)?.d ?? list[0];
}

/**
 * Where the end-turn dialog's primary goes, and so what it is named after (one rule for both): the selection itself
 * while it still waits in the top class (the player was about to leave it unanswered), otherwise `topDecision`.
 */
export function reviewDecision(list: PendingDecision[], selection: DecisionTarget | null, view?: PlayerView): PendingDecision | null {
  if (!list.length) return null;
  const here = selection ? list.find((d) => RANK[d.kind] === RANK[list[0].kind] && sameDecision(d, selection)) : undefined;
  return here ?? topDecision(list, selection, view);
}

/** What Next opens, named before the press: exactly what the store's `nextDecision(wrap)` will open. One rule for every
 * surface that names it: the next decision in the most urgent class, wrapping to the start of that class's sweep. */
export function nextStep(decisions: PendingDecision[], selection: DecisionTarget | null, view: PlayerView): { next: PendingDecision | null; wrap: boolean } {
  const following = nextDecision(decisions, selection, view);
  const wrap = !following?.issue && !sameTier(following, decisions[0]);
  return { next: wrap ? topDecision(decisions, selection, view) : following, wrap };
}

/** Every pending decision in the order the queue visits it: class by class, a broken order first in its class, then the sweep. */
export function queueOrder(list: PendingDecision[], view?: PlayerView): PendingDecision[] {
  const ranks = [...new Set(list.map((d) => RANK[d.kind] as number))].sort((a, b) => a - b);
  return ranks.flatMap((r) => {
    const tier = tierOf(view, list, r);
    return [...tier.filter((s) => s.d.issue), ...sweepOrder(tier.filter((s) => !s.d.issue))].map((s) => s.d);
  });
}

/**
 * The decision after `current`. Urgent classes come first (an offer, a city under attack, a broken order, then goals,
 * promotions and the treasury); within a class the queue sweeps the map (`sweep.ts`): the nearest waiting item to
 * the one just answered, same tile or city first, so two Bombers in one city come back to back. Stepping past an
 * item that still waits follows the class's fixed tour. A finished class hands over to the next one, nearest first.
 */
export function nextDecision(list: PendingDecision[], current: DecisionTarget | null, view?: PlayerView): PendingDecision | null {
  if (!list.length) return null;
  if (list[0].kind === 'diplomacy') return list[0];
  // A city an enemy can strike next turn comes before every routine decision.
  const siege = list.find((d) => d.kind === 'siege');
  if (siege) return siege;
  if (current?.kind === 'unit') {
    const fix = list.find((d) => d.kind === 'unit' && d.id === current.id && d.issue);
    if (fix) return fix;
  }
  // A broken order is the next decision on every surface: it outranks the other units, cities and
  // research (an offer or the treasury, listed first, still come first).
  const broken = list.find((d) => d.issue);
  if (broken && list[0].kind !== 'treasury') return broken;
  if (!current || current.kind === 'mission' || current.kind === 'research' || current.kind === 'treasury' || current.kind === 'freeTechs') return topDecision(list, null, view);
  const from = decisionHex(view, current);
  if (list[0].kind === 'city' && current.kind === 'city' && current.id === list[0].id) {
    return nearest(tierOf(view, list, RANK.unit), from)?.d ?? list.find((d) => d.kind === 'research') ?? list[0];
  }
  const rank = RANK[current.kind];
  const tier = tierOf(view, list, rank);
  const here = tier.find((s) => sameDecision(s.d, current));
  const tour = here ? sweepOrder(tier) : [];
  if (here && tour.indexOf(here) < tour.length - 1) return tour[tour.indexOf(here) + 1].d;
  if (!here && tier.length) return nearest(tier, from, current.kind)!.d;
  // This class is done: the next class, nearest first; past the last, back to the top class.
  const later = Object.values(RANK).filter((r) => r > rank && list.some((d) => RANK[d.kind] === r)).sort((a, b) => a - b)[0];
  return later !== undefined ? nearest(tierOf(view, list, later), from)!.d : topDecision(list, current, view);
}
