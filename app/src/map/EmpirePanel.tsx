// The side panel of the Empire view (issue 4798). Its section buttons show only what works; Overview is the first.
// This Turn is part of it here, and the turn button keeps its place below (`ui/SeatBar.tsx`).
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { isNoGoldPlayer } from '../data';
import { goldNextTurn, goldParts, materialRow, uncounted } from '../empireOverview';
import { waitingUnits } from '../empireArmy';
import { needyCities } from '../empireCities';
import { goldLedger } from '../market';
import { acceptedOrders } from '../orders';
import { lostSeatToOpen } from '../onlineSeats';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { Order, OrderError, PlayerView } from '../types';
import { BreakdownTable, Icon, signed } from '../ui/bits';
import { Kbd } from '../ui/index';
import { FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { PaymentAlerts } from '../ui/PeacePayments';
import { OnlineSeats, TurnMore } from '../ui/SeatBar';
import { SiegeAlerts } from '../ui/SiegeAlerts';
import { chipDetails, shortFor, stockpileChips, SupplyIcon, useIdle } from '../ui/SupplyChips';
import { Tip } from '../ui/Tip';
import { TradeAlerts } from '../ui/TradeAlerts';
import { LastTurnButton, UrgentNews } from '../ui/TurnReport';
import { useCityAlarms } from '../ui/useCityAlarms';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { VpTrack } from '../ui/VpTrack';
import { ImposeAlerts, QueuedWars } from '../ui/WarPeaceAlerts';
import { SidebarMissions } from '../missions/SidebarMissions';
import { WearyAlerts } from '../ui/WearyAlerts';
import { EmpireArmy } from './EmpireArmy';
import { EmpireCities } from './EmpireCities';
import { Needs } from './EmpireNeeds';
import { openPanel, openSection, SECTION_NAMES, sectionsNow, useEmpirePanel, type SectionName } from './empirePanelShown';
import { DiplomacySection, TradeSection } from './EmpireSections';
import { useDecisions } from './useDecisions';

/** What a section's count is worked out from. */
interface Told { view: PlayerView; orders: Order[]; decisions: ReturnType<typeof useDecisions>; alarms: ReturnType<typeof useCityAlarms>; watching: boolean }
/** `count`: how many of the section's rows need the player. */
const SECTION: Record<SectionName, { Body: (props: { view: PlayerView }) => ReactNode; count?: (told: Told) => number }> = {
  Overview: { Body: Overview },
  Cities: { Body: EmpireCities, count: (t) => needyCities(t.view, t.orders, t.decisions, t.alarms, t.watching) },
  Army: { Body: EmpireArmy, count: (t) => (t.watching ? 0 : waitingUnits(t.decisions)) },
  Trade: { Body: TradeSection },
  Diplomacy: { Body: DiplomacySection, count: (t) => (t.watching || t.view.finished ? 0 : t.decisions.filter((d) => d.kind === 'diplomacy').length) },
};
const SECTIONS = SECTION_NAMES.map((name) => ({ name, ...SECTION[name] }));
const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];

export function EmpirePanel({ view, mode = 'workspace', only, onClose }: { view: PlayerView; /** Full-screen workspace with top navigation, or the Empire map's 352 px Overview column with launch buttons. */ mode?: 'workspace' | 'overview'; /** The sections it has now. */ only?: () => readonly SectionName[]; /** In the workspace it can be closed. */ onClose?: () => void }) {
  const section = useEmpirePanel((s) => s.section), body = useRef<HTMLDivElement>(null);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, decisions = useDecisions(view), alarms = useCityAlarms();
  const errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS, god = useGame(isGodView);
  const observing = useGame((s) => s.observer.active), watching = useGame(isReadOnlyObserver);
  const sections = (only?.() ?? sectionsNow(god)).map((name) => ({ name, ...SECTION[name] }));
  const overviewOnly = mode === 'overview';
  const { name: open, Body } = overviewOnly ? { name: 'Overview' as SectionName, Body: Overview } : (sections.find((x) => x.name === section) ?? sections[0] ?? SECTIONS[0]!);
  const launch = sections.filter((s) => s.name !== 'Overview');
  const touch = useCoarsePointer();
  useLayoutEffect(() => { body.current?.scrollTo?.(0, 0); }, [open, overviewOnly]);
  const counts = useMemo(() => {
    const told = { view, orders: acceptedOrders(orders, errors), decisions, alarms, watching };
    return new Map(SECTIONS.map((x) => [x.name, x.count?.(told) ?? 0]));
  }, [view, orders, errors, decisions, alarms, watching]);
  return <>
    {overviewOnly ? <nav className="ep-nav ep-launch" aria-label="Manage empire">
      {launch.map(({ name }) => { const n = counts.get(name)!; return <button key={name} type="button" data-section={name} onClick={() => openPanel(name)}>{name}{n > 0 && <b className="ep-count" aria-label={`${n} ${n === 1 ? 'needs' : 'need'} you`}>{n}</b>}</button>; })}
    </nav> : <nav className="ep-nav" aria-label="Sections">
      {sections.map(({ name }) => { const n = counts.get(name)!; return <button key={name} type="button" data-section={name} aria-current={name === open ? 'page' : undefined} onClick={() => openSection(name)}>{name}{n > 0 && <b className="ep-count" aria-label={`${n} ${n === 1 ? 'needs' : 'need'} you`}>{n}</b>}</button>; })}
      {onClose && <button type="button" className="ep-close" aria-label="Close" title={touch ? undefined : 'Close (Esc)'} onClick={onClose}>{touch ? '×' : <>Close <Kbd>Esc</Kbd></>}</button>}
    </nav>}
    <div ref={body} className="ep-body" data-section={open}><Body view={view} /></div>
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
      <ImposeAlerts view={view} />
      <WearyAlerts />
      <QueuedWars view={view} />
      <TradeAlerts view={view} />
      <PaymentAlerts view={view} />
      <Needs view={view} />
      <SidebarMissions view={view} />
    </>}
    {!god && view.cities.some((c) => c.owner === view.me) && <>
      {!isNoGoldPlayer(view) && <Gold view={view} orders={orders} errors={errors} />}
      <Materials view={view} orders={orders} errors={errors} />
    </>}
    {!god && view.map_expansion && <p className="ep-parts ep-map-reach" data-testid="empire-map-expansion"><span>Map reach <b>{view.map_expansion.radius} tiles</b> beyond borders · +1 in {view.map_expansion.turns_to_next_ring} {view.map_expansion.turns_to_next_ring === 1 ? 'turn' : 'turns'}</span></p>}
    {!watching && <TurnMore view={view} open={lostSeat} showOrders={showOrders} setShowOrders={setShowOrders} />}
  </>;
}

interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[] }

function Gold({ view, orders, errors }: Turn) {
  const ledger = goldLedger(view, orders, errors), next = goldNextTurn(view, orders, errors), parts = goldParts(view, ledger);
  const every = `${useCoarsePointer() ? 'Tap' : 'Click'} for every source.`;
  return <section className="ep-gold" aria-label="Gold">
    <h3>
      <Tip content={<BreakdownTable b={ledger} title="Gold per turn" />} summary={`${parts.map(([label, n]) => `${label} ${signed(n)}`).join(' · ')}. ${every}`}>Gold <span className={ledger.total < 0 ? 'neg' : 'pos'}>{signed(ledger.total)}</span> a turn</Tip>
      <Tip className="ep-next" summary={`Gold next turn: ${thousands(next.total)}. ${every}`} content={<><BreakdownTable b={next} title="Gold next turn" />
        {uncounted(orders, errors) && <div className="bd-note">{uncounted(orders, errors)}</div>}
        <div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}>Next turn <b className={next.total < 0 ? 'neg' : undefined}>{next.total < 0 ? signed(next.total) : thousands(next.total)}</b></Tip>
    </h3>
    <p className="ep-parts">{parts.map(([label, n]) => <span key={label}>{label} <b className={n < 0 ? 'neg' : undefined}>{signed(n)}</b></span>)}</p>
  </section>;
}

function Materials({ view, orders, errors }: Turn) {
  const idle = useIdle(view), chips = stockpileChips(view, orders, errors, idle);
  if (!chips.length) return null;
  const tip = (n: number) => (n ? signed(n) : '–');
  return <section className="ep-materials" aria-label="Materials">
    <table>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Free</th><th scope="col">A turn</th><th scope="col">Trades</th><th scope="col">Next turn</th><th aria-hidden="true" /></tr></thead>
      <tbody>{chips.map((c) => {
        const m = materialRow(view, orders, errors, c.kind), lacks = idle ? [] : shortFor(view, orders, errors, c.kind), short = Math.max(0, ...lacks.map((l) => l.short));
        return <tr key={c.kind} className={c.blocked ? 'short' : undefined} data-material={c.kind}>
          <th scope="row"><Tip rich placement="left" summary={c.summary}
            content={<>{lacks.length > 0 && <ul className="ep-lacks">{lacks.map((l, i) => <li key={`${i}-${l.what}`}>{l.what} · needs {l.needs} {c.kind}, {l.short} short</li>)}</ul>}{chipDetails(c)}</>}><SupplyIcon resource={c.kind} size={16} />{c.kind}{c.blocked && (short ? <b>{short} short</b> : <Icon name="ui-alert" size={13} className="ui-mark" label={`Not enough ${c.kind}`} />)}</Tip></th>
          <td>{thousands(c.free)}</td><td>{tip(m.income)}</td><td>{tip(m.later)}</td><td><b>{thousands(m.next)}</b></td><td className="ep-go" aria-hidden="true">›</td>
        </tr>;
      })}</tbody>
    </table>
  </section>;
}

/** What the player manages there, for the advisor's introduction: the sections after the Overview. */
export const managed = (): string[] => SECTIONS.slice(1).map((s) => s.name.toLowerCase());
