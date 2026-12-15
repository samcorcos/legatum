// Quick deals (the Civ 6 quick-deal mod's idea, in Legatum's look): Treaties grid plus
// Sell and Buy tabs for 30-turn strategic resource leases, sorted best-offer-first with
// Lump Gold or Gold-a-turn payment toggle, 1-click Propose, and Customize in the Deal Table.
import { useEffect, useMemo, useState } from 'react';
import { freeGold, freeGpt, GPT_DEAL_TURNS, RESOURCE_DEAL_TURNS, withDealTerms } from '../deals';
import { queueDiplomacy, sameDiplomaticAction, treatyLabel } from '../diplomacy';
import { empireMembers, empireTitle } from '../empires';
import {
  ASKING_FOR_PRICE,
  buildQuickTradeRows,
  buildResourceTradeRows,
  buyableResources,
  NO_HOST_REPLY,
  sellableResources,
  TRADE_TREATIES,
  type PaymentMode,
  type ResourceTradeRow,
  type TradeRow,
} from '../quickTrade';
import { useGame } from '../store';
import { playerColor } from '../theme';
import type { DealSuggestion, Order, PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from '../types';
import { useAdvisor } from './advisorModel';
import { Amount, Amounts } from './Amounts';
import { useHostQuotes } from './dealQuotes';
import { EmpireMark } from './EmpireIdentity';
import { StarDivider } from './premium';
import { RelationBadge, TreatyEmblem } from './ringMedallion';
import { useCoarsePointer } from './useCoarsePointer';

type QuickDealsTab = 'treaties' | 'sell' | 'buy';

/** A price in a few words, from the player's side, and its tone. */
export function priceSummary(row: TradeRow): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'willing' && row.gold !== null) {
    if (row.gold < 0) return { tone: 'gain', headline: `+${-row.gold} Gold`, detail: 'They pay you' };
    if (row.gold === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
    return { tone: 'cost', headline: `−${row.gold} Gold`, detail: 'You pay' };
  }
  if (row.status === 'queued') return { tone: 'muted', headline: 'Offer queued', detail: 'Sent when you end the turn' };
  if (row.status === 'unaffordable' && row.gold !== null) return { tone: 'muted', headline: `−${row.gold} Gold`, detail: row.reason ?? 'Not enough Gold' };
  if (row.status === 'wont_pay') return { tone: 'muted', headline: 'Won’t pay Gold', detail: row.reason ?? undefined };
  if (row.status === 'human') return { tone: 'muted', headline: 'Human player', detail: 'Make a deal to ask' };
  if (row.status === 'no_answer') return { tone: 'muted', headline: 'No answer', detail: row.reason ?? undefined };
  if (row.status === 'refused') {
    const detail = row.reason && row.reason !== 'Would not accept right now.' ? row.reason : undefined;
    return { tone: 'muted', headline: 'Refuses', detail };
  }
  if (row.status === 'no_quotes' && row.reason === ASKING_FOR_PRICE) return { tone: 'muted', headline: ASKING_FOR_PRICE };
  if (row.status === 'no_quotes' && row.reason === NO_HOST_REPLY) return { tone: 'muted', headline: 'No price yet', detail: NO_HOST_REPLY };
  if (row.status === 'no_quotes') return { tone: 'muted', headline: 'No price', detail: row.reason ?? undefined };
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/** Price summary for a 30-turn strategic resource offer (Lump Gold or Gold a turn). */
function resourcePriceSummary(row: ResourceTradeRow): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'queued') {
    const g = row.gold ?? 0;
    const gpt = row.gpt ?? 0;
    const parts: string[] = [];
    if (g < 0) parts.push(`+${-g} Gold`);
    else if (g > 0) parts.push(`−${g} Gold`);
    if (gpt < 0) parts.push(`+${-gpt} Gold/turn`);
    else if (gpt > 0) parts.push(`−${gpt} Gold/turn`);
    return { tone: 'muted', headline: 'Offer queued', detail: parts.length ? parts.join(' · ') : 'Sent when you end the turn' };
  }
  if (row.status === 'willing') {
    if (row.paymentMode === 'gpt' && row.gpt !== null) {
      if (row.gpt < 0) return { tone: 'gain', headline: `+${-row.gpt} Gold/turn`, detail: `${-row.gpt * GPT_DEAL_TURNS} Gold over ${GPT_DEAL_TURNS} turns` };
      if (row.gpt === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
      return { tone: 'cost', headline: `−${row.gpt} Gold/turn`, detail: `${row.gpt * GPT_DEAL_TURNS} Gold over ${GPT_DEAL_TURNS} turns` };
    }
    if (row.gold !== null) {
      if (row.gold < 0) return { tone: 'gain', headline: `+${-row.gold} Gold`, detail: 'They pay you on acceptance' };
      if (row.gold === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
      return { tone: 'cost', headline: `−${row.gold} Gold`, detail: 'You pay on acceptance' };
    }
  }
  if (row.status === 'unaffordable') {
    return {
      tone: 'muted',
      headline: row.paymentMode === 'lump' && row.gold !== null ? `−${row.gold} Gold` : 'Cannot afford',
      detail: row.reason ?? undefined,
    };
  }
  if (row.status === 'wont_pay') {
    const headline = row.paymentMode === 'gpt' ? 'Won’t pay Gold/turn' : 'Won’t pay Gold';
    const detail = row.gold && row.gold > 0 ? row.reason ?? undefined : undefined;
    return { tone: 'muted', headline, detail };
  }
  if (row.status === 'human') return { tone: 'muted', headline: 'Human player', detail: 'Customize to propose' };
  if (row.status === 'no_answer') return { tone: 'muted', headline: 'No answer', detail: row.reason ?? undefined };
  if (row.status === 'refused') return { tone: 'muted', headline: 'Not interested', detail: row.reason ?? undefined };
  if (row.status === 'no_quotes') return { tone: 'muted', headline: 'No quote', detail: row.reason ?? undefined };
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/**
 * One agreement's price with one empire: a button that opens the deal table at that price when
 * there is something to offer, else the reason in place. The leader screen and Quick deals share it.
 */
export function TradeCell({ row, kind, empire, onOpenDeal }: {
  row: TradeRow; kind: TreatyKind; empire: string;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[]) => void;
}) {
  const price = priceSummary(row);
  if (row.status === 'queued' && row.action) {
    const cancel = () => useGame.getState().editOrders((current) => current.filter((o) => !sameDiplomaticAction(o, row.action!.order)));
    return <span className="trade-cell queued" data-testid="trade-cell" data-status="queued">
      <span className="trade-cell-value"><span className="trade-check" aria-hidden="true">✓</span> {price.headline}</span>
      <button type="button" className="trade-cancel" aria-label={`Cancel the ${treatyLabel(kind)} offer to ${empire}`} onClick={cancel}>Cancel</button>
    </span>;
  }
  // A refusal or a lapse is said in place: a button would only open a deal they turn down.
  const open = (row.canOpenDeal || row.canQuickOffer) && row.status !== 'refused' && row.status !== 'no_answer';
  const detail = price.detail ? <span className="trade-cell-detail"><Amounts text={price.detail} /></span> : null;
  if (!open) {
    return <span className={`trade-cell ${price.tone}`} data-testid="trade-cell" data-status={row.status}>
      <span className="trade-cell-value"><Amounts text={price.headline} /></span>{detail}
    </span>;
  }
  return <button type="button" className={`trade-cell trade-cell-btn ${price.tone}`} data-testid="trade-cell" data-status={row.status}
    aria-label={`${treatyLabel(kind)}: ${price.headline}${price.detail ? `, ${price.detail.replace(/\.$/, '')}` : ''}. Open the deal`}
    onClick={() => onOpenDeal(row.team, kind, row.status === 'willing' ? row.gold : null)}>
    <span className="trade-cell-value"><Amounts text={price.headline} /></span>{detail}
  </button>;
}

/** Every agreement's row for each met empire, asking online hosts once per agreement. */
export function useTradeRows(view: PlayerView, orders: Order[]): Map<TreatyKind, TradeRow[]> {
  const client = useGame((s) => s.client);
  const quotes: Partial<Record<TreatyKind, ((to: number) => DealSuggestion | null | undefined) | undefined>> = {
    OpenBorders: useHostQuotes(view, 'OpenBorders'),
    Peace: useHostQuotes(view, 'Peace'),
    Alliance: useHostQuotes(view, 'Alliance'),
  };
  return useMemo(
    () => new Map(TRADE_TREATIES.map((k) => [k, buildQuickTradeRows(view, orders, client, 'buy', k, quotes[k])])),
    [view, orders, client, quotes.OpenBorders, quotes.Peace, quotes.Alliance],
  );
}

/** Sell / Buy strategic resource panel inside Quick Deals. */
function ResourceTradeSection({
  view,
  orders,
  side,
  paymentMode,
  onPaymentMode,
  onOpenDeal,
}: {
  view: PlayerView;
  orders: Order[];
  side: 'sell' | 'buy';
  paymentMode: PaymentMode;
  onPaymentMode: (m: PaymentMode) => void;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[]) => void;
}) {
  const client = useGame((s) => s.client);
  const sellable = useMemo(() => sellableResources(view, orders), [view, orders]);
  const buyable = useMemo(() => buyableResources(view, orders), [view, orders]);
  const items = side === 'sell' ? sellable.map((x) => x.resource) : buyable.map((x) => x.resource);
  const [picked, setPicked] = useState<Resource | null>(null);
  const activeResource: Resource | null = picked && items.includes(picked) ? picked : (items[0] ?? null);

  const rows = useMemo(
    () => (activeResource ? buildResourceTradeRows(view, orders, client, side, activeResource, paymentMode) : []),
    [view, orders, client, side, activeResource, paymentMode],
  );

  if (!activeResource) {
    return (
      <div className="trade-empty" data-testid={`trade-${side}-empty`}>
        <p className="muted">
          {side === 'sell'
            ? 'You have no spare strategic resources to lease right now. Connect extra Iron, Niter, Coal, or Oil deposits beyond what your units use.'
            : 'No met empires have spare strategic resources to lease right now.'}
        </p>
      </div>
    );
  }

  const sign = side === 'sell' ? 1 : -1;
  const quickPropose = (row: ResourceTradeRow) => {
    if (!row.action || !row.canQuickOffer) return;
    const order = withDealTerms(
      row.action.order,
      row.gold ?? 0,
      row.gpt ?? 0,
      [{ resource: row.resource, amount: sign }],
    );
    useGame.getState().editOrders((current) => queueDiplomacy(current, order, view));
  };
  const cancelQueued = (row: ResourceTradeRow) => {
    if (!row.queuedOrder) return;
    useGame.getState().editOrders((current) => current.filter((o) => o !== row.queuedOrder));
  };
  const openCustom = (row: ResourceTradeRow) => {
    onOpenDeal(
      row.team,
      'Trade',
      row.status === 'willing' ? (row.gold ?? 0) : 0,
      row.status === 'willing' ? (row.gpt ?? 0) : 0,
      [{ resource: row.resource, amount: sign }],
    );
  };

  return (
    <div className="trade-res-wrap" data-testid={`trade-${side}-panel`}>
      <div className="trade-res-controls">
        <div className="trade-res-pills" role="group" aria-label={side === 'sell' ? 'Your spare strategic resources' : 'Available strategic resources'}>
          {side === 'sell'
            ? sellable.map((item) => (
                <button
                  key={item.resource}
                  type="button"
                  className={`trade-res-pill${activeResource === item.resource ? ' on' : ''}`}
                  aria-pressed={activeResource === item.resource}
                  data-testid={`trade-res-${item.resource.toLowerCase()}`}
                  onClick={() => setPicked(item.resource)}
                >
                  <strong>{item.resource}</strong>
                  <span className="trade-res-count">{item.free}/{item.spare} spare</span>
                </button>
              ))
            : buyable.map((item) => (
                <button
                  key={item.resource}
                  type="button"
                  className={`trade-res-pill${activeResource === item.resource ? ' on' : ''}`}
                  aria-pressed={activeResource === item.resource}
                  data-testid={`trade-res-${item.resource.toLowerCase()}`}
                  onClick={() => setPicked(item.resource)}
                >
                  <strong>{item.resource}</strong>
                  <span className="trade-res-count">{item.totalSpare} across {item.sellerCount} {item.sellerCount === 1 ? 'empire' : 'empires'}</span>
                </button>
              ))}
        </div>
        <div className="trade-pay-toggle" role="group" aria-label="Payment form">
          <button
            type="button"
            className={`trade-pay-btn${paymentMode === 'lump' ? ' on' : ''}`}
            aria-pressed={paymentMode === 'lump'}
            data-testid="trade-pay-lump"
            onClick={() => onPaymentMode('lump')}
          >
            Lump Gold
          </button>
          <button
            type="button"
            className={`trade-pay-btn${paymentMode === 'gpt' ? ' on' : ''}`}
            aria-pressed={paymentMode === 'gpt'}
            data-testid="trade-pay-gpt"
            onClick={() => onPaymentMode('gpt')}
          >
            Gold/turn ({GPT_DEAL_TURNS}t)
          </button>
        </div>
      </div>

      <p className="trade-res-hint muted">
        {side === 'sell'
          ? `Lease 1 ${activeResource} for ${RESOURCE_DEAL_TURNS} turns — sorted by highest offer first.`
          : `Lease 1 ${activeResource} for ${RESOURCE_DEAL_TURNS} turns — sorted by lowest price first.`}
      </p>

      {rows.length === 0 ? (
        <div className="trade-empty" data-testid="trade-res-empty">
          <p className="muted">No met empires available for {activeResource} right now.</p>
        </div>
      ) : (
        <div className="trade-scroll" role="region" aria-label={`${side === 'sell' ? 'Sell' : 'Buy'} ${activeResource} offers`} tabIndex={0}>
          <table className="trade-grid trade-res-grid">
            <thead>
              <tr>
                <th scope="col">Empire</th>
                <th scope="col">{side === 'sell' ? 'Their offer' : 'Price'}</th>
                <th scope="col">Action</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const state = row.relation?.state ?? 'War';
                const empire = empireTitle(view, row.team);
                const price = resourcePriceSummary(row);
                return (
                  <tr
                    key={row.team}
                    data-testid="trade-res-row"
                    data-team={row.team}
                    data-status={row.status}
                    style={{ ['--empire' as string]: playerColor(empireMembers(view, row.team)[0]?.id) }}
                  >
                    <th scope="row">
                      <span className="trade-empire">
                        <EmpireMark view={view} team={row.team} size={26} />
                        <span className="trade-empire-text">
                          <strong>{empire}</strong>
                          <span className="trade-empire-meta">
                            <RelationBadge kind={state} size={13} />
                            {side === 'buy' && row.theirSpare > 0 && (
                              <small className="trade-spare-tag">{row.theirSpare} spare {row.resource}</small>
                            )}
                          </span>
                        </span>
                      </span>
                    </th>
                    <td>
                      <span className={`trade-cell ${price.tone}`} data-testid="trade-res-price" data-status={row.status}>
                        <span className="trade-cell-value"><Amounts text={price.headline} /></span>
                        {price.detail && <span className="trade-cell-detail"><Amounts text={price.detail} /></span>}
                      </span>
                    </td>
                    <td>
                      <div className="trade-res-actions">
                        {row.status === 'queued' ? (
                          <span className="trade-cell queued" data-testid="trade-res-queued">
                            <span className="trade-cell-value"><span className="trade-check" aria-hidden="true">✓</span> Queued</span>
                            <button
                              type="button"
                              className="trade-cancel"
                              aria-label={`Cancel ${row.resource} trade offer to ${empire}`}
                              onClick={() => cancelQueued(row)}
                            >
                              Cancel
                            </button>
                          </span>
                        ) : (
                          <>
                            {row.canQuickOffer && (
                              <button
                                type="button"
                                className="btn primary trade-propose-btn"
                                data-testid="trade-res-propose"
                                aria-label={`${side === 'sell' ? 'Sell' : 'Buy'} 1 ${row.resource} ${side === 'sell' ? 'to' : 'from'} ${empire} for ${price.headline}`}
                                onClick={() => quickPropose(row)}
                              >
                                Propose
                              </button>
                            )}
                            {row.canOpenDeal && row.status !== 'refused' && row.status !== 'no_answer' && (
                              <button
                                type="button"
                                className="btn quiet trade-customize-btn"
                                data-testid="trade-res-customize"
                                aria-label={`Customize ${row.resource} trade with ${empire}`}
                                onClick={() => openCustom(row)}
                              >
                                Customize
                              </button>
                            )}
                          </>
                        )}
                      </div>
                      {row.replaces && <p className="trade-note" data-testid="trade-res-replaces">{row.replaces}</p>}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

export function QuickTradeView({ view, orders, unmetCount, onOpenDeal }: {
  view: PlayerView;
  orders: Order[];
  unmetCount: number;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[]) => void;
}) {
  useEffect(() => { useAdvisor.getState().markSeen('quickTrade', view.turn); }, [view.turn]);
  const touch = useCoarsePointer();
  const [subTab, setSubTab] = useState<QuickDealsTab>('treaties');
  const [paymentMode, setPaymentMode] = useState<PaymentMode>('lump');
  const rows = useTradeRows(view, orders);
  const sellableCount = useMemo(() => sellableResources(view, orders).length, [view, orders]);
  const buyableCount = useMemo(() => buyableResources(view, orders).length, [view, orders]);

  // Empires in the rivals table's order (VP), one row each.
  const firstTreaty = TRADE_TREATIES[0];
  const teams = (firstTreaty ? rows.get(firstTreaty) ?? [] : []).map((r) => r.team)
    .sort((a, b) => view.standings.findIndex((s) => s.team === a) - view.standings.findIndex((s) => s.team === b));
  const cell = (team: TeamId, kind: TreatyKind) => rows.get(kind)?.find((r) => r.team === team);

  return <section className="quick-trade" aria-label="Quick deals" data-testid="quick-trade">
    <div className="trade-toolbar">
      <div className="trade-subtabs" role="tablist" aria-label="Quick deals sections">
        <button
          type="button"
          role="tab"
          aria-selected={subTab === 'treaties'}
          className={`trade-subtab${subTab === 'treaties' ? ' on' : ''}`}
          data-testid="quick-deals-tab-treaties"
          onClick={() => setSubTab('treaties')}
        >
          Treaties
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === 'sell'}
          className={`trade-subtab${subTab === 'sell' ? ' on' : ''}`}
          data-testid="quick-deals-tab-sell"
          onClick={() => setSubTab('sell')}
        >
          Sell{sellableCount > 0 && <span className="trade-tab-badge">{sellableCount}</span>}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === 'buy'}
          className={`trade-subtab${subTab === 'buy' ? ' on' : ''}`}
          data-testid="quick-deals-tab-buy"
          onClick={() => setSubTab('buy')}
        >
          Buy{buyableCount > 0 && <span className="trade-tab-badge">{buyableCount}</span>}
        </button>
      </div>
      <div className="trade-treasury" data-testid="trade-treasury">
        You have <Amount n={Math.max(0, freeGold(view, orders))} unit="Gold" /> · +{freeGpt(view, orders)}/turn
      </div>
    </div>

    {subTab === 'treaties' ? (
      <>
        <p className="trade-summary">Every empire’s price for each agreement this turn. <strong>{touch ? 'Tap' : 'Click'} a price to open that deal.</strong></p>
        <p className="trade-legend muted"><span className="gain">+40 Gold</span> they pay you · <span className="cost">−40 Gold</span> you pay · <span>Free</span> no Gold either way</p>
        {teams.length === 0 ? <div className="trade-empty" data-testid="trade-empty">
          <span className="diplo-empty-emblem" aria-hidden="true">
            <TreatyEmblem kind="OpenBorders" size={38} />
          </span>
          <StarDivider className="diplo-empty-divider" />
          <p className="muted">No other empires met yet. Explore the map to make contact.</p>
        </div> : <div className="trade-scroll" role="region" aria-label="Prices" tabIndex={0}>
          <table className="trade-grid">
            <thead><tr>
              <th scope="col">Empire</th>
              {TRADE_TREATIES.map((k) => <th scope="col" key={k}><span className="trade-head"><TreatyEmblem kind={k} size={16} />{treatyLabel(k)}</span></th>)}
            </tr></thead>
            <tbody>{teams.map((team) => {
              const relation = firstTreaty ? cell(team, firstTreaty)?.relation : undefined;
              const state = relation?.state ?? 'War';
              const joinWar = cell(team, 'Alliance')?.joinWar;
              return <tr key={team} data-testid="trade-row" data-team={team} style={{ ['--empire' as string]: playerColor(empireMembers(view, team)[0]?.id) }}>
                <th scope="row">
                  <span className="trade-empire">
                    <EmpireMark view={view} team={team} size={26} />
                    <span className="trade-empire-text">
                      <strong>{empireTitle(view, team)}</strong>
                      <RelationBadge kind={state} size={13} />
                      {joinWar && <small className="trade-note" data-testid="trade-join-war">Alliance: {joinWar.charAt(0).toLowerCase() + joinWar.slice(1)}</small>}
                    </span>
                  </span>
                </th>
                {TRADE_TREATIES.map((k) => {
                  const row = cell(team, k);
                  return <td key={k}>{row && <TradeCell row={row} kind={k} empire={empireTitle(view, team)} onOpenDeal={onOpenDeal} />}</td>;
                })}
              </tr>;
            })}</tbody>
          </table>
        </div>}
      </>
    ) : (
      <ResourceTradeSection
        view={view}
        orders={orders}
        side={subTab}
        paymentMode={paymentMode}
        onPaymentMode={setPaymentMode}
        onOpenDeal={onOpenDeal}
      />
    )}

    {unmetCount > 0 && <p className="trade-unmet muted" data-testid="trade-unmet">
      <span className="relations-unknown" aria-hidden="true">?</span>
      <span><strong>{unmetCount === 1 ? '1 empire' : `${unmetCount} empires`} not met yet.</strong> Explore to meet them: deals need contact first.</span>
    </p>}
  </section>;
}
