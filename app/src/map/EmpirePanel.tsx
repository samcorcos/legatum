// The side panel of the Empire view (issue 4798). Its section buttons show only what works; Overview is the first.
// This Turn is part of it here, and the turn button keeps its place below (`ui/SeatBar.tsx`).
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { isNoGoldPlayer } from '../data';
import { goldNextTurn, goldParts, materialRow, needRows, offersWaiting } from '../empireOverview';
import { needyCities } from '../empireCities';
import { lastCitiesOccupied } from '../limitedWars';
import { goldLedger } from '../market';
import { acceptedOrders } from '../orders';
import { lostSeatToOpen } from '../onlineSeats';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { Order, OrderError, PlayerView } from '../types';
import { BreakdownTable, Icon, signed } from '../ui/bits';
import { FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { PaymentAlerts } from '../ui/PeacePayments';
import { OnlineSeats, TurnMore } from '../ui/SeatBar';
import { SiegeAlerts } from '../ui/SiegeAlerts';
import { chipDetails, shortFor, stockpileChips, SupplyIcon } from '../ui/SupplyChips';
import { Tip } from '../ui/Tip';
import { TradeAlerts } from '../ui/TradeAlerts';
import { LastTurnButton, UrgentNews } from '../ui/TurnReport';
import { useCityAlarms } from '../ui/useCityAlarms';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { VpTrack } from '../ui/VpTrack';
import { SidebarMissions } from '../missions/SidebarMissions';
import { WearyAlerts } from '../ui/WearyAlerts';
import { EmpireCities } from './EmpireCities';
import { openSection, useEmpirePanel, type SectionName } from './empirePanelShown';
import { DiplomacySection, TradeSection } from './EmpireSections';
import { useDecisions } from './useDecisions';

/** What a section's count is worked out from. */
interface Told { view: PlayerView; orders: Order[]; decisions: ReturnType<typeof useDecisions>; alarms: ReturnType<typeof useCityAlarms>; watching: boolean }
/** `count`: how many of the section's rows need the player. */
const SECTIONS: { name: SectionName; Body: (props: { view: PlayerView }) => ReactNode; count?: (told: Told) => number }[] = [
  { name: 'Overview', Body: Overview },
  { name: 'Cities', Body: EmpireCities, count: (t) => needyCities(t.view, t.orders, t.decisions, t.alarms, t.watching) },
  { name: 'Trade', Body: TradeSection },
  { name: 'Diplomacy', Body: DiplomacySection, count: (t) => (t.watching || t.view.finished ? 0 : t.decisions.filter((d) => d.kind === 'diplomacy').length) },
];
const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];

export function EmpirePanel({ view }: { view: PlayerView }) {
  const section = useEmpirePanel((s) => s.section), body = useRef<HTMLDivElement>(null);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, decisions = useDecisions(view), alarms = useCityAlarms();
  const errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS, god = useGame(isGodView);
  const observing = useGame((s) => s.observer.active), watching = useGame(isReadOnlyObserver);
  // Nobody's cities, trade or treaties are open to someone who sees the whole map, as in the top bar.
  const sections = god ? SECTIONS.filter((x) => x.name === 'Overview') : SECTIONS, { name: open, Body } = sections.find((x) => x.name === section) ?? sections[0]!;
  useLayoutEffect(() => { body.current?.scrollTo?.(0, 0); }, [open]);
  const counts = useMemo(() => {
    const told = { view, orders: acceptedOrders(orders, errors), decisions, alarms, watching };
    return new Map(SECTIONS.map((x) => [x.name, x.count?.(told) ?? 0]));
  }, [view, orders, errors, decisions, alarms, watching]);
  return <>
    <nav className="ep-nav" aria-label="Sections">
      {sections.map(({ name }) => { const n = counts.get(name)!; return <button key={name} type="button" data-section={name} aria-current={name === open ? 'page' : undefined} onClick={() => openSection(name)}>{name}{n > 0 && <b className="ep-count" aria-label={`${n} ${n === 1 ? 'needs' : 'need'} you`}>{n}</b>}</button>; })}
    </nav>
    <div ref={body} className="ep-body"><Body view={view} /></div>
    {/* Someone who only watches has it in the turn button's place (`ui/SeatBar.tsx`). */}
    {!observing && <LastTurnButton className="ep-report" />}
  </>;
}

function Overview({ view }: { view: PlayerView }) {
  const watching = useGame(isReadOnlyObserver), god = useGame(isGodView);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const online = useGame((s) => s.client?.kind === 'remote' && !!s.net && !s.observer.active), lostSeat = useGame((s) => s.client?.kind === 'remote' && lostSeatToOpen(s.net));
  const [showOrders, setShowOrders] = useState(false);
  return <>
    <VpTrack inPanel />
    {/* Out of the game, you still see who the turn waits for. */}
    {watching && online && <section aria-label="Room Progress"><h3>Room Progress</h3><OnlineSeats /></section>}
    {!watching && <>
      <UrgentNews />
      <SiegeAlerts />
      <WearyAlerts />
      <TradeAlerts view={view} />
      <PaymentAlerts view={view} />
      <Needs view={view} />
      <SidebarMissions view={view} />
    </>}
    {!god && view.cities.some((c) => c.owner === view.me) && <>
      {!isNoGoldPlayer(view) && <Gold view={view} orders={orders} errors={errors} />}
      <Materials view={view} orders={orders} errors={errors} />
    </>}
    {!watching && <TurnMore view={view} open={lostSeat} showOrders={showOrders} setShowOrders={setShowOrders} />}
  </>;
}

interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[] }

/** What Return and the turn button go through, with a row for each. */
function Needs({ view }: { view: PlayerView }) {
  const list = useDecisions(view), selection = useGame((s) => s.selection);
  const held = useGame((s) => !!s.busy || !!s.ready[s.seat]);
  // A city under attack, or your last one occupied, has its own card above, with the way there.
  const rows = needRows(view, list.filter((d) => d.kind !== 'siege'), selection), alarms = useCityAlarms().length > 0 || lastCitiesOccupied(view).length > 0;
  if (view.finished || (!rows.length && list.length)) return null;
  return <section className="ep-needs" aria-label="Needs you this turn">
    <h3>{rows.length ? 'Needs you this turn' : <><Icon name="ui-check" size={15} className="ui-mark" /> {alarms ? 'Nothing else needs you this turn' : 'Nothing needs you this turn'}</>}</h3>
    {rows.length > 0 && <ul>{rows.map((r) => <li key={r.key} className={r.spare ? 'spare' : undefined}>
      <button type="button" disabled={held} onClick={() => useGame.getState().openDecision(r.decision)}>
        <span><b>{r.title}</b>{r.detail && <small>{r.detail}{r.place && <> <span>{r.place}</span></>}</small>}</span><i aria-hidden="true">›</i>
      </button>
    </li>)}</ul>}
  </section>;
}

function Gold({ view, orders, errors }: Turn) {
  const ledger = goldLedger(view, orders, errors), next = goldNextTurn(view, orders, errors), parts = goldParts(view, ledger);
  const every = `${useCoarsePointer() ? 'Tap' : 'Click'} for every source.`;
  return <section className="ep-gold" aria-label="Gold">
    <h3>
      <Tip content={<BreakdownTable b={ledger} title="Gold per turn" />} summary={`${parts.map(([label, n]) => `${label} ${signed(n)}`).join(' · ')}. ${every}`}>Gold <span className={ledger.total < 0 ? 'neg' : 'pos'}>{signed(ledger.total)}</span> a turn</Tip>
      <Tip className="ep-next" summary={`Gold next turn: ${thousands(next.total)}. ${every}`} content={<><BreakdownTable b={next} title="Gold next turn" />
        {offersWaiting(orders, errors) && <div className="bd-note">Offers you make this turn are not counted until they are answered.</div>}
        <div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}>Next turn <b className={next.total < 0 ? 'neg' : undefined}>{next.total < 0 ? signed(next.total) : thousands(next.total)}</b></Tip>
    </h3>
    <p className="ep-parts">{parts.map(([label, n]) => <span key={label}>{label} <b className={n < 0 ? 'neg' : undefined}>{signed(n)}</b></span>)}</p>
  </section>;
}

function Materials({ view, orders, errors }: Turn) {
  const chips = stockpileChips(view, orders, errors);
  if (!chips.length) return null;
  const tip = (n: number) => (n ? signed(n) : '–');
  return <section className="ep-materials" aria-label="Materials">
    <table>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Free</th><th scope="col">A turn</th><th scope="col">Trades</th><th scope="col">Next turn</th><th aria-hidden="true" /></tr></thead>
      <tbody>{chips.map((c) => {
        const m = materialRow(view, orders, errors, c.kind), lacks = shortFor(view, orders, errors, c.kind), short = Math.max(0, ...lacks.map((l) => l.short));
        return <tr key={c.kind} className={c.blocked ? 'short' : undefined} data-material={c.kind}>
          <th scope="row"><Tip rich placement="left" summary={c.summary}
            content={<>{lacks.length > 0 && <ul className="ep-lacks">{lacks.map((l, i) => <li key={`${i}-${l.what}`}>{l.what} · needs {l.needs} {c.kind}, {l.short} short</li>)}</ul>}{chipDetails(c)}</>}><SupplyIcon resource={c.kind} size={16} />{c.kind}{c.blocked && (short ? <b>{short} short</b> : <Icon name="ui-alert" size={13} className="ui-mark" label={`Not enough ${c.kind}`} />)}</Tip></th>
          <td>{thousands(m.now)}</td><td>{tip(m.income)}</td><td>{tip(m.trades)}</td><td><b>{thousands(m.next)}</b></td><td className="ep-go" aria-hidden="true">›</td>
        </tr>;
      })}</tbody>
    </table>
  </section>;
}
