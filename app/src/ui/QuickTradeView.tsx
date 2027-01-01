// Quick deals (the Civ 6 quick-deal mod's idea, in Legatum's look): Treaties grid plus
// Sell and Buy tabs for Food and strategic resources, sorted best-offer-first with
// Lump Gold or Gold-a-turn payment toggle, 1-click Propose, and Customize in the Deal Table.
import { useEffect, useMemo, useState } from 'react';
import { firstResourceAmount, foodCapacity, freeGold, freeGpt, FOOD_DEAL_TURNS, MAX_DEAL_FOOD, MAX_DEAL_RESOURCE, GPT_DEAL_TURNS, ROAD_REQUIRED, withDealTerms } from '../deals';
import { marketPrice } from '../market';
import { queueDiplomacy, sameDiplomaticAction, treatyLabel } from '../diplomacy';
import { empireMembers, empireTitle } from '../empires';
import { withThe } from '../resources';
import {
  ASKING_FOR_PRICE,
  buildResourceTradeRows,
  buyableResources,
  knownResourceDeposits,
  nearestTeamCityHex,
  NO_HOST_REPLY,
  sellableResources,
  tradeStep,
  TRADE_TREATIES,
  upkeepNote,
  tradeTerms,
  type TradeItem,
  type PaymentMode,
  type ResourceTradeRow,
  type TradeRow,
} from '../quickTrade';
import { thousands } from '../score';
import { acceptedOrders, refusalOf } from '../orders';
import { useGame } from '../store';
import { playerColor } from '../theme';
import type { Order, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';
import { useAdvisor } from './advisorModel';
import { GoldStepper } from './GoldStepper';
import { Amount, Amounts } from './Amounts';
import { Icon } from './bits';
import { priceSummary, useHostResourceQuotes, useTradeRows } from './dealQuotes';
import { EmpireMark } from './EmpireIdentity';
import { PortraitRoundel, StarDivider } from './premium';
import { PlayerBadge } from './PlayerBadge';
import { TradeIcon } from './TradeIcon';
import { RelationBadge, TreatyEmblem } from './ringMedallion';
import { useCoarsePointer } from './useCoarsePointer';

export { priceSummary, useTradeRows };

type OpenDeal = (team: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[], food?: number) => void;

function TradePortrait({ view, team }: { view: PlayerView; team: TeamId }) {
  const members = empireMembers(view, team);
  const partner = members[0];
  if (!partner || members.length > 1) return <EmpireMark view={view} team={team} size={32} />;
  return <span className="trade-portrait" aria-hidden="true">
    <PortraitRoundel faction={partner.faction} color={playerColor(partner.id)} size={42} />
    <PlayerBadge id={partner.id} />
  </span>;
}

function TradeTabIcon({ tab }: { tab: 'sell' | 'buy' | 'treaties' }) {
  return <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    strokeWidth="1.7" strokeLinejoin="round" strokeLinecap="round" aria-hidden="true">
    {tab === 'treaties' ? <path d="M5 4a2 2 0 0 0-2 2v3h4M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3h14v3a2 2 0 0 0 2 2M5 4a2 2 0 0 1 2 2v9m4-7h6m-6 3h4" />
      : <><path d="M3 14v6h18v-6M3 14l3-5h1m10 0h1l3 5H3" />
        <path d={tab === 'sell' ? 'M12 11V2m-4 4 4-4 4 4' : 'M12 2v9m-4-4 4 4 4-4'} /></>}
  </svg>;
}

/** Price summary for a 30-turn trade (Lump Gold or Gold a turn). */
function resourcePriceSummary(row: ResourceTradeRow, refused = false): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'queued' && refused) return { tone: 'muted', headline: 'Can’t be sent' };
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
      if (row.gpt < 0) return { tone: 'gain', headline: `+${-row.gpt} Gold/turn`, detail: `${thousands(-row.gpt * GPT_DEAL_TURNS)} Gold over ${GPT_DEAL_TURNS} turns` };
      if (row.gpt === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
      return { tone: 'cost', headline: `−${row.gpt} Gold/turn`, detail: `${thousands(row.gpt * GPT_DEAL_TURNS)} Gold over ${GPT_DEAL_TURNS} turns` };
    }
    if (row.gold !== null) {
      if (row.gold < 0) return { tone: 'gain', headline: `+${thousands(-row.gold)} Gold`, detail: 'They pay you on acceptance' };
      if (row.gold === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
      return { tone: 'cost', headline: `−${thousands(row.gold)} Gold`, detail: 'You pay on acceptance' };
    }
  }
  if (row.status === 'unaffordable') {
    return {
      tone: 'muted',
      headline: row.paymentMode === 'lump' && row.gold !== null ? `−${thousands(row.gold)} Gold` : 'Cannot afford',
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
  if (row.reason === ASKING_FOR_PRICE) return { tone: 'muted', headline: ASKING_FOR_PRICE };
  if (row.reason === NO_HOST_REPLY) return { tone: 'muted', headline: 'No price yet', detail: NO_HOST_REPLY };
  if (row.status === 'no_quotes') return { tone: 'muted', headline: 'No quote', detail: row.reason ?? undefined };
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/**
 * One agreement's price with one empire: a button that opens the deal table at that price when
 * there is something to offer, else the reason in place. The leader screen and Quick deals share it.
 */
export function TradeCell({ row, kind, empire, onOpenDeal }: {
  row: TradeRow; kind: TreatyKind; empire: string;
  onOpenDeal: OpenDeal;
}) {
  const price = priceSummary(row), refused = useGame((s) => refusalOf(s.orders[s.seat], s.errors[s.seat], row.queuedOrder));
  if (row.status === 'queued' && row.action) {
    const cancel = () => useGame.getState().editOrders((current) => current.filter((o) => !sameDiplomaticAction(o, row.action!.order)));
    return <span className={`trade-cell queued${refused ? ' refused' : ''}`} data-testid="trade-cell" data-status="queued">
      <span className="trade-cell-value">{refused ? <><Icon name="ui-alert" size={13} className="ui-mark" /> Can’t be sent</> : <><span className="trade-check" aria-hidden="true">✓</span> {price.headline}</>}</span>
      <button type="button" className="trade-cancel" aria-label={row.reason ? `Cancel: ${row.reason}` : `Cancel the ${treatyLabel(kind)} offer to ${withThe(empire)}`} onClick={cancel}>Cancel</button>
      {refused && <span className="trade-cell-detail" role="alert"><Amounts text={refused} /></span>}
    </span>;
  }
  // A refusal or a lapse is said in place: a button would only open a deal they turn down.
  const open = (row.canOpenDeal || row.canQuickOffer) && row.status !== 'refused' && row.status !== 'no_answer';
  const upkeep = upkeepNote(row);
  const detail = <>
    {price.detail && <span className="trade-cell-detail"><Amounts text={price.detail} /></span>}
    {upkeep && <span className={`trade-cell-detail ${row.gold && !row.waiver ? 'upkeep' : ''}`}><Amounts text={upkeep} /></span>}
  </>;
  if (!open) {
    return <span className={`trade-cell ${price.tone}`} data-testid="trade-cell" data-status={row.status}>
      <span className="trade-cell-value"><Amounts text={price.headline} /></span>{detail}
    </span>;
  }
  return <button type="button" className={`trade-cell trade-cell-btn ${price.tone}`} data-testid="trade-cell" data-status={row.status}
    aria-label={`${treatyLabel(kind)}: ${price.headline}${price.detail ? `, ${price.detail.replace(/\.$/, '')}` : ''}${upkeep ? `. ${upkeep.replace(/\.$/, '')}` : ''}. Open the deal`}
    onClick={() => onOpenDeal(row.team, kind, row.status === 'willing' ? row.gold : null)}>
    <span className="trade-cell-value"><Amounts text={price.headline} /></span>{detail}
  </button>;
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
  onOpenDeal: OpenDeal;
}) {
  const client = useGame((s) => s.client);
  const errors = useGame((s) => s.errors[s.seat]);
  const dealsResource = useGame((s) => s.dealsResource);
  const sellable = useMemo(() => sellableResources(view, acceptedOrders(orders, errors)), [view, orders, errors]);
  const rawBuyable = useMemo(() => buyableResources(view), [view]);
  // Keep an explicit pre-filtered resource (e.g. Find Oil) visible as a pill even when 0 met
  // empires have any to sell, so the player sees Oil's sellers & known map deposits instead of
  // silently landing on Iron.
  const buyable = useMemo(() => {
    if (side !== 'buy' || !dealsResource) return rawBuyable;
    if (rawBuyable.some((x) => x.resource === dealsResource)) return rawBuyable;
    return [{ resource: dealsResource, totalFree: 0, sellerCount: 0 }, ...rawBuyable];
  }, [side, dealsResource, rawBuyable]);
  const items: TradeItem[] = side === 'sell' ? sellable.map((x) => x.resource) : buyable.map((x) => x.resource);
  items.push('Food');
  const [picked, setPicked] = useState<TradeItem | null>(null);
  const preferred = side === 'buy' && dealsResource && items.includes(dealsResource) ? dealsResource : null;
  const activeResource = picked && items.includes(picked) ? picked : (preferred ?? items[0]!);
  const isFood = activeResource === 'Food';
  const limit = isFood ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE;
  // Until the player types an amount: 1 Food a turn, or one build's worth of a material.
  const [typed, setAmount] = useState<string | null>(null);
  const step = tradeStep(activeResource);
  const amount = typed ?? String(side === 'sell' && !isFood ? firstResourceAmount(sellable.find((x) => x.resource === activeResource)!.free) : step);
  const quantity = Number(amount);
  const valid = Number.isInteger(quantity) && quantity > 0 && quantity <= limit;
  const selectResource = (r: TradeItem) => {
    if (r !== activeResource) setAmount(null);
    setPicked(r);
    if (dealsResource && dealsResource !== r) useGame.getState().set({ dealsResource: null });
  };
  const jumpToMap = (hex: { q: number; r: number }) => {
    useGame.getState().set({ diplomacyOpen: false, dealsResource: null });
    useGame.getState().jumpTo(hex, true);
  };
  const knownDeposits = useMemo(
    () => (side === 'buy' && activeResource !== 'Food' ? knownResourceDeposits(view, activeResource) : []),
    [side, activeResource, view],
  );

  const market = valid && activeResource !== 'Food' ? marketPrice(view, activeResource, quantity) : null;
  const hostQuote = useHostResourceQuotes(view, paymentMode === 'gpt', valid ? quantity : 0);
  const rows = useMemo(
    () => (valid ? buildResourceTradeRows(view, orders, client, side, activeResource, paymentMode, hostQuote, quantity, errors) : []),
    [view, orders, errors, client, side, activeResource, paymentMode, hostQuote, valid, quantity],
  );

  // Food on Buy has no public stock count. For every other good, one partner must cover the whole order.
  const max = isFood && side === 'buy' ? limit : Math.min(limit, Math.max(1,
    ...rows.map((row) => side === 'sell' ? row.ourSpare : row.theirSpare)));

  /** Prices are still arriving, so the rows aren't in price order yet. */
  const asking = rows.some((row) => row.reason === ASKING_FOR_PRICE);

  const { resources, food } = tradeTerms(activeResource, side, quantity);
  const verb = side === 'sell' ? 'Sell' : 'Buy';
  const unit = isFood ? 'Food a turn' : activeResource;
  const quickPropose = (row: ResourceTradeRow) => {
    if (!row.action || !row.canQuickOffer) return;
    const order = withDealTerms(
      row.action.order,
      row.gold ?? 0,
      row.gpt ?? 0,
      resources,
      food,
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
      resources,
      food,
    );
  };

  return (
    <div className="trade-res-wrap" data-testid={`trade-${side}-panel`}>
      <div className="trade-res-pills" role="group" aria-label={`Goods to ${side}`}>
        {items.map((item) => {
          const sale = sellable.find((x) => x.resource === item);
          const buy = buyable.find((x) => x.resource === item);
          const hint = side === 'sell' && sale ? `${sale.free} free`
            : side === 'buy' && buy ? (buy.sellerCount > 0
              ? `${buy.totalFree} across ${buy.sellerCount} ${buy.sellerCount === 1 ? 'empire' : 'empires'}`
              : 'None for sale') : null;
          return <button key={item} type="button" className={`trade-res-pill${activeResource === item ? ' on' : ''}`}
            aria-pressed={activeResource === item} data-testid={`trade-res-${item.toLowerCase()}`} onClick={() => selectResource(item)}>
            <TradeIcon item={item} size={40} />
            <span className="trade-item-name"><strong>{item}</strong>
              <span className="trade-res-count">{hint ?? 'Per turn'}</span>
            </span>
          </button>;
        })}
      </div>

      <div className="trade-quantity">
        <div className="trade-res-hint">
          <strong>{verb}</strong>
          <GoldStepper showIcon={false} value={amount} onChange={setAmount} max={max} step={step} label={`${unit} to ${side}`}
            resource={isFood ? undefined : activeResource} food={isFood} />
          <span>{unit}{isFood && ` for ${FOOD_DEAL_TURNS} turns`}</span>
          {valid && !asking && <span className="sr-only">sorted by {side === 'sell' ? 'highest offer' : 'lowest price'} first</span>}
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

      {market && <p className="trade-market" data-testid="trade-market"><Amounts text={`World market price for ${thousands(quantity)} ${activeResource}: ${market.buy === null ? '' : `buy for ${thousands(market.buy)} Gold, `}sell for ${thousands(market.sell)} Gold.`} /></p>}

      {!valid ? <p role="alert">Enter a whole number from 1 to {limit}.</p> : rows.length === 0 ? (
        <div className="trade-empty" data-testid="trade-res-empty">
          <p className="muted">No met empires available for {activeResource} right now.</p>
        </div>
      ) : (
        <div className="trade-scroll" role="region" aria-label={`${side === 'sell' ? 'Sell' : 'Buy'} ${activeResource} offers`} tabIndex={0}>
          <table className="trade-grid trade-res-grid">
            <thead>
              <tr>
                <th scope="col">Empire</th>
                <th scope="col">{side === 'sell' ? 'Their offer' : 'Price'}
                  {!asking && <span className="trade-sort">{side === 'sell' ? 'Highest first' : 'Lowest first'}</span>}
                </th>
                <th scope="col">Action</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const state = row.relation?.state ?? 'War';
                const empire = empireTitle(view, row.team);
                const refused = refusalOf(orders, errors, row.queuedOrder), price = resourcePriceSummary(row, !!refused);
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
                        <TradePortrait view={view} team={row.team} />
                        <span className="trade-empire-text">
                          <strong>{empire}</strong>
                          <span className="trade-empire-meta">
                            <RelationBadge kind={state} size={13} />
                            {isFood && side === 'sell' && row.ourSpare >= quantity && !refused && (
                              <small className="trade-spare-tag">You can send up to {row.ourSpare} Food a turn</small>
                            )}
                            {side === 'buy' && row.theirSpare > 0 && <small className="trade-spare-tag">{row.theirSpare} {row.resource} free</small>}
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
                        {row.queuedQuantity !== null && (
                          <span className="trade-cell queued" data-testid="trade-res-queued">
                            <span className="trade-cell-value">{!refused && <><span className="trade-check" aria-hidden="true">✓</span> Queued · </>}{row.queuedQuantity} {unit}</span>
                            <button
                              type="button"
                              className="trade-cancel"
                              aria-label={`Cancel ${row.resource} trade offer to ${withThe(empire)}`}
                              onClick={() => cancelQueued(row)}
                            >
                              Cancel
                            </button>
                          </span>
                        )}
                        {row.status !== 'queued' && (
                          <>
                            {row.canQuickOffer && (
                              <button
                                type="button"
                                className="btn primary trade-propose-btn"
                                data-testid="trade-res-propose"
                                aria-label={`${verb} ${quantity} ${unit} ${side === 'sell' ? 'to' : 'from'} ${withThe(empire)} for ${price.headline}`}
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
                                aria-label={`Customize ${row.resource} trade with ${withThe(empire)}`}
                                onClick={() => openCustom(row)}
                              >
                                Customize
                              </button>
                            )}
                            {side === 'buy' && row.status === 'unavailable' && row.reason === ROAD_REQUIRED && (() => {
                              const targetHex = nearestTeamCityHex(view, row.team);
                              return targetHex ? (
                                <button
                                  type="button"
                                  className="btn quiet trade-show-road-btn"
                                  data-testid="trade-res-show-road"
                                  onClick={() => jumpToMap(targetHex)}
                                >
                                  Show on map
                                </button>
                              ) : null;
                            })()}
                          </>
                        )}
                      </div>
                      {refused && <p className="trade-note cost" role="alert">{refused}</p>}
                      {row.replaces && <p className="trade-note" data-testid="trade-res-replaces">{row.replaces}</p>}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {side === 'buy' && knownDeposits.length > 0 && (
        <section className="trade-known-deposits" aria-label={`Known ${activeResource} deposits`} data-testid="trade-known-deposits">
          <h4 className="diplomacy-section">Known {activeResource} deposits on the map</h4>
          <ul className="trade-deposits-list">
            {knownDeposits.map((d) => (
              <li key={`${d.at.q},${d.at.r}`} className="trade-deposit-row" data-testid="trade-deposit-row">
                <span>
                  <strong>{d.ownerLabel}</strong>
                  {d.distance !== null && <> · {d.distance} {d.distance === 1 ? 'tile' : 'tiles'} away</>}
                  {d.improved ? ' · improved' : ' · unimproved'}
                </span>
                <button type="button" className="link" data-testid="trade-deposit-show" onClick={() => jumpToMap(d.at)}>
                  Show on map
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

export function QuickTradeView({ view, orders, unmetCount, onOpenDeal }: {
  view: PlayerView;
  orders: Order[];
  unmetCount: number;
  onOpenDeal: OpenDeal;
}) {
  useEffect(() => { useAdvisor.getState().markSeen('quickTrade', view.turn); }, [view.turn]);
  const touch = useCoarsePointer();
  const subTab = useGame((s) => s.dealsTab);
  const setSubTab = (dealsTab: typeof subTab) => useGame.getState().set({ dealsTab, ...(dealsTab !== 'buy' ? { dealsResource: null } : {}) });
  const [paymentMode, setPaymentMode] = useState<PaymentMode>('lump');
  const errors = useGame((s) => s.errors[s.seat]), live = useMemo(() => acceptedOrders(orders, errors), [orders, errors]);
  const rows = useTradeRows(view, orders);
  const sellableCount = useMemo(() => sellableResources(view, live).length + Number(foodCapacity(view, view.players) > 0), [view, live]);
  const buyableCount = useMemo(() => buyableResources(view).length + 1, [view]);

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
          <TradeTabIcon tab="treaties" />Treaties
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === 'sell'}
          className={`trade-subtab${subTab === 'sell' ? ' on' : ''}`}
          data-testid="quick-deals-tab-sell"
          onClick={() => setSubTab('sell')}
        >
          <TradeTabIcon tab="sell" />Sell{sellableCount > 0 && <span className="trade-tab-badge">{sellableCount}</span>}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === 'buy'}
          className={`trade-subtab${subTab === 'buy' ? ' on' : ''}`}
          data-testid="quick-deals-tab-buy"
          onClick={() => setSubTab('buy')}
        >
          <TradeTabIcon tab="buy" />Buy{buyableCount > 0 && <span className="trade-tab-badge">{buyableCount}</span>}
        </button>
      </div>
      <div className="trade-treasury" data-testid="trade-treasury">
        <TradeIcon item="Gold" size={32} />You have <Amount n={Math.max(0, freeGold(view, live))} unit="Gold" /> · +{freeGpt(view, live)}/turn
      </div>
    </div>

    {subTab === 'treaties' ? (
      <>
        <p className="trade-summary">Available prices for each agreement this turn. <strong>{touch ? 'Tap' : 'Click'} a price to open that deal.</strong></p>
        <p className="trade-legend muted"><span className="gain"><Amounts text="+40 Gold" /></span> they pay you · <span className="cost"><Amounts text="−40 Gold" /></span> you pay · <span>Free</span> no Gold either way</p>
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
                    <TradePortrait view={view} team={team} />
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
        key={subTab}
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
