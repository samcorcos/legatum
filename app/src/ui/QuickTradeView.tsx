import { useEffect, useMemo, useRef, useState } from 'react';
import { aiLevel } from '../aiLevel';
import { bordersOpen, clampDealGold, freeGold, withDealGold } from '../deals';
import { queueDiplomacy, sameDiplomaticAction, treatyLabel } from '../diplomacy';
import { empireMembers, empireTitle } from '../empires';
import { aiDealTarget, ASKING_FOR_PRICE, buildQuickTradeRows, canQuoteDeal, NO_HOST_REPLY, TRADE_TREATIES, type TradeRow, type TradeSide } from '../quickTrade';
import { useGame } from '../store';
import { playerColor } from '../theme';
import { allianceTerms, treatyDefinition } from '../treaties';
import type { DealSuggestion, Order, PlayerView, TeamId, TreatyKind } from '../types';
import { useAdvisor } from './advisorModel';
import { Amount, Amounts } from './Amounts';
import { Icon } from './bits';
import { EmpireMark } from './EmpireIdentity';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { TreatyEmblem } from './ringMedallion';

/**
 * Online games: ask the host once per AI empire, treaty and turn, and show each price as it
 * arrives. Returns undefined in local games (they ask the engine directly) and when the host
 * cannot answer.
 */
function useHostQuotes(view: PlayerView, kind: TreatyKind): ((to: number) => DealSuggestion | null | undefined) | undefined {
  const client = useGame((s) => s.client);
  const online = !!client && typeof client.suggestDealGold !== 'function' && canQuoteDeal(client);
  // A quote, or null when the host did not reply. Keys carry the turn, so old answers never show.
  const [quotes, setQuotes] = useState<ReadonlyMap<string, DealSuggestion | null>>(new Map());
  const asked = useRef(new Set<string>());
  useEffect(() => {
    if (!online || !client?.requestDealGold) return;
    for (const s of view.standings) {
      const to = s.team === view.team ? undefined : aiDealTarget(view, s.team)?.id;
      const k = `${view.turn}:${kind}:${to}`;
      if (to === undefined || asked.current.has(k)) continue;
      asked.current.add(k);
      client.requestDealGold(view.me, to, kind).then(
        (q) => setQuotes((m) => new Map(m).set(k, q)),
        // Forget the ask, so switching treaties and back asks again.
        () => { asked.current.delete(k); setQuotes((m) => new Map(m).set(k, null)); },
      );
    }
  }, [online, client, view, kind]);
  return useMemo(() => (online ? (to: number) => quotes.get(`${view.turn}:${kind}:${to}`) : undefined), [online, quotes, view.turn, kind]);
}

function priceSummary(row: TradeRow, side: TradeSide): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'willing' && row.gold !== null) {
    if (row.gold < 0) {
      return { tone: 'gain', headline: `+${-row.gold} Gold`, detail: 'They pay you' };
    }
    if (row.gold === 0) {
      return { tone: 'free', headline: 'Free', detail: 'No Gold' };
    }
    return { tone: 'cost', headline: `−${row.gold} Gold`, detail: 'You pay' };
  }
  if (row.status === 'unaffordable' && row.gold !== null) {
    return { tone: 'muted', headline: `−${row.gold} Gold`, detail: row.reason ?? 'Not enough Gold' };
  }
  if (row.status === 'wont_pay') {
    return { tone: 'muted', headline: 'Won’t pay Gold', detail: row.reason ?? undefined };
  }
  if (row.status === 'human') {
    return { tone: 'muted', headline: 'Human empire', detail: 'Negotiate directly' };
  }
  if (row.status === 'no_answer') {
    return { tone: 'muted', headline: 'No answer', detail: row.reason ?? undefined };
  }
  if (row.status === 'refused') {
    return { tone: 'muted', headline: 'Refuses', detail: row.reason ?? undefined };
  }
  if (row.status === 'no_quotes' && row.reason === ASKING_FOR_PRICE) {
    return { tone: 'muted', headline: ASKING_FOR_PRICE };
  }
  if (row.status === 'no_quotes' && row.reason === NO_HOST_REPLY) {
    return { tone: 'muted', headline: 'No price yet', detail: NO_HOST_REPLY };
  }
  if (row.status === 'no_quotes') {
    return { tone: 'muted', headline: 'No live quote', detail: row.reason ?? undefined };
  }
  return { tone: 'muted', headline: side === 'sell' ? 'Unavailable' : 'Unavailable', detail: row.reason ?? undefined };
}

function TradeRowItem({
  row,
  side,
  kind,
  view,
  forecastView,
  onOpenDeal,
}: {
  row: TradeRow;
  side: TradeSide;
  kind: TreatyKind;
  view: PlayerView;
  forecastView: PlayerView;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null) => void;
}) {
  const members = empireMembers(view, row.team);
  const leader = members[0];
  const aiMembers = members.filter((p) => !p.is_human);
  const state = row.relation?.state ?? 'War';
  const queued = row.status === 'queued' && !!row.queuedOrder;
  const justQueued = useJustQueued(queued);
  const queuedGold = row.queuedOrder?.type === 'ProposeTreaty' ? row.queuedOrder.gold ?? 0 : 0;
  const price = priceSummary(row, side);
  const isPeace = kind === 'Peace';

  const queueOffer = () => {
    if (!row.action || row.gold === null || !row.canQuickOffer) return;
    if (isPeace) {
      useGame.getState().set({ diplomacyTakeover: { mode: 'terms', team: row.team, gold: clampDealGold(row.gold) } });
      return;
    }
    useGame.getState().editOrders((current) =>
      queueDiplomacy(current, withDealGold(row.action!.order, clampDealGold(row.gold!)), forecastView),
    );
  };

  const cancelQueued = () => {
    if (!row.action) return;
    useGame.getState().editOrders((current) => current.filter((o) => !sameDiplomaticAction(o, row.action!.order)));
  };

  return (
    <li
      className={`trade-row trade-status-${row.status}`}
      data-testid="trade-row"
      data-team={row.team}
      data-status={row.status}
      style={{ ['--empire' as string]: playerColor(leader?.id) }}
    >
      <div className="trade-empire">
        <EmpireMark view={view} team={row.team} size={28} />
        <div className="trade-empire-text">
          <div className="trade-empire-head">
            <strong className="trade-empire-name">{empireTitle(view, row.team)}</strong>
            <span className={`empire-relation ${state.toLowerCase()}`}>
              <TreatyEmblem kind={state} size={14} />
              {state}
            </span>
            {bordersOpen(view, row.team) && (
              <span className="empire-relation open-borders">
                <TreatyEmblem kind="OpenBorders" size={14} />
                Open Borders
              </span>
            )}
          </div>
          {aiMembers.length > 0 && (
            <small className="empire-pick-level">
              {aiMembers.map((p) => (aiMembers.length === 1 ? `AI · ${aiLevel(p)}` : `${p.name}: ${aiLevel(p)}`)).join(' · ')}
            </small>
          )}
          {row.joinWar && (
            <p className="diplomacy-join-war trade-note" data-testid="trade-join-war">
              <Icon name="unit-spearman" size={13} className="ui-mark" /> {row.joinWar}
            </p>
          )}
          {row.replaces && !queued && (
            <p className="diplomacy-replaces trade-note" data-testid="trade-replaces">
              <Icon name="ui-alert" size={12} className="ui-mark" /> {row.replaces}
            </p>
          )}
        </div>
      </div>

      {queued ? (
        <div className="trade-queued-wrap">
          <QueuedDiplomacyLine
            name={`${treatyLabel(kind)} offer`}
            onCancel={cancelQueued}
            testId="trade-queued"
            focus={justQueued}
          >
            <Amounts
              text={`sent when you end the turn.${
                queuedGold > 0
                  ? ` You pay ${queuedGold} Gold if they accept.`
                  : queuedGold < 0
                    ? ` You ask ${-queuedGold} Gold.`
                    : ''
              }`}
            />
          </QueuedDiplomacyLine>
        </div>
      ) : (
        <>
          <div className={`trade-price ${price.tone}`} data-testid="trade-price">
            <span className="trade-price-value">
              <Amounts text={price.headline} />
            </span>
            {price.detail && (
              <span className="trade-price-detail">
                <Amounts text={price.detail} />
              </span>
            )}
          </div>
          <div className="trade-actions">
            {row.canQuickOffer && (
              <button
                type="button"
                className="btn primary trade-offer-btn"
                data-testid="trade-offer"
                onClick={queueOffer}
              >
                {isPeace ? 'Peace talks' : 'Offer'}
              </button>
            )}
            {row.canOpenDeal && (!isPeace || !row.canQuickOffer) && (
              <button
                type="button"
                className="btn quiet trade-open-btn"
                data-testid="trade-open"
                onClick={() => onOpenDeal(row.team, kind, row.status === 'willing' ? row.gold : null)}
              >
                {row.canQuickOffer ? 'Adjust' : 'Open'}
              </button>
            )}
          </div>
        </>
      )}
    </li>
  );
}

export function QuickTradeView({
  view,
  forecastView,
  orders,
  unmetCount,
  onOpenDeal,
}: {
  view: PlayerView;
  forecastView: PlayerView;
  orders: Order[];
  unmetCount: number;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null) => void;
}) {
  const client = useGame((s) => s.client);
  const [side, setSide] = useState<TradeSide>('buy');
  const [kind, setKind] = useState<TreatyKind>('OpenBorders');
  useEffect(() => { useAdvisor.getState().markSeen('quickTrade', view.turn); }, [view.turn]);
  const have = freeGold(view, orders);
  const hostQuote = useHostQuotes(view, kind);
  const rows = useMemo(
    () => buildQuickTradeRows(view, orders, client, side, kind, hostQuote),
    [view, orders, client, side, kind, hostQuote],
  );
  const willingCount = rows.filter((r) => r.status === 'willing').length;
  const queuedCount = rows.filter((r) => r.status === 'queued').length;
  const upkeep = kind === 'Alliance' ? allianceTerms(view.cities.filter((c) => c.owner === view.me).length).upkeep : null;
  const definition = treatyDefinition(kind);

  return (
    <section className="quick-trade" aria-label="Quick Trade" data-testid="quick-trade">
      <div className="trade-toolbar">
        <div className="trade-controls">
          <div className="trade-side-toggle" role="group" aria-label="Trade direction">
            <button
              type="button"
              className={`deal-mode${side === 'buy' ? ' on' : ''}`}
              aria-pressed={side === 'buy'}
              data-testid="trade-side-buy"
              onClick={() => setSide('buy')}
            >
              Buy
            </button>
            <button
              type="button"
              className={`deal-mode${side === 'sell' ? ' on' : ''}`}
              aria-pressed={side === 'sell'}
              data-testid="trade-side-sell"
              onClick={() => setSide('sell')}
            >
              Sell
            </button>
          </div>
          <div className="trade-kind-toggle" role="group" aria-label="Treaty to trade">
            {TRADE_TREATIES.map((t) => (
              <button
                key={t}
                type="button"
                className={`deal-mode trade-kind-btn${kind === t ? ' on' : ''}`}
                aria-pressed={kind === t}
                data-testid={`trade-kind-${t}`}
                onClick={() => setKind(t)}
              >
                <TreatyEmblem kind={t} size={16} />
                <span>{treatyLabel(t)}</span>
              </button>
            ))}
          </div>
        </div>
        <div className="trade-treasury" data-testid="trade-treasury">
          Available: <Amount n={Math.max(0, have)} unit="Gold" />
        </div>
      </div>

      <p className="trade-summary muted">
        <strong>{treatyLabel(kind)}:</strong> {definition}
        {upkeep !== null && <> Upkeep <Amount n={upkeep} unit="Gold" />/turn.</>}
        {' '}
        {side === 'buy'
          ? 'Ranked by lowest Gold cost.'
          : 'Ranked by highest Gold offer.'}
      </p>

      {rows.length === 0 ? (
        <div className="trade-empty" data-testid="trade-empty">
          <p className="muted">No other empires met yet. Explore the map to make contact and open trade.</p>
        </div>
      ) : (
        <>
          {side === 'sell' && willingCount === 0 && queuedCount === 0 && (
            <p className="trade-banner" role="status" data-testid="trade-no-buyers">
              No quoted offers pay Gold for {treatyLabel(kind)} right now.
            </p>
          )}
          <ul className="trade-list" aria-label={`${side === 'buy' ? 'Sellers' : 'Buyers'} for ${treatyLabel(kind)}`}>
            {rows.map((row) => (
              <TradeRowItem
                key={row.team}
                row={row}
                side={side}
                kind={kind}
                view={view}
                forecastView={forecastView}
                onOpenDeal={onOpenDeal}
              />
            ))}
          </ul>
        </>
      )}

      {unmetCount > 0 && (
        <p className="trade-unmet muted" data-testid="trade-unmet">
          <span className="relations-unknown" aria-hidden="true">?</span>
          <span>
            <strong>{unmetCount === 1 ? '1 empire' : `${unmetCount} empires`} not met yet.</strong> Explore to meet them: offers need contact first.
          </span>
        </p>
      )}
    </section>
  );
}
