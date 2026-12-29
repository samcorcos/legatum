// Deals (core rules 61, `GameSetup::deals`): Gold in Peace, Alliance and Open Borders offers,
// Gold gifts to any met empire not at War, and Open Borders. Pure helpers for the diplomacy
// panel and the report; nothing here works out a rule the core does not state.
import { isNoGoldPlayer } from './data';
import { empireMembers } from './empires';
import { STRATEGIC_RESOURCES, withThe } from './resources';
import { goldAfterPurchases } from './ui/productionPurchases';
import { upperFirst, verbFor } from './plural';
import type { ActiveGptDeal, ActiveResourceDeal, GameAction, Order, PeaceProposal, PlayerId, PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from './types';

/** Core `diplomacy::MAX_DEAL_GOLD`: an offer carries at most this much Gold either way. */
export const MAX_DEAL_GOLD = 999;
/** Core `diplomacy::MAX_DEAL_GPT`: an offer carries at most this much Gold/turn either way. */
export const MAX_DEAL_GPT = 999;
export const MAX_DEAL_FOOD = 999;
export const FOOD_DEAL_TURNS = 30;
/** Core `diplomacy::LEASE_RENEWAL_WINDOW`: strategic leases with at most this many turns left can be renewed atomically. */
export const LEASE_RENEWAL_WINDOW = 5;
export const ROAD_REQUIRED = 'Trade requires a road connection that avoids enemy territory';

/** The seller sees their own limit for each road network. A buyer never sees a rival's harvest. */
export function foodCapacity(view: PlayerView, partners: readonly { id: PlayerId }[]): number {
  return Math.min(MAX_DEAL_FOOD, Math.max(0, ...partners.map((p) =>
    view.diplomacy.exportable_food?.find(([id]) => id === p.id)?.[1] ?? 0)));
}

export function roadTo(view: PlayerView, team: TeamId): boolean {
  const partners = view.diplomacy.commercial_partners;
  return !partners || view.players.some((p) => p.team === team && p.alive && partners.includes(p.id));
}

/** A contract can outlast its road. State the agreed amount without claiming delivery. */
function agreementLine(sender: string, terms: string, turns: number): string {
  return `${sender} agreed to send ${terms} (${turns} ${turns === 1 ? 'turn' : 'turns'} left).`;
}

export function activeTradeLines(view: PlayerView, team: TeamId) {
  return [...activeGptDealsWith(view, team), ...activeResourceDealsWith(view, team)].map((deal) => {
    const sending = view.players.find((p) => p.id === deal.from)?.team === view.team;
    const sender = !sending ? 'They' : deal.from === view.me ? 'You' : 'Your teammate';
    const kind = 'gold_per_turn' in deal ? 'gpt' : 'resource';
    const terms = 'gold_per_turn' in deal ? `${deal.gold_per_turn} Gold a turn` : `${deal.amount} ${deal.resource}`;
    const renewable = !('gold_per_turn' in deal) && !sending && deal.to === view.me && deal.turns_left > 0 && deal.turns_left <= LEASE_RENEWAL_WINDOW
      ? { resource: deal.resource, amount: deal.amount, turnsLeft: deal.turns_left }
      : undefined;
    return { sending, kind, text: agreementLine(sender, terms, deal.turns_left), renewable };
  });
}

/** Present actual net delivery separately if a road is cut or the harvest falls short. */
export function activeFoodLines(view: PlayerView, team: TeamId): string[] {
  const lines: string[] = [];
  for (const { id } of empireMembers(view, team)) {
    const contracts = (view.diplomacy.food_deals ?? []).filter((f) =>
      (f.from === id && f.to === view.me) || (f.to === id && f.from === view.me));
    if (!contracts.length) continue;
    let agreed = 0;
    for (const f of contracts) {
      const sending = f.from === view.me;
      agreed += sending ? -f.food_per_turn : f.food_per_turn;
      lines.push(agreementLine(sending ? 'You' : 'They', `${f.food_per_turn} Food a turn`, f.turns_left));
    }
    const net = (view.diplomacy.effective_food_transfers ?? []).reduce((sum, [p, delta]) => p === id ? sum + delta : sum, 0);
    if (net !== agreed) lines.push(`This turn: ${net > 0 ? '+' : ''}${net} Food.`);
  }
  return lines;
}

/** Core `diplomacy::MAX_DEAL_RESOURCE`: an offer leases at most this many units of a resource either way. */
export const MAX_DEAL_RESOURCE = 99;
/** Core `data::GPT_DEAL_TURNS`: active GPT deals last 30 turns. */
export const GPT_DEAL_TURNS = 30;
/** When a gift arrives, in one wording for the panel and the Guide (plain-language review of PR 184). */
export const GIFT_ARRIVES = 'It arrives next turn, after this turn’s purchases.';

/** The stepper's step for lump-sum Gold. */
export const DEAL_GOLD_STEP = 10;
/** The stepper's step for Gold per turn. */
export const DEAL_GPT_STEP = 5;

/** Deals are on in this game (`DiplomacyView.deals`); old saves and simulations have them off. */
export const dealsOn = (view: Pick<PlayerView, 'diplomacy'>): boolean => view.diplomacy?.deals === true;

/** Whether the viewer's team and `team` have Open Borders (`DiplomacyView.open_borders`, lower id first). */
export function bordersOpen(view: Pick<PlayerView, 'diplomacy' | 'team'>, team: TeamId): boolean {
  const [a, b] = view.team < team ? [view.team, team] : [team, view.team];
  return (view.diplomacy?.open_borders ?? []).some(([x, y]) => x === a && y === b);
}

/** Active GPT deals between the viewer's team and `team`. */
export function activeGptDealsWith(view: Pick<PlayerView, 'diplomacy' | 'players' | 'team'>, team: TeamId): ActiveGptDeal[] {
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team;
  return (view.diplomacy?.gpt_deals ?? []).filter((d) => {
    const tf = teamOf(d.from), tt = teamOf(d.to);
    return (tf === view.team && tt === team) || (tf === team && tt === view.team);
  });
}

/** Whole Gold, inside the core's limit. */
export const clampDealGold = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_GOLD, Math.min(MAX_DEAL_GOLD, Math.trunc(n))) : 0;

/** Whole Gold/turn, inside the core's limit. */
export const clampDealGpt = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_GPT, Math.min(MAX_DEAL_GPT, Math.trunc(n))) : 0;

export const clampDealFood = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_FOOD, Math.min(MAX_DEAL_FOOD, Math.trunc(n))) : 0;

/** Whole strategic resource lease units, inside the core's limit. */
export const clampDealResource = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_RESOURCE, Math.min(MAX_DEAL_RESOURCE, Math.trunc(n))) : 0;

/** The order with its deal Gold, Gold/turn, and resource leases: each omitted when 0/empty, as core serializes it. */
export function withDealTerms(order: Order, gold: number, goldPerTurn = 0, resources: readonly ResourceTerm[] = [], foodPerTurn = 0): Order {
  if (order.type !== 'ProposeTreaty') return order;
  const { gold: _old, gold_per_turn: _oldGpt, food_per_turn: _oldFood, resources: _oldRes, ...rest } = order;
  const g = clampDealGold(gold);
  const gpt = clampDealGpt(goldPerTurn);
  const food = clampDealFood(foodPerTurn);
  const res = resources
    .map((t) => ({ resource: t.resource, amount: clampDealResource(t.amount) }))
    .filter((t) => t.amount !== 0);
  return {
    ...rest,
    ...(g !== 0 ? { gold: g } : {}),
    ...(gpt !== 0 ? { gold_per_turn: gpt } : {}),
    ...(food !== 0 ? { food_per_turn: food } : {}),
    ...(res.length > 0 ? { resources: res } : {}),
  };
}

/** The treaty as a noun in a sentence: "Peace", "an Alliance", "Open Borders", "a Trade deal". */
export const treatyNoun = (kind: TreatyKind | null | undefined): string =>
  kind === 'Alliance' ? 'an Alliance'
    : kind === 'OpenBorders' ? 'Open Borders'
    : kind === 'Trade' ? 'a Trade deal'
    : 'Peace';

/**
 * Gold already promised by queued orders: gifts, a Tribute (an Age card paid in Gold), offers we pay
 * for (`gold > 0`), and accepting an offer that asks us for Gold. Every Gold forecast takes it off the treasury (UI review of PR 184).
 */
export function promisedGold(view: Pick<PlayerView, 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'city_buys' | 'eras'>>, orders: Order[]): number {
  return orders.reduce((n, o) => {
    if (o.type === 'GiveGold') return n + o.amount;
    if (isAgePayment(o)) {
      const price = view.eras?.find((e) => e.era === o.action.era)?.objectives[0]?.price;
      return n + (price?.price === 'Gold' ? price.amount : 0);
    }
    // Byzantium's city purchase: its price leaves the treasury when the turn ends.
    if (o.type === 'BuyCity') return n + (view.city_buys?.find((b) => b.city === o.city && b.buyer === view.me)?.price ?? 0);
    if (o.type === 'ProposeTreaty') return n + Math.max(0, o.gold ?? 0);
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      return n + (p ? Math.max(0, -goldForViewer(view, p)) : 0);
    }
    return n;
  }, 0);
}

/** An order to pay an Age card. */
const isAgePayment = (o: Order): o is Extract<Order, { type: 'Action' }> & { action: Extract<GameAction, { action: 'PayAgeCard' }> } =>
  o.type === 'Action' && o.action.action === 'PayAgeCard';

/** Gold/turn already promised by queued orders (outgoing GPT offers or accepting incoming GPT demands). */
export function promisedGpt(view: Pick<PlayerView, 'team' | 'diplomacy'>, orders: Order[]): number {
  return orders.reduce((n, o) => {
    if (o.type === 'ProposeTreaty') return n + Math.max(0, o.gold_per_turn ?? 0);
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      return n + (p ? Math.max(0, -gptForViewer(view, p)) : 0);
    }
    return n;
  }, 0);
}

/** The Gold the viewer has free: what this turn's purchases leave, less the Gold queued orders already promise. */
export function freeGold(view: PlayerView, orders: Order[]): number {
  return goldAfterPurchases(view, orders) - promisedGold(view, orders);
}

/** Positive net Gold/turn available for new GPT commitments. */
export function freeGpt(view: PlayerView, orders: Order[]): number {
  // Current income excludes interrupted transfers, but a road reopening restores the debt.
  // The view says which running deals are cut; the known roads can look open or shut either way.
  const blocked = view.diplomacy?.blocked_partners ?? [];
  const suspended = (view.diplomacy?.gpt_deals ?? []).reduce((sum, d) =>
    d.from === view.me && d.turns_left > 0 && blocked.includes(d.to) ? sum + d.gold_per_turn : sum, 0);
  const spare = Math.min(view.economy.gold_per_turn.total - suspended, view.diplomacy?.offer_gpt_cap ?? Infinity);
  return Math.max(0, spare - promisedGpt(view, orders));
}

/** Thousands grouped, as every Gold figure reads ("1,200 Gold"). */
const n = (x: number) => x.toLocaleString('en-US');

export type DealForecast = { tone: 'cost' | 'gain'; text: string; error?: string };

/**
 * The forecast under the Gold field of an offer we are making (pillar 5): who pays, when, and the
 * treasury it comes from. `gold` is from the proposer's side: positive we pay, negative we ask.
 */
export function offerGoldForecast(view: PlayerView, gold: number, orders: Order[]): DealForecast | null {
  const g = clampDealGold(gold);
  if (g === 0) return null;
  const have = freeGold(view, orders);
  if (g > 0) return {
    tone: 'cost', text: `You pay ${n(g)} Gold when they accept.`,
    ...(g > have ? { error: `You have ${n(Math.max(0, have))} Gold, so offer at most ${n(Math.max(0, have))}.` } : {}),
  };
  return { tone: 'gain', text: `They pay you ${n(-g)} Gold when they accept.` };
}

/**
 * The forecast under the Gold/turn field of an offer we are making: who pays, for 30 turns,
 * and whether it fits inside our positive net Gold/turn solvency cap. Over it, only the error says what we can spare.
 */
export function offerGptForecast(view: PlayerView, goldPerTurn: number, orders: Order[]): DealForecast | null {
  const gpt = clampDealGpt(goldPerTurn);
  if (gpt === 0) return null;
  const cap = freeGpt(view, orders);
  const spare = `You have ${cap} Gold a turn to spare.`;
  if (gpt > 0) return {
    tone: 'cost', text: `You pay ${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns (${n(gpt * GPT_DEAL_TURNS)} total).${gpt > cap ? '' : ` ${spare}`}`,
    ...(gpt > cap
      ? {
          error: cap === 0
            ? 'You have no spare Gold income to promise.'
            : `You have ${cap} Gold a turn to spare, so offer at most ${cap}.`,
        }
      : {}),
  };
  return { tone: 'gain', text: `They pay you ${-gpt} Gold a turn for ${GPT_DEAL_TURNS} turns (${n(-gpt * GPT_DEAL_TURNS)} total).` };
}

/** Active strategic resource leases between the viewer's team and `team`. */
export function activeResourceDealsWith(view: Pick<PlayerView, 'diplomacy' | 'players' | 'team'>, team: TeamId): ActiveResourceDeal[] {
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team;
  return (view.diplomacy?.resource_deals ?? []).filter((d) => {
    const tf = teamOf(d.from), tt = teamOf(d.to);
    return (tf === view.team && tt === team) || (tf === team && tt === view.team);
  });
}

function guaranteedRenewalExportCreditForTeam(
  view: Pick<PlayerView, 'diplomacy'> & Partial<Pick<PlayerView, 'players'>>,
  team: TeamId,
  resource: Resource,
): number {
  const living = (view.players ?? []).filter((p) => p.team === team && p.alive);
  if (living.length === 0) return 0;
  let min = Infinity;
  for (const p of living) {
    const credit = view.diplomacy?.renewable_export_credit?.[p.id]?.[resource] ?? 0;
    if (credit < min) min = credit;
  }
  return Number.isFinite(min) ? min : 0;
}

/** Units of `resource` already promised to supply by queued orders (outgoing offers or accepting incoming requests). */
export function promisedResources(
  view: Pick<PlayerView, 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'players'>>,
  orders: readonly Order[],
  resource: Resource,
): number {
  return orders.reduce((n, o) => {
    if (o.type === 'ProposeTreaty') {
      const term = (o.resources ?? []).find((t) => t.resource === resource);
      const offered = Math.max(0, term?.amount ?? 0);
      const credit = view.players ? renewalExportCreditForTeam({ players: view.players, diplomacy: view.diplomacy }, o.to, resource) : 0;
      return n + Math.max(0, offered - credit);
    }
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      if (!p) return n;
      const term = resourcesForViewer(view, p).find((t) => t.resource === resource);
      const needed = Math.max(0, -(term?.amount ?? 0));
      const credit = view.diplomacy?.renewable_export_credit?.[p.proposer]?.[resource] ?? 0;
      return n + Math.max(0, needed - credit);
    }
    return n;
  }, 0);
}

/** Units of `resource` already pledged in open outgoing proposals sent by the viewer (core `available_resource_for_new_deal`). */
export function pendingOutgoingResources(
  view: Pick<PlayerView, 'me' | 'diplomacy'> & Partial<Pick<PlayerView, 'players'>>,
  resource: Resource,
): number {
  return (view.diplomacy?.proposals ?? []).reduce((n, p) => {
    if (p.proposer !== view.me) return n;
    const term = (p.resources ?? []).find((t) => t.resource === resource);
    const offered = Math.max(0, term?.amount ?? 0);
    const credit = guaranteedRenewalExportCreditForTeam(view, p.to, resource);
    return n + Math.max(0, offered - credit);
  }, 0);
}

/** Publicly visible exportable spare supply of `resource` for `playerId`, or undefined if not mutually revealed. */
export function spareSupplyOf(view: Pick<PlayerView, 'diplomacy'>, playerId: PlayerId | undefined, resource: Resource): number | undefined {
  if (playerId === undefined) return undefined;
  return view.diplomacy?.spare_supply?.[playerId]?.[resource];
}

/** Renewal-inclusive exportable spare supply `playerId` can lease to `view.me` (core `renewable_import_spare`). */
export function renewableSpareSupplyOf(view: Pick<PlayerView, 'diplomacy'>, playerId: PlayerId | undefined, resource: Resource): number | undefined {
  if (playerId === undefined) return undefined;
  const renew = view.diplomacy?.renewable_import_spare?.[playerId]?.[resource];
  if (renew !== undefined) return renew;
  return spareSupplyOf(view, playerId, resource);
}

/** Extra export capacity `view.me` unlocks when renewing expiring leases to any member of `team`. */
export function renewalExportCreditForTeam(view: Pick<PlayerView, 'players' | 'diplomacy'>, team: TeamId, resource: Resource): number {
  let best = 0;
  for (const p of view.players) {
    if (p.team !== team || !p.alive) continue;
    const credit = view.diplomacy?.renewable_export_credit?.[p.id]?.[resource] ?? 0;
    if (credit > best) best = credit;
  }
  return best;
}

/** Free exportable units of `resource` the viewer can still lease out this turn after open proposals and queued orders. */
export function freeExportableResource(
  view: Pick<PlayerView, 'me' | 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'players'>>,
  orders: readonly Order[],
  resource: Resource,
): number {
  const spare = spareSupplyOf(view, view.me, resource) ?? 0;
  return Math.max(0, spare - pendingOutgoingResources(view, resource) - promisedResources(view, orders, resource));
}

/**
 * Living members of `team` that individually satisfy core's single-recipient rule for `terms`:
 * the same living member has revealed every resource in `terms`, holds enough public/renewable
 * spare for every requested resource (`amount < 0`), and unlocks enough viewer export capacity
 * (`freeExportableResource + renewable_export_credit[member]`) for every offered resource (`amount > 0`).
 */
export function eligibleTeamRecipients(
  view: Pick<PlayerView, 'players' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'team'>>,
  team: TeamId,
  terms: readonly ResourceTerm[] = [],
  orders: readonly Order[] = [],
): PlayerView['players'][number][] {
  const active = terms.filter((t) => t.amount !== 0);
  return view.players.filter((p) => {
    if (p.team !== team || !p.alive) return false;
    if (view.diplomacy.commercial_partners && !view.diplomacy.commercial_partners.includes(p.id)) return false;
    return active.every((t) => {
      const spare = renewableSpareSupplyOf(view, p.id, t.resource);
      if (spare === undefined) return false;
      if (t.amount < 0) return spare >= -t.amount;
      if (view.me === undefined || view.team === undefined) return true;
      const credit = view.diplomacy?.renewable_export_credit?.[p.id]?.[t.resource] ?? 0;
      const ordinary = freeExportableResource(
        { me: view.me, team: view.team, players: view.players, diplomacy: view.diplomacy },
        orders,
        t.resource,
      );
      return ordinary + credit >= t.amount;
    });
  });
}

/** Ordinary (non-renewal) spare units of `resource` available from `team` among eligible recipients. */
export function theirOrdinaryExportableResource(
  view: Pick<PlayerView, 'players' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'team'>>,
  team: TeamId,
  resource: Resource,
  existingTerms: readonly ResourceTerm[] = [],
  orders: readonly Order[] = [],
): number {
  const candidates = eligibleTeamRecipients(view, team, existingTerms, orders);
  let best = 0;
  for (const p of candidates) {
    const sp = spareSupplyOf(view, p.id, resource);
    if (sp !== undefined && sp > best) best = sp;
  }
  return best;
}

/**
 * Exportable spare units of `resource` available from `team`: the highest public spare (including
 * atomic renewal credit) held by any living member of `team` that is also eligible for
 * `existingTerms` (matching core's single-recipient rule).
 */
export function theirExportableResource(
  view: Pick<PlayerView, 'players' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'team'>>,
  team: TeamId,
  resource: Resource,
  existingTerms: readonly ResourceTerm[] = [],
  orders: readonly Order[] = [],
): number {
  const candidates = eligibleTeamRecipients(view, team, existingTerms, orders);
  let best = 0;
  for (const p of candidates) {
    const sp = renewableSpareSupplyOf(view, p.id, resource);
    if (sp !== undefined && sp > best) best = sp;
  }
  return best;
}

/**
 * Strategic resources mutually revealed with at least one living member of `team` that is also
 * eligible for `existingTerms` (in canonical era order).
 */
export function mutuallyRevealedResources(
  view: Pick<PlayerView, 'players' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'team'>>,
  team: TeamId,
  existingTerms: readonly ResourceTerm[] = [],
  orders: readonly Order[] = [],
): Resource[] {
  const candidates = eligibleTeamRecipients(view, team, existingTerms, orders);
  if (candidates.length === 0) return [];
  return STRATEGIC_RESOURCES.filter((r) => candidates.some((p) => spareSupplyOf(view, p.id, r) !== undefined));
}

/**
 * Forecasts for each strategic resource lease in an offer we are making: who supplies it, for 30 turns,
 * whether it replaces an expiring lease, and whether both sides (including a single living recipient
 * on `team` for bundles) have enough spare supply.
 */
export function offerResourcesForecast(
  view: Pick<PlayerView, 'me' | 'team' | 'players' | 'diplomacy'>,
  team: TeamId,
  resources: readonly ResourceTerm[],
  orders: readonly Order[],
): DealForecast[] {
  const active: ResourceTerm[] = [];
  for (const raw of resources) {
    const amount = clampDealResource(raw.amount);
    if (amount !== 0) active.push({ resource: raw.resource, amount });
  }
  const eligible = eligibleTeamRecipients(view, team, active, orders);
  const out: DealForecast[] = [];
  for (const term of active) {
    const amount = term.amount;
    if (amount > 0) {
      const ordinary = freeExportableResource(view, orders, term.resource);
      const credit = eligible.length === 0
        ? renewalExportCreditForTeam(view, team, term.resource)
        : eligible.reduce((best, p) => Math.max(best, view.diplomacy?.renewable_export_credit?.[p.id]?.[term.resource] ?? 0), 0);
      const cap = ordinary + credit;
      const pending = pendingOutgoingResources(view, term.resource);
      const replaced = amount <= cap && eligible.length > 0 ? Math.max(0, amount - ordinary) : 0;
      const text = replaced > 0 && replaced === amount
        ? `You renew ${amount} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns (replaces their expiring lease; no extra ${term.resource} now).`
        : replaced > 0
          ? `You supply ${amount} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns (${replaced} replaces their expiring lease; +${amount - replaced} new now). You have ${ordinary} ordinary spare and ${credit} renewable.`
          : `You supply ${amount} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns. You have ${cap} spare.`;
      out.push({
        tone: 'cost',
        text,
        ...(amount > cap
          ? {
              error: cap === 0
                ? (pending > 0
                    ? `Your spare ${term.resource} is already pledged in an open offer.`
                    : `You have no spare ${term.resource} to lease.`)
                : `You have ${cap} spare ${term.resource}, so offer at most ${cap}.`,
            }
          : {}),
      });
    } else {
      const want = -amount;
      const theirCap = theirExportableResource(view, team, term.resource);
      let text = `They supply ${want} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns.`;
      if (want <= theirCap && eligible.length > 0) {
        let minRep = Infinity;
        let maxRep = 0;
        for (const p of eligible) {
          const ord = spareSupplyOf(view, p.id, term.resource) ?? 0;
          const rep = Math.max(0, want - ord);
          if (rep < minRep) minRep = rep;
          if (rep > maxRep) maxRep = rep;
        }
        if (minRep === maxRep) {
          if (minRep > 0 && minRep === want) {
            text = `They renew ${want} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns (replaces your expiring lease; no extra ${term.resource} now).`;
          } else if (minRep > 0) {
            text = `They supply ${want} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns (${minRep} replaces your expiring lease; +${want - minRep} new now).`;
          }
        } else {
          text = `They supply ${want} ${term.resource} for ${RESOURCE_DEAL_TURNS} turns (up to ${maxRep} replaces your expiring lease depending on who accepts).`;
        }
      }
      out.push({
        tone: 'gain',
        text,
        ...(want > theirCap
          ? {
              error: theirCap === 0
                ? `They have no spare ${term.resource} to lease.`
                : `They have ${theirCap} spare ${term.resource}, so ask for at most ${theirCap}.`,
            }
          : {}),
      });
    }
  }
  if (active.length > 0 && !out.some((f) => f.error) && eligible.length === 0) {
    out.push({
      tone: 'cost',
      text: 'No single empire on that team can supply all these resources: ask for fewer.',
      error: 'No single empire on that team can supply all these resources: ask for fewer.',
    });
  }
  return out;
}

/** An offer's Gold from the viewer's side: positive the viewer receives it, negative the viewer pays. 0 when none. */
export function goldForViewer(view: Pick<PlayerView, 'team'>, p: Pick<PeaceProposal, 'gold' | 'from'>): number {
  const g = p.gold ?? 0;
  return p.from === view.team ? -g : g;
}

/** Core `data::RESOURCE_DEAL_TURNS`: active strategic resource supply leases last 30 turns. */
export const RESOURCE_DEAL_TURNS = 30;

/** An offer's Gold/turn from the viewer's side: positive the viewer receives it, negative the viewer pays. 0 when none. */
export function gptForViewer(view: Pick<PlayerView, 'team'>, p: Pick<PeaceProposal, 'gold_per_turn' | 'from'>): number {
  const g = p.gold_per_turn ?? 0;
  return p.from === view.team ? -g : g;
}

/** An offer's strategic resource leases from the viewer's side: positive = viewer receives, negative = viewer supplies. */
export function resourcesForViewer(
  view: Pick<PlayerView, 'team'>,
  p: Pick<PeaceProposal, 'resources' | 'from'>,
): { resource: string; amount: number }[] {
  const sign = p.from === view.team ? -1 : 1;
  return (p.resources ?? []).filter((t) => t.amount !== 0).map((t) => ({ resource: t.resource, amount: t.amount * sign }));
}

/** Format non-zero lump-sum Gold, GPT, and/or strategic resource lease terms as a short phrase. */
function formatTerms(lump: number, gpt: number, food: number, resources: { resource: string; amount: number }[] = []): string {
  const parts: string[] = [];
  if (lump > 0) parts.push(`${lump} Gold`);
  if (food > 0) parts.push(`${food} Food a turn for ${FOOD_DEAL_TURNS} turns`);
  if (gpt > 0) parts.push(`${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns`);
  for (const r of resources) {
    if (r.amount > 0) parts.push(`${r.amount} ${r.resource} for ${RESOURCE_DEAL_TURNS} turns`);
  }
  return parts.join(' and ');
}

/**
 * An incoming offer's headline with its Gold, GPT, and/or resource leases: "The Mongols offer Peace and 40 Gold.",
 * "Sparta asks 10 Gold a turn for 30 turns for Peace.", or "Sparta offers 1 Iron for 30 turns for 5 Gold a turn for 30 turns".
 */
export function incomingOfferHeadline(empire: string, p: Pick<PeaceProposal, 'gold' | 'gold_per_turn' | 'food_per_turn' | 'resources' | 'kind'>): string {
  const g = p.gold ?? 0, gpt = p.gold_per_turn ?? 0, what = treatyNoun(p.kind);
  const res = p.resources ?? [];
  const offers = formatTerms(Math.max(0, g), Math.max(0, gpt), p.food_per_turn ?? 0, res.filter((r) => r.amount > 0));
  const asks = formatTerms(Math.max(0, -g), Math.max(0, -gpt), -(p.food_per_turn ?? 0), res.filter((r) => r.amount < 0).map((r) => ({ resource: r.resource, amount: -r.amount })));
  const who = upperFirst(withThe(empire)), offer = verbFor(empire, 'offer'), ask = verbFor(empire, 'ask');
  if (p.kind === 'Trade') {
    if (offers && asks) return `${who} ${offer} ${offers} for ${asks}`;
    if (offers) return `${who} ${offer} ${offers}`;
    if (asks) return `${who} ${ask} ${asks}`;
    return `${who} ${offer} ${what}`;
  }
  if (offers && asks) return `${who} ${offer} ${what} and ${offers} for ${asks}`;
  if (offers) return `${who} ${offer} ${what} and ${offers}`;
  if (asks) return `${who} ${ask} ${asks} for ${what}`;
  return `${who} ${offer} ${what}`;
}

/** A sent offer's Gold/GPT/resource line ("You pay 40 Gold if they accept."), or null without extra terms. */
export function sentOfferGold(p: Pick<PeaceProposal, 'gold' | 'gold_per_turn' | 'food_per_turn' | 'resources'>): string | null {
  const g = p.gold ?? 0, gpt = p.gold_per_turn ?? 0;
  const res = p.resources ?? [];
  const pays = formatTerms(Math.max(0, g), Math.max(0, gpt), p.food_per_turn ?? 0, res.filter((r) => r.amount > 0));
  const asks = formatTerms(Math.max(0, -g), Math.max(0, -gpt), -(p.food_per_turn ?? 0), res.filter((r) => r.amount < 0).map((r) => ({ resource: r.resource, amount: -r.amount })));
  if (pays && asks) return `You pay ${pays} and ask them for ${asks} if they accept.`;
  if (pays) return `You pay ${pays} if they accept.`;
  if (asks) return `You ask them for ${asks}.`;
  return null;
}

/** The player a gift to `team` goes to: its first living member (a gift goes to one empire). */
export function giftRecipient(view: PlayerView, team: TeamId): PlayerId | null {
  return empireMembers(view, team).find((p) => p.alive && !isNoGoldPlayer(view, p.id))?.id ?? null;
}

/** A gift to another team is possible: deals on, met, not at War, and both sides have a Gold-using member (core `gifts::gift_blocker`). */
export function canGiftTo(view: PlayerView, team: TeamId): boolean {
  if (!dealsOn(view) || team === view.team || isNoGoldPlayer(view)) return false;
  if (giftRecipient(view, team) === null) return false;
  const relation = view.diplomacy.relations.find((r) => (r.a === view.team && r.b === team) || (r.b === view.team && r.a === team));
  const met = view.diplomacy.met === undefined || view.diplomacy.met.includes(team);
  return met && !!relation && relation.state !== 'War';
}

/**
 * The queued gifts to `to`: the Gold ordered, and what arrives. Core pays this turn's purchases, an Age card
 * and Buy a city first, then moves gifts in list order, each capped at the Gold left (`gifts::apply_gifts`).
 */
export function queuedGift(view: PlayerView, to: PlayerId, orders: Order[]): { promised: number; arrives: number } {
  const promised = orders.reduce((n, o) => n + (o.type === 'GiveGold' && o.to === to ? o.amount : 0), 0);
  const first = orders.findIndex((o) => o.type === 'GiveGold' && o.to === to);
  const before = orders.filter((o, i) => o.type === 'BuyCity' || isAgePayment(o) || (o.type === 'GiveGold' && i < first));
  return { promised, arrives: Math.min(promised, Math.max(0, goldAfterPurchases(view, orders) - promisedGold(view, before))) };
}

/** Why a queued gift arrives short: the Gold ordered against what is left for it. */
export const giftShort = ({ promised, arrives }: { promised: number; arrives: number }): string => arrives === 0
  ? 'Your other payments go first, so no Gold is left for this gift.'
  : `Your other payments go first, so not all ${n(promised)} Gold arrives.`;

/**
 * The forecast for a gift: what you keep and what the teammate has next turn (before either side's
 * income). Gold already promised in queued orders (gifts, a Tribute, Buy a city, offers you pay for) is not yours to keep.
 */
export function giftForecast(view: PlayerView, to: PlayerId, amount: number, orders: Order[]): { keep: number; theirs: number | null } {
  const keep = freeGold(view, orders) - amount;
  const mate = view.players.find((p) => p.id === to);
  const theirs = typeof mate?.gold === 'number' ? mate.gold + amount : null;
  return { keep, theirs };
}
