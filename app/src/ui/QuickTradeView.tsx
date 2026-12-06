// Quick deals (the Civ 6 quick-deal mod's idea, in Legatum's look): one grid with every met
// empire's price for each agreement this turn. A price opens the deal table already filled in.
import { useEffect, useMemo } from 'react';
import { freeGold } from '../deals';
import { sameDiplomaticAction, treatyLabel } from '../diplomacy';
import { empireMembers, empireTitle } from '../empires';
import { ASKING_FOR_PRICE, buildQuickTradeRows, NO_HOST_REPLY, TRADE_TREATIES, type TradeRow } from '../quickTrade';
import { useGame } from '../store';
import { playerColor } from '../theme';
import type { DealSuggestion, Order, PlayerView, TeamId, TreatyKind } from '../types';
import { useAdvisor } from './advisorModel';
import { Amount, Amounts } from './Amounts';
import { useHostQuotes } from './dealQuotes';
import { EmpireMark } from './EmpireIdentity';
import { TreatyEmblem } from './ringMedallion';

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
  if (row.status === 'refused') return { tone: 'muted', headline: 'Refuses' };
  if (row.status === 'no_quotes' && row.reason === ASKING_FOR_PRICE) return { tone: 'muted', headline: ASKING_FOR_PRICE };
  if (row.status === 'no_quotes' && row.reason === NO_HOST_REPLY) return { tone: 'muted', headline: 'No price yet', detail: NO_HOST_REPLY };
  if (row.status === 'no_quotes') return { tone: 'muted', headline: 'No price', detail: row.reason ?? undefined };
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/**
 * One agreement's price with one empire: a button that opens the deal table at that price when
 * there is something to offer, else the reason in place. The leader screen and Quick deals share it.
 */
export function TradeCell({ row, kind, empire, onOpenDeal }: {
  row: TradeRow; kind: TreatyKind; empire: string;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null) => void;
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

export function QuickTradeView({ view, orders, unmetCount, onOpenDeal }: {
  view: PlayerView;
  orders: Order[];
  unmetCount: number;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null) => void;
}) {
  useEffect(() => { useAdvisor.getState().markSeen('quickTrade', view.turn); }, [view.turn]);
  const rows = useTradeRows(view, orders);
  // Empires in the rivals table's order (VP), one row each.
  const teams = (rows.get(TRADE_TREATIES[0]) ?? []).map((r) => r.team)
    .sort((a, b) => view.standings.findIndex((s) => s.team === a) - view.standings.findIndex((s) => s.team === b));
  const cell = (team: TeamId, kind: TreatyKind) => rows.get(kind)?.find((r) => r.team === team);

  return <section className="quick-trade" aria-label="Quick deals" data-testid="quick-trade">
    <div className="trade-toolbar">
      <p className="trade-summary">Every empire’s price for each agreement this turn. <strong>Click a price to open that deal.</strong></p>
      <div className="trade-treasury" data-testid="trade-treasury">You have <Amount n={Math.max(0, freeGold(view, orders))} unit="Gold" /></div>
    </div>
    <p className="trade-legend muted"><span className="gain">+40 Gold</span> they pay you · <span className="cost">−40 Gold</span> you pay · <span>Free</span> no Gold either way</p>
    {teams.length === 0 ? <div className="trade-empty" data-testid="trade-empty">
      <p className="muted">No other empires met yet. Explore the map to make contact.</p>
    </div> : <div className="trade-scroll" role="region" aria-label="Prices" tabIndex={0}>
      <table className="trade-grid">
        <thead><tr>
          <th scope="col">Empire</th>
          {TRADE_TREATIES.map((k) => <th scope="col" key={k}><span className="trade-head"><TreatyEmblem kind={k} size={16} />{treatyLabel(k)}</span></th>)}
        </tr></thead>
        <tbody>{teams.map((team) => {
          const relation = cell(team, TRADE_TREATIES[0])?.relation;
          const state = relation?.state ?? 'War';
          const joinWar = cell(team, 'Alliance')?.joinWar;
          return <tr key={team} data-testid="trade-row" data-team={team} style={{ ['--empire' as string]: playerColor(empireMembers(view, team)[0]?.id) }}>
            <th scope="row">
              <span className="trade-empire">
                <EmpireMark view={view} team={team} size={26} />
                <span className="trade-empire-text">
                  <strong>{empireTitle(view, team)}</strong>
                  <span className={`empire-relation ${state.toLowerCase()}`}><TreatyEmblem kind={state} size={13} />{state}</span>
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
    {unmetCount > 0 && <p className="trade-unmet muted" data-testid="trade-unmet">
      <span className="relations-unknown" aria-hidden="true">?</span>
      <span><strong>{unmetCount === 1 ? '1 empire' : `${unmetCount} empires`} not met yet.</strong> Explore to meet them: deals need contact first.</span>
    </p>}
  </section>;
}
