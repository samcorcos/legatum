// The Victory race page (docs/design/phone-native/02-spec.md, section 11): what the race pill opens. One page with a
// three-way control: Race (one row per team, ranked, pips and VP; a holder's countdown in accent; unmet rivals folded
// into one "?" row), Score ledger (one empire per screen, swiped, with a portrait strip as the index) and Quick deals
// (one section per agreement, a row per empire that would agree, its price from your side). A row opens the empire's
// page; a price opens the deal table filled in. The dock holds the one action the race calls for, when there is one.
import { useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { ageCards, priceWords } from '../../../ageCards';
import { recommendedCard } from '../../../pointsAvailable';
import { dealsOn } from '../../../deals';
import { isNoGoldPlayer } from '../../../data';
import { empireTitle, unmetTeam, withDeclaredWars } from '../../../empires';
import { feel } from '../../../feel';
import { incomingCalls, incomingOffers, sameDiplomaticAction, treatyLabel } from '../../../diplomacy';
import { callHeadline, queuedCallText } from '../../../diplomacyTerms';
import { TRADE_TREATIES, type TradeRow } from '../../../quickTrade';
import { holdHeadline, holdWhen, holdWords, rowIsPlural, rowRelation } from '../../../raceView';
import { coalitionLine, coalitionTarget } from '../../../rivalWin';
import { hasCharts } from '../../../postgame';
import { isGodView, isReadOnlyObserver, useGame } from '../../../store';
import { ChartsPage } from '../../moments/GameReportPage';
import type { Order, PlayerView, TeamId, TreatyKind } from '../../../types';
import { HOLD_TURNS } from '../../../victoryHold';
import { buildVpModel, type VpEmpire, type VpModel, type VpRow } from '../../../vpModel';
import { coalitionMove, openDeclareWar, openJoinCoalition, useCoalitionAllies } from '../../../warPrompt';
import { useTradeRows } from '../../../ui/dealQuotes';
import { useAgePay } from '../../../ui/ageCard/payDialog';
import { Icon } from '../../../ui/index';
import { ScoreParts } from '../../../ui/ScoreParts';
import { isScoreGame, ledgerName, ordinal, teamScores, thousands } from '../../../score';
import { RULES } from '../../../data';
import { AnsweredLine, EndedNote, useEnded } from './OfferSheet';
import { DealNotes, DealPrice, PageNav, Portrait, QueuedLine, RelationTag, TreatyMark, VpTrack, useJustQueued } from './parts';
import { possessiveName, upperFirst, verbFor } from '../../../plural';
import { withThe } from '../../../resources';
import { missionsOn } from '../../../missions/model';
import { PhoneMissions } from './PhoneMissions';
import { ledgerEmpires, ledgerRows, quickDealSections, inScoreRaceOrder, raceItems, type DealSection } from './raceRows';

export type RaceTab = 'missions' | 'race' | 'ledger' | 'deals';

/** Open the deal table on `kind` with `team`, at their price when one is known. */
export function openDeal(team: TeamId, kind: TreatyKind | null, gold: number | null = null) {
  useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind, ...(gold !== null ? { gold } : {}) } });
  feel.select();
}

/** Open a met rival's empire page (the Race page stays under it, so back returns here). */
const openEmpire = (team: TeamId) => { useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: team }); feel.select(); };

export function RacePage({ view, tab, onTab, onClose, onAnswer, under }: {
  view: PlayerView; tab: RaceTab; onTab: (t: RaceTab) => void; onClose: () => void;
  /** The sheet under the page, if any: back returns to it, and says so. */
  under?: string;
  /** Open the offer sheet for an offer or a call to arms awaiting your answer. */
  onAnswer: (id: number) => void;
}) {
  // Someone watching AI empires has no side: every empire goes by its name, and there is nothing to deal.
  const watching = useGame((s) => s.observer.active);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  // A War declaration queued this turn names the empire here too, as on the desktop race and Diplomacy (#2805).
  const model = useMemo(() => buildVpModel(watching ? view : withDeclaredWars(view, orders, errors), { neutral: watching }), [view, orders, errors, watching]);
  const mine = model.rows.find((r) => r.isMine);
  const showDeals = !watching && !view.diplomacy.legacy && dealsOn(view);
  const missions = missionsOn(view) && !watching;
  const current: RaceTab = (tab === 'deals' && !showDeals) || (tab === 'missions' && !missions) ? 'race' : tab;
  const [ledgerAt, setLedgerAt] = useState(0);
  const [charts, setCharts] = useState(false);
  const godView = useGame(isGodView);
  const target = mine?.target ?? model.rows[0]?.target ?? 10;
  return <section className="m-rpage" role="dialog" aria-label="Victory race" data-testid="race-page" data-game-overlay="" data-dismissible="victory">
    <PageNav title="Victory race" onBack={onClose} backLabel={under ? `Back to ${under}` : 'Close the Victory race'}
      side={!view.finished && hasCharts(view) && <button type="button" className="m-link" data-testid="race-charts" onClick={() => { setCharts(true); feel.select(); }}>Charts</button>} />
    <div className="m-vr-body">
      {current === 'missions' ? null : isScoreGame(view)
        ? <p className="m-vr-lede">Each VP adds <b>{RULES.blitz.score.Vp}</b> to {watching ? 'an empire’s' : 'your'} score.</p>
        : <p className="m-vr-lede">Hold <b>{target} VP</b> for {HOLD_TURNS} turns to win.</p>}
      <div className="m-seg m-vr-seg" role="tablist" aria-label="Victory race">
        {([...(missions ? [['missions', 'Missions']] : []), ['race', 'Race'], ['ledger', missions ? 'Ledger' : ledgerName(view)], ...(showDeals ? [['deals', missions ? 'Deals' : 'Quick deals']] : [])] as [RaceTab, string][]).map(([id, label]) =>
          <button key={id} type="button" role="tab" aria-selected={current === id} className={current === id ? 'on' : undefined} data-testid={`race-tab-${id}`} data-advisor-target={id === 'deals' ? 'quick-deals' : undefined}
            onClick={() => { onTab(id); feel.select(); }}>{label}</button>)}
      </div>
      {current === 'missions' && <PhoneMissions view={view} />}
      {current === 'race' && <RaceList view={view} model={model} watching={watching} onLedger={(i) => { setLedgerAt(i); onTab('ledger'); }} />}
      {current === 'ledger' && <Ledger view={view} model={model} at={ledgerAt} onAt={setLedgerAt} />}
      {current === 'deals' && <QuickDeals view={view} onAnswer={onAnswer} />}
    </div>
    {current === 'race' && <RaceDock view={view} />}
    {charts && !view.finished && <ChartsPage view={view} neutral={godView} onBack={() => setCharts(false)} />}
  </section>;
}

function RaceList({ view, model, watching, onLedger }: { view: PlayerView; model: VpModel; watching: boolean; onLedger: (i: number) => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const newWars = useGame((s) => s.report?.alarms?.[s.seat]);
  const live = !view.finished && !view.continued_after_victory;
  // Your Age card you have not paid: a second line on your row, with Pay reopening the New Age plate.
  const card = !readOnly && live ? recommendedCard(view, ageCards(view, orders, errors).filter((c) => c.paid)) : null;
  // A score game: one list, best score first; each row says its rank and score, yours and the leader's the parts too.
  const scores = isScoreGame(view) ? teamScores(view, { neutral: watching }) : null;
  const items = scores ? inScoreRaceOrder(raceItems(model, { foldUnmet: false, watching }), scores) : raceItems(model, { watching });
  return <ol className="m-vr-race" aria-label="The race">
    {items.map((item) => {
      if (item.kind === 'fold') return <li key={`fold-${item.target}`} className="m-vr-team fold" data-testid="race-unmet-fold">
        <div className="m-vr-row">
          <Portrait unmet size={40} />
          <span className="m-vr-who"><span className="m-vr-name muted">{item.count} empires not met yet</span></span>
          <b className="m-vr-vp muted">{scores ? thousands(Math.max(...item.teams.map((t) => scores.find((r) => r.team === t)?.score ?? 0))) : 0}</b>
        </div>
      </li>;
      const { row, lead, opens } = item;
      const holding = live && row.hold;
      const rel = watching ? null : rowRelation(view, row, orders, errors, newWars);
      const name = row.isMine ? (row.members.length > 1 ? 'Your team' : 'You') : row.unmet ? 'Unknown empire' : row.label;
      const sc = scores?.find((r) => r.team === row.team);
      const body = <>
        <Portrait faction={lead.faction} unmet={row.unmet} size={40} />
        <span className="m-vr-who">
          <span className="m-vr-name">{name}{rel && !row.unmet && <> <RelationTag kind={rel.kind} text={rel.text} /></>}</span>
          {holding ? <small className="m-vr-hold" data-testid="race-hold">Holding {row.vp} VP · <span className="m-vr-when">{row.isMine ? holdHeadline(row) : `${rowIsPlural(row) ? 'win' : 'wins'} ${holdWhen(row.hold!.left)}`}</span></small>
            : sc ? <small className="m-vr-parts" data-testid={`race-score-${row.team}`}>
              <ScoreParts lead={<span className="m-vr-rank">{sc.alive ? ordinal(sc.rank) : 'Eliminated'}</span>} lines={sc.alive && (row.isMine || sc.rank === 1) ? sc.lines : []} />
            </small>
            : <VpTrack vp={row.vp} target={row.target} ink={row.unmet ? undefined : lead.ink} mine={row.isMine} />}
          {item.rank && !sc && <span className="sr-only">, {item.rank}</span>}
        </span>
        <b className="m-vr-vp">{sc ? thousands(sc.score) : row.vp}</b>
        {opens && <Icon name="ui-chevron-down" size={14} className="m-chev" />}
      </>;
      return <li key={row.team} className={`m-vr-team${row.isMine ? ' mine' : ''}${holding ? ' holding' : ''}`}>
        {opens ? <button type="button" className="m-vr-row" data-testid={`race-row-${row.team}`} data-rival-team={opens === 'empire' ? String(row.team) : undefined}
          aria-label={`${name}: ${sc ? `${ordinal(sc.rank)}, score ${thousands(sc.score)}` : `${row.vp} of ${row.target} VP`}${rel ? `, ${rel.text}` : ''}${holding ? `, ${holdWords(row)}` : ''}`}
          onClick={() => (opens === 'empire' ? openEmpire(row.team) : onLedger(ledgerEmpires(model).findIndex((p) => p.row === row)))}>{body}</button>
          : <div className="m-vr-row" data-testid={`race-row-${row.team}`}>{body}</div>}
        {row.isMine && card && card.price && <div className="m-vr-age" data-advisor="age-card" data-era={card.era} data-testid="race-age-card">
          <span>Age card: <b className="m-neg">{priceWords(card.price)}</b> for +{card.vp} VP</span>
          <button type="button" className="m-btn m-vr-pay" data-advisor="age-card-pay" data-testid="race-age-pay" onClick={() => { useAgePay.getState().open(card.era); feel.select(); }}>Pay</button>
        </div>}
      </li>;
    })}
  </ol>;
}

/** The one action the race calls for: stopping a runaway leader (join the coalition, or declare War with allies). */
function RaceDock({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const editOrders = useGame((s) => s.editOrders);
  const readOnly = useGame(isReadOnlyObserver);
  const live = !view.finished && !view.continued_after_victory && !readOnly;
  const rival = live ? coalitionTarget(view) : null;
  const allies = useCoalitionAllies(view, rival);
  const move = rival ? coalitionMove(view, rival, allies, orders) : null;
  const just = useJustQueued(move?.kind === 'queued');
  if (!rival || !move) return null;
  return <footer className="m-vr-dock" data-testid="race-dock">
    <p className="m-vr-dock-line"><Icon name="ui-alert" size={14} />{coalitionLine(view, rival)}</p>
    {move.kind === 'queued' ? move.lines.map((l) => <QueuedLine key={l.name} name={l.name} testId="race-queued" focus={just} onCancel={() => editOrders(l.cancel)}>{l.when}</QueuedLine>)
      : move.kind === 'blocked' ? <p className="m-vr-why" data-testid="race-blocked">{move.why}</p>
      : <button type="button" className="m-btn pri m-vr-wide" data-advisor-target="coalition" data-testid={move.kind === 'pledge' ? 'pledge-coalition' : 'join-coalition'}
        onClick={() => {
          if (move.kind === 'pledge') { editOrders(move.pledge); feel.queue(); return; }
          if (allies.length) openJoinCoalition(view, rival.team, allies); else openDeclareWar(view, rival.team);
          feel.select();
        }}>{move.label}</button>}
  </footer>;
}

/** The Score ledger: one empire per screen, yours first; swipe or tap a portrait in the strip for the next. */
function Ledger({ view, model, at, onAt }: { view: PlayerView; model: VpModel; at: number; onAt: (i: number) => void }) {
  const pages = ledgerEmpires(model);
  const i = Math.min(Math.max(0, at), pages.length - 1);
  const page = pages[i];
  const start = useRef<{ x: number; y: number } | null>(null);
  const unmet = model.empires.filter((e) => e.unmet).length;
  if (!page) return null;
  const go = (n: number) => { const next = (n + pages.length) % pages.length; if (next !== i) { onAt(next); feel.select(); } };
  const down = (e: ReactPointerEvent) => { start.current = { x: e.clientX, y: e.clientY }; };
  const up = (e: ReactPointerEvent) => {
    const s = start.current; start.current = null;
    if (!s) return;
    const dx = e.clientX - s.x, dy = e.clientY - s.y;
    if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.5) go(i + (dx < 0 ? 1 : -1));
  };
  return <div className="m-vr-ledger" data-testid="race-ledger" onPointerDown={down} onPointerUp={up} onPointerCancel={() => { start.current = null; }}>
    <LedgerPage model={model} row={page.row} e={page.e} gold={!isNoGoldPlayer(view, page.e.id)} />
    {pages.length > 1 && <>
      <div className="m-vr-strip" role="tablist" aria-label="Empires">
        {pages.map((p, n) => <button key={p.e.id} type="button" role="tab" aria-selected={n === i} aria-label={p.e.isMe ? 'You' : p.e.name}
          className={n === i ? 'on' : undefined} data-testid={`ledger-pick-${p.e.id}`} onClick={() => go(n)}>
          <Portrait faction={p.e.faction} size={n === i ? 38 : 30} />
        </button>)}
      </div>
      <p className="m-vr-hint">Swipe for the next empire</p>
    </>}
    {unmet > 0 && <p className="m-vr-hint" data-testid="ledger-unmet">{unmet === 1 ? '1 empire' : `${unmet} empires`} not met yet</p>}
  </div>;
}

/** `gold`: the empire uses Gold (the Inca's treasury is not shown). */
function LedgerPage({ model, row, e, gold }: { model: VpModel; row: VpRow; e: VpEmpire; gold: boolean }) {
  const lines = ledgerRows(model, e);
  const who = e.isMe ? 'You' : e.name;
  return <>
    <div className="m-vr-ledger-head" data-testid="ledger-head">
      <Portrait faction={e.faction} size={52} />
      <span className="m-vr-who">
        <span className="m-vr-name big">{who}</span>
        <VpTrack vp={row.vp} target={row.target} ink={e.ink} mine={row.isMine} />
      </span>
      <b className="m-vr-vp big">{row.vp}</b>
    </div>
    {row.hold && <p className="m-vr-hold-line">{holdWords(row)}</p>}
    <ul className="m-rows m-vr-ways" aria-label={`${who}: ways to score`}>
      {lines.map((l) => <li key={l.key} className="m-row" data-testid={`ledger-line-${l.kind}`}>
        <span className="m-row-art m-emblem"><Icon name={l.icon} size={20} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{l.label}</b></span><small>{l.value}</small>{l.progress && <small data-testid="ledger-progress">{l.progress.label}</small>}</span>
        {/* The progress line gives the count, or what a full bar still waits for. A goal of one step has nothing to measure. */}
        {l.progress ? l.progress.target > 1 && <span className="m-vr-meter" aria-hidden="true">
          <i style={{ width: `${Math.min(100, (l.progress.value / l.progress.target) * 100)}%` }} />
        </span> : l.vp > 0 ? <b className="m-vr-plus">+{l.vp}</b> : null}
      </li>)}
    </ul>
    {gold && <p className="m-vr-gold"><Icon name="yield-gold" size={14} /> <b>{e.gold.toLocaleString('en-US')}</b> Gold in the treasury</p>}
  </>;
}

/** Quick deals: one section per agreement, a row per empire that would agree now with its price from your side. */
function QuickDeals({ view, onAnswer }: { view: PlayerView; onAnswer: (id: number) => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const editOrders = useGame((s) => s.editOrders);
  const rows = useTradeRows(view, orders);
  const kinds = TRADE_TREATIES.filter((k) => k !== 'OpenBorders' || dealsOn(view));
  const sections = quickDealSections(rows, kinds);
  const endedLine = useEnded(view);
  const offers = [...incomingCalls(view).map((c) => ({ id: c.id, team: c.ally, text: callHeadline(c, view), answer: (yes: boolean) => queuedCallText(yes, c, view), kind: 'War' as const, ended: endedLine.call(c) })),
    ...incomingOffers(view).map((p) => ({ id: p.id, team: p.from, text: `${upperFirst(withThe(empireTitle(view, p.from)))} ${verbFor(empireTitle(view, p.from), 'offer')} ${treatyLabel(p.kind)}`, answer: (yes: boolean) => `${yes ? 'Accept' : 'Decline'} ${possessiveName(withThe(empireTitle(view, p.from)))} ${treatyLabel(p.kind)} offer`, kind: p.kind ?? ('Peace' as const), ended: endedLine.offer(p) }))];
  // Your queued answer to one: its line with Cancel in the place of the Answer row.
  const answered = (id: number) => view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id && orders.some((o) => sameDiplomaticAction(o, a.order)));
  const counters = orders.filter((o): o is Extract<Order, { type: 'ProposeTreaty' }> => o.type === 'ProposeTreaty');
  return <div className="m-vr-deals" data-testid="race-deals">
    {offers.map((o) => { const a = answered(o.id), counter = o.kind !== 'War' && !a && !o.ended && counters.find((c) => c.to === o.team);
      if (counter) return <QueuedLine key={o.id} name={`${treatyLabel(counter.kind)} counter-offer to ${withThe(empireTitle(view, o.team))}`} testId="deals-countered"
        onCancel={() => editOrders((os) => os.filter((x) => x !== counter))}>sent when you end the turn</QueuedLine>;
      return a ? <AnsweredLine key={o.id} view={view} action={a} name={o.answer} testId="deals-answered" />
        : o.ended ? <EndedNote key={o.id} kind={o.kind} headline={o.text} line={o.ended} testId={o.kind === 'War' ? 'deals-call-ended' : 'deals-offer-ended'} />
        : <button key={o.id} type="button" className="m-vr-offer" data-testid="deals-offer" onClick={() => { onAnswer(o.id); feel.select(); }}>
          <Portrait faction={view.players.find((p) => p.team === o.team)?.faction} size={36} />
          <span className="m-row-text"><b>{o.text}</b><small>Waits for your answer</small></span>
          <span className="m-btn pri m-vr-answer">Answer</span>
        </button>; })}
    {sections.length === 0 && <p className="m-empty">{view.standings.some((s) => s.team !== view.team && !unmetTeam(view, s.team)) ? 'No empire would make a deal right now.' : 'Meet an empire to make deals with it.'}</p>}
    {sections.map((s) => <DealSectionView key={s.kind} view={view} s={s} />)}
  </div>;
}

function DealSectionView({ view, s }: { view: PlayerView; s: DealSection }) {
  const [open, setOpen] = useState(false);
  const editOrders = useGame((st) => st.editOrders);
  const name = (t: TeamId) => empireTitle(view, t);
  const face = (t: TeamId) => view.players.find((p) => p.team === t)?.faction;
  const rel = (r: TradeRow) => r.relation ? <RelationTag kind={r.relation.state.toLowerCase() as 'war' | 'peace' | 'alliance'} text={r.relation.state} /> : null;
  const refused = (r: TradeRow) => <button type="button" className="m-row" data-testid={`deal-refused-${s.kind}-${r.team}`} onClick={() => openDeal(r.team, s.kind, null)}>
    <Portrait faction={face(r.team)} size={32} />
    <span className="m-row-text"><span className="m-row-line"><b>{name(r.team)}</b></span><small>{r.reason ?? 'Would not accept right now.'}</small></span>
    <Icon name="ui-chevron-down" size={14} className="m-chev" />
  </button>;
  // Nobody would agree: the agreement is one line, opening the refusals (or the one refusal's deal table).
  if (!s.rows.length) return <section className="m-vr-deal-sec none" data-testid={`deals-${s.kind}`}>
    <ul className="m-rows">
      <li><button type="button" className="m-row m-vr-fold" aria-expanded={s.folded.length > 1 ? open : undefined} data-testid={`deals-fold-${s.kind}`}
        onClick={() => { if (s.folded.length === 1) openDeal(s.folded[0].team, s.kind, null); else { setOpen((o) => !o); feel.select(); } }}>
        <span className="m-row-art m-emblem"><TreatyMark kind={s.kind} size={22} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{treatyLabel(s.kind)}</b></span>
          <small>{s.folded.length === 1 ? `${upperFirst(withThe(name(s.folded[0].team)))} would refuse` : `${s.folded.length} empires would refuse`}</small></span>
        {s.folded.length === 1 ? <Icon name="ui-chevron-down" size={14} className="m-chev" /> : <Icon name={open ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} className="m-chev-v" />}
      </button></li>
      {open && s.folded.length > 1 && s.folded.map((r) => <li key={`no-${r.team}`}>{refused(r)}</li>)}
    </ul>
  </section>;
  return <section className="m-vr-deal-sec" data-testid={`deals-${s.kind}`}>
    <h3 className="m-vr-sec"><TreatyMark kind={s.kind} size={18} />{treatyLabel(s.kind)}</h3>
    <ul className="m-rows">
      {s.rows.map((r) => <li key={r.team}>
        {r.status === 'queued' && r.action ? <QueuedLine name={`${treatyLabel(s.kind)} offer to ${withThe(name(r.team))}`} testId="deals-queued"
          onCancel={() => editOrders((os) => os.filter((o) => !sameDiplomaticAction(o, r.action!.order)))}>sent when you end the turn</QueuedLine>
          : <button type="button" className="m-row" data-testid={`deal-row-${s.kind}-${r.team}`} onClick={() => openDeal(r.team, s.kind, r.status === 'willing' ? r.gold : null)}>
            <Portrait faction={face(r.team)} size={36} />
            <span className="m-row-text"><span className="m-row-line"><b>{name(r.team)}</b> {rel(r)}</span><DealNotes r={r} /></span>
            <DealPrice r={r} />
            <Icon name="ui-chevron-down" size={14} className="m-chev" />
          </button>}
      </li>)}
      {s.folded.length === 1 && <li>{refused(s.folded[0])}</li>}
      {s.folded.length > 1 && <li>
        <button type="button" className="m-row m-vr-fold" aria-expanded={open} data-testid={`deals-fold-${s.kind}`} onClick={() => { setOpen((o) => !o); feel.select(); }}>
          <span className="m-row-text"><span className="m-row-line">{s.folded.length} would refuse</span></span>
          <Icon name={open ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} className="m-chev-v" />
        </button>
      </li>}
      {open && s.folded.length > 1 && s.folded.map((r) => <li key={`no-${r.team}`}>{refused(r)}</li>)}
    </ul>
  </section>;
}
