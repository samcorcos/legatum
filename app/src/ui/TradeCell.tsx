import { sameDiplomaticAction, treatyLabel } from '../diplomacy';
import { refusalOf } from '../orders';
import { upkeepNote, type TradeRow } from '../quickTrade';
import { withThe } from '../resources';
import { useGame } from '../store';
import type { TeamId, TreatyKind } from '../types';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import { priceSummary } from './dealQuotes';

/**
 * One agreement's price with one empire: a button that opens the deal table at that price when
 * there is something to offer, else the reason in place.
 */
export function TradeCell({ row, kind, empire, onOpenDeal }: {
  row: TradeRow; kind: TreatyKind; empire: string;
  onOpenDeal: (team: TeamId, kind: TreatyKind, gold: number | null) => void;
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
