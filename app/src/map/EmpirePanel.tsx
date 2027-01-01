// The side panel of the Empire view (issue 4798). Its section buttons show only what works; Overview is the first.
// This Turn is part of it here, and the turn button keeps its place below (`ui/SeatBar.tsx`).
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { isNoGoldPlayer } from '../data';
import { goldNextTurn, goldParts, materialRow, offersWaiting } from '../empireOverview';
import { waitingUnits } from '../empireArmy';
import { needyCities } from '../empireCities';
import { goldLedger } from '../market';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { CityAlarm } from '../siege';
import type { PendingDecision } from '../turnFlow';
import type { Order, OrderError, PlayerView } from '../types';
import { BreakdownTable, Icon, signed } from '../ui/bits';
import { FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { PaymentAlerts } from '../ui/PeacePayments';
import { TurnMore } from '../ui/SeatBar';
import { SiegeAlerts } from '../ui/SiegeAlerts';
import { chipDetails, shortFor, stockpileChips, SupplyIcon } from '../ui/SupplyChips';
import { Tip } from '../ui/Tip';
import { TradeAlerts } from '../ui/TradeAlerts';
import { LastTurnButton, UrgentNews } from '../ui/TurnReport';
import { useCityAlarms } from '../ui/useCityAlarms';
import { VpTrack } from '../ui/VpTrack';
import { SidebarMissions } from '../missions/SidebarMissions';
import { WearyAlerts } from '../ui/WearyAlerts';
import { EmpireArmy } from './EmpireArmy';
import { EmpireCities } from './EmpireCities';
import { Needs } from './EmpireNeeds';
import { openSection, useEmpirePanel, type SectionName } from './empirePanelShown';
import { useDecisions } from './useDecisions';

interface Waiting { view: PlayerView; orders: Order[]; decisions: PendingDecision[]; alarms: readonly CityAlarm[] }
/** `count`: how many things in it need the player, in red after its name. */
const SECTIONS: { name: SectionName; Body: (props: { view: PlayerView }) => ReactNode; count?: (w: Waiting) => number }[] = [
  { name: 'Overview', Body: Overview },
  { name: 'Cities', Body: EmpireCities, count: (w) => needyCities(w.view, w.orders, w.decisions, w.alarms) },
  { name: 'Army', Body: EmpireArmy, count: (w) => waitingUnits(w.decisions) },
];
const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];

export function EmpirePanel({ view }: { view: PlayerView }) {
  const section = useEmpirePanel((s) => s.section), body = useRef<HTMLDivElement>(null);
  const { name: open, Body } = SECTIONS.find((x) => x.name === section) ?? SECTIONS[0]!;
  useLayoutEffect(() => { body.current?.scrollTo?.(0, 0); }, [open]);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, decisions = useDecisions(view), alarms = useCityAlarms(), watching = useGame(isReadOnlyObserver);
  // Nothing needs someone who only watches.
  const counts = useMemo(() => SECTIONS.map((x) => (watching ? 0 : x.count?.({ view, orders, decisions, alarms }) ?? 0)), [watching, view, orders, decisions, alarms]);
  return <>
    <nav className="ep-nav" aria-label="Sections">
      {SECTIONS.map(({ name }, i) => <button key={name} type="button" aria-current={name === open ? 'page' : undefined} onClick={() => openSection(name)}>{name}{counts[i]! > 0 && <b className="ep-count" aria-label={`${counts[i]} ${counts[i] === 1 ? 'needs' : 'need'} you`}>{counts[i]}</b>}</button>)}
    </nav>
    <div ref={body} className="ep-body"><Body view={view} /></div>
    <LastTurnButton className="ep-report" />
  </>;
}

function Overview({ view }: { view: PlayerView }) {
  const watching = useGame(isReadOnlyObserver), god = useGame(isGodView);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const [showOrders, setShowOrders] = useState(false);
  return <>
    <VpTrack inPanel />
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
    {!watching && <TurnMore view={view} showOrders={showOrders} setShowOrders={setShowOrders} />}
  </>;
}

interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[] }

function Gold({ view, orders, errors }: Turn) {
  const ledger = goldLedger(view, orders, errors), next = goldNextTurn(view, orders, errors);
  return <section className="ep-gold" aria-label="Gold">
    <h3>
      <Tip content={<BreakdownTable b={ledger} title="Gold per turn" />} summary={`Gold: ${signed(ledger.total)} a turn`}>Gold <span className={ledger.total < 0 ? 'neg' : 'pos'}>{signed(ledger.total)}</span> a turn</Tip>
      <Tip className="ep-next" summary={`Gold next turn: ${thousands(next.total)}`} content={<><BreakdownTable b={next} title="Gold next turn" />
        {offersWaiting(orders, errors) && <div className="bd-note">Offers you make this turn are not counted until they are answered.</div>}
        <div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}>Next turn <b className={next.total < 0 ? 'neg' : undefined}>{next.total < 0 ? signed(next.total) : thousands(next.total)}</b></Tip>
    </h3>
    <p className="ep-parts">{goldParts(view, ledger).map(([label, n]) => <span key={label}>{label} <b className={n < 0 ? 'neg' : undefined}>{signed(n)}</b></span>)}</p>
  </section>;
}

function Materials({ view, orders, errors }: Turn) {
  const chips = stockpileChips(view, orders, errors);
  if (!chips.length) return null;
  const tip = (n: number) => (n ? signed(n) : '–');
  return <section className="ep-materials" aria-label="Materials">
    <table>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Now</th><th scope="col">A turn</th><th scope="col">Trades</th><th scope="col">Next turn</th><th aria-hidden="true" /></tr></thead>
      <tbody>{chips.map((c) => {
        const m = materialRow(view, orders, errors, c.kind), lacks = shortFor(view, orders, errors, c.kind), short = Math.max(0, ...lacks.map((l) => l.short));
        return <tr key={c.kind} className={c.blocked ? 'short' : undefined} data-material={c.kind}>
          <th scope="row"><Tip rich placement="left" summary={c.summary}
            content={<>{lacks.length > 0 && <ul className="ep-lacks">{lacks.map((l) => <li key={l.what}>{l.what} · needs {l.needs} {c.kind}, {l.short} short</li>)}</ul>}{chipDetails(c)}</>}><SupplyIcon resource={c.kind} size={16} />{c.kind}{c.blocked && (short ? <b>{short} short</b> : <Icon name="ui-alert" size={13} className="ui-mark" label={`Not enough ${c.kind}`} />)}</Tip></th>
          <td>{thousands(m.now)}</td><td>{tip(m.income)}</td><td>{tip(m.trades)}</td><td><b>{thousands(m.next)}</b></td><td className="ep-go" aria-hidden="true">›</td>
        </tr>;
      })}</tbody>
    </table>
  </section>;
}
