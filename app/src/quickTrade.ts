// Quick Trade overview model (issue #562): ranks met empires by their AI deal valuation
// (`client.suggestDealGold`) for Buy (lowest cost first) and Sell (highest Gold offer first).
// Reuses core's `view.diplomacy.actions` and the AI's fogged valuation without duplicating rules.
import type { GameClient } from './client';
import { bordersOpen, clampDealGold, freeGold } from './deals';
import { relationWith, sameDiplomaticAction, withoutOrdersTo } from './diplomacy';
import { empireMembers, empireTitle, isTeamAlive } from './empires';
import { hiddenEmpire, OUTSTANDING, pendingOfferReason, replacesText } from './offerStatus';
import type { DealSuggestion, DiplomaticAction, Order, PlayerView, Relation, TeamId, TreatyKind } from './types';

export type TradeSide = 'buy' | 'sell';

/** Online Trade rows while the host's price is on its way, and when it never came. */
export const ASKING_FOR_PRICE = 'Asking for a price…';
export const NO_HOST_REPLY = 'No reply yet.';

/** Currently tradeable treaty items in the engine, in player-facing order. */
export const TRADE_TREATIES: readonly TreatyKind[] = ['OpenBorders', 'Peace', 'Alliance'];

export type TradeRowStatus =
  | 'queued'
  | 'willing'
  | 'wont_pay'
  | 'unaffordable'
  | 'human'
  | 'no_quotes'
  | 'no_answer'
  | 'refused'
  | 'unavailable';

export interface TradeRow {
  team: TeamId;
  relation: Relation | undefined;
  status: TradeRowStatus;
  /** Signed Gold from the player's side: negative = they pay you, 0 = free, positive = you pay them. */
  gold: number | null;
  /** Human-readable explanation when unavailable, refused, or not paying Gold. */
  reason: string | null;
  action: DiplomaticAction | undefined;
  queuedOrder: Order | undefined;
  /** True when one-click Offer (or Peace talks) is immediately actionable. */
  canQuickOffer: boolean;
  /** True when the player can jump to the empire's deal builder to negotiate manually. */
  canOpenDeal: boolean;
  replaces: string | null;
  joinWar: string | null;
}

/**
 * "What would it take?": whether this client can quote an AI's deal price. Local games ask the
 * engine at once (`suggestDealGold`); online games ask the host (`requestDealGold`).
 */
export function canQuoteDeal(client: Pick<GameClient, 'suggestDealGold' | 'requestDealGold' | 'canQuoteDeals'> | null | undefined): boolean {
  if (typeof client?.suggestDealGold === 'function') return true;
  return typeof client?.requestDealGold === 'function' && !!client.canQuoteDeals?.();
}

/**
 * The living AI seat to query for a team's deal valuation, matching `useDealQuote` in `ui/dealQuotes.ts`.
 * Returns undefined if the team has no living members or any living human member.
 */
export function aiDealTarget(view: PlayerView, team: TeamId): PlayerView['players'][number] | undefined {
  const living = empireMembers(view, team).filter((p) => p.alive);
  return living.length > 0 && living.every((p) => !p.is_human) ? living[0] : undefined;
}

/** The treaty offer we could send `team` now, if any. */
export function proposeAction(view: PlayerView, team: TeamId, kind: TreatyKind): DiplomaticAction | undefined {
  return view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === team && a.order.kind === kind);
}

/** The agreement the deal table opens on: the asked one, else the first we can offer. */
export function firstDealKind(view: PlayerView, team: TeamId): TreatyKind | null {
  return TRADE_TREATIES.find((k) => { const a = proposeAction(view, team, k); return !!a && !a.blocked_reason; }) ?? null;
}

export function joinWarText(action: DiplomaticAction | undefined, view: PlayerView): string | null {
  if (!action || action.order.type !== 'ProposeTreaty' || action.order.kind !== 'Alliance') return null;
  const you = [...new Set((action.new_wars ?? []).filter((w) => w.team === view.team).map((w) => w.enemy))];
  if (!you.length) return null;
  return `Joins you to the war against ${you.map((t) => empireTitle(view, t)).join(' and ')}`;
}

/**
 * Why an agreement can't be offered to `team` now, in the player's terms. A treaty that doesn't
 * fit the relation ("Already at Peace.") says so first, before any refusal the core gives.
 */
export function unavailableReason(view: PlayerView, team: TeamId, kind: TreatyKind, relation: Relation | undefined, action: DiplomaticAction | undefined): string {
  const misfit = relationMisfit(view, team, kind, relation);
  if (misfit) return misfit;
  if (action?.blocked_reason) {
    return action.blocked_reason === OUTSTANDING
      ? pendingOfferReason(view, team) ?? action.blocked_reason
      : action.blocked_reason;
  }
  return 'Not available right now.';
}

/** The treaty already holds, or the relation rules it out ("At War — make Peace first."); else null. */
export function relationMisfit(view: PlayerView, team: TeamId, kind: TreatyKind, relation: Relation | undefined): string | null {
  if (kind === 'OpenBorders') {
    if (relation?.state === 'Alliance') return 'Borders are already open through your Alliance.';
    if (bordersOpen(view, team)) return 'Borders are already open.';
    if (relation?.state === 'War') return 'At War — make Peace first.';
  } else if (kind === 'Peace') {
    if (relation?.state === 'Alliance') return 'Already allied.';
    if (relation?.state === 'Peace') return 'Already at Peace.';
  } else if (kind === 'Alliance') {
    if (relation?.state === 'Alliance') return 'Already allied.';
    if (relation?.state === 'War') return 'At War — make Peace first.';
  }
  return null;
}

const BUY_RANK: Record<TradeRowStatus, number> = {
  queued: 0,
  willing: 1,
  unaffordable: 2,
  human: 3,
  no_quotes: 4,
  no_answer: 5,
  refused: 6,
  wont_pay: 7,
  unavailable: 8,
};

const SELL_RANK: Record<TradeRowStatus, number> = {
  queued: 0,
  willing: 1,
  wont_pay: 2,
  human: 3,
  no_quotes: 4,
  no_answer: 5,
  refused: 6,
  unaffordable: 7,
  unavailable: 8,
};

/**
 * Build and rank all met living empires for `kind` in either `buy` (lowest cost first)
 * or `sell` (highest Gold offer first) mode.
 */
export function buildQuickTradeRows(
  view: PlayerView,
  orders: readonly Order[],
  client: Pick<GameClient, 'suggestDealGold'> | null | undefined,
  side: TradeSide,
  kind: TreatyKind,
  /** Online games: the host's quotes so far (undefined = asked, not answered yet; null = no reply). */
  hostQuote?: (to: number) => DealSuggestion | null | undefined,
): TradeRow[] {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team, orders));
  const canQuery = typeof client?.suggestDealGold === 'function' || !!hostQuote;

  const rows: TradeRow[] = metTeams.map((standing) => {
    const team = standing.team;
    const relation = relationWith(view, team);
    const action = view.diplomacy.actions.find(
      (a) => a.order.type === 'ProposeTreaty' && a.order.to === team && a.order.kind === kind,
    );
    const queuedOrder = action
      ? orders.find((o) => sameDiplomaticAction(o, action.order))
      : undefined;

    if (queuedOrder && queuedOrder.type === 'ProposeTreaty') {
      return {
        team,
        relation,
        status: 'queued',
        gold: queuedOrder.gold ?? 0,
        reason: null,
        action,
        queuedOrder,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
        joinWar: joinWarText(action, view),
      };
    }

    if (!action || action.blocked_reason) {
      return {
        team,
        relation,
        status: 'unavailable',
        gold: null,
        reason: unavailableReason(view, team, kind, relation, action),
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
        joinWar: null,
      };
    }

    const replaces = view.finished ? null : replacesText(view, orders, action.order);
    const joinWar = joinWarText(action, view);
    const aiTarget = aiDealTarget(view, team);

    if (!aiTarget) {
      return {
        team,
        relation,
        status: 'human',
        gold: null,
        reason: 'Human empire — negotiate directly.',
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }

    if (!canQuery) {
      return {
        team,
        relation,
        status: 'no_quotes',
        gold: null,
        reason: 'Live quotes unavailable here.',
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }

    const quote = typeof client?.suggestDealGold === 'function'
      ? client.suggestDealGold(view.me, aiTarget.id, kind)
      : hostQuote!(aiTarget.id);
    if (!quote) {
      return {
        team,
        relation,
        status: 'no_quotes',
        gold: null,
        reason: quote === null ? NO_HOST_REPLY : ASKING_FOR_PRICE,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }
    if (quote.no_answer) {
      return {
        team,
        relation,
        status: 'no_answer',
        gold: null,
        reason: 'Would not answer right now.',
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }
    if (!quote.acceptable) {
      return {
        team,
        relation,
        status: 'refused',
        gold: null,
        reason: quote.reason ?? 'Would not accept right now.',
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }

    const gold = clampDealGold(quote.gold);
    if (side === 'sell') {
      if (gold < 0) {
        return {
          team,
          relation,
          status: 'willing',
          gold,
          reason: null,
          action,
          queuedOrder: undefined,
          canQuickOffer: !view.finished,
          canOpenDeal: !view.finished,
          replaces,
          joinWar,
        };
      }
      return {
        team,
        relation,
        status: 'wont_pay',
        gold,
        reason: gold === 0 ? 'Accepts for free.' : `Asks ${gold} Gold.`,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }

    // Buy mode: any acceptable deal, flagging when treasury falls short.
    // `queueDiplomacy` replaces any queued diplomatic order to the same team, so exclude its Gold commitment.
    const have = freeGold(view, withoutOrdersTo(view, orders, team));
    const affordable = gold <= 0 || (quote.affordable && gold <= have);
    if (!affordable) {
      return {
        team,
        relation,
        status: 'unaffordable',
        gold,
        reason: `Need ${gold - Math.max(0, have)} more Gold (you have ${Math.max(0, have)}).`,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: !view.finished,
        replaces,
        joinWar,
      };
    }

    return {
      team,
      relation,
      status: 'willing',
      gold,
      reason: null,
      action,
      queuedOrder: undefined,
      canQuickOffer: !view.finished,
      canOpenDeal: !view.finished,
      replaces,
      joinWar,
    };
  });

  const ranks = side === 'buy' ? BUY_RANK : SELL_RANK;
  return rows.sort((a, b) => {
    const rankDiff = ranks[a.status] - ranks[b.status];
    if (rankDiff !== 0) return rankDiff;
    if (a.gold !== null && b.gold !== null && a.gold !== b.gold) {
      // Lower signed gold is always better for the player:
      // -80 (they pay 80) < -40 (they pay 40) < 0 (free) < 30 (you pay 30) < 60 (you pay 60).
      return a.gold - b.gold;
    }
    return a.team - b.team;
  });
}
