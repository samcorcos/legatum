import { useLayoutEffect, useRef, type RefObject } from 'react';
import { CounterDelta } from '../celebrate/MomentLane';
import { isReadOnlyObserver, useGame } from '../store';
import { CALENDAR_NOTE, TECH_NAME, effectiveTurnLimit, calendarLabel, decadenceRules } from '../data';
import { effectiveResearchQueue, pendingResearchQueue } from '../orders';
import { firstScienceForecast } from '../research';
import { eraName, eraNumeral, queueSchedule, researchProgress, treatiseNotice, treatisePause, unpaidTreatise, withOrderedTreatise } from './eraResearch';
import { BreakdownTable, Icon, Tip, YieldIcon } from './index';
import { signed } from './bits';
import { PhoneRace } from './VpTrack';
import { GameMenu } from './GameMenu';
import { SupplyChips } from './SupplyChips';
import { Wordmark } from '../brand/ornaments';
import { itemName } from '../data';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS } from './forecastWarnings';
import { usePhoneLayout } from './usePhoneLayout';
import { ScienceHoverSummary } from './ScienceHover';
import { Amount, Amounts, Quantity } from './Amounts';
import { CitiesButton } from './CitiesOverview';
import { HoardReadout, TombReadout } from './FactionGoalProgress';
import { DecadenceNote } from './DecadenceNote';
import { pendingSpend } from './productionPurchases';
import { TrainingLine, TrainingTip } from './Training';
import { hostedRoomId } from '../net/hosting';
import { listedRoomName } from '../net/roomName';
import { empireOfPlayer } from '../empires';
import { shortNumber } from './RivalsTable';
import './eraChip.css';
import { PointReadyChip } from './ageCard/PointReadyChip';
import { counted } from '../plural';

/**
 * Desktop and tablet top bar compaction, in order: each step hides more secondary text (all of it
 * stays in the tooltips) until the totals fit and the research cell shows its text in full. The
 * Egypt's Royal Tomb readout goes to its short form ("6/15") early, before the brand or the Gold income go. The
 * resource names go late,
 * and the painted resource art keeps the strategic resources apart after them. The "Pop." and "Armed" words go first, and shortage chips keep their names at every size. The
 * research cell truncates only after the last step. Measured, not media queries, because what the
 * bar holds varies (0 to 6 supply chips, the treasury warning, a one- or two-line research plan).
 */
const TOP_BAR_COMPACTION = ['counts', 'cities', 'tomb', 'warning', 'tight', 'era', 'brand', 'incomes', 'hoard', 'art', 'names', 'label', 'eraname', 'erachip'] as const;

function fitsTopBar(bar: HTMLElement) {
  const stats = bar.querySelector<HTMLElement>('.tb-stats');
  if (stats && stats.scrollWidth > stats.clientWidth + 1) return false;
  return [...bar.querySelectorAll<HTMLElement>('.research-chip b, .research-chip-plan > span')].every((e) => e.scrollWidth <= e.clientWidth);
}

function useTopBarCompaction(ref: RefObject<HTMLElement | null>, phone: boolean) {
  // After every render: the content decides how much room is needed.
  useLayoutEffect(() => {
    const bar = ref.current;
    if (!bar) return;
    const fit = () => {
      if (phone) { delete bar.dataset.compact; return; }
      let steps = 0;
      bar.dataset.compact = '';
      while (!fitsTopBar(bar) && steps < TOP_BAR_COMPACTION.length) bar.dataset.compact = TOP_BAR_COMPACTION.slice(0, ++steps).join(' ');
    };
    fit();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(fit);
    observer.observe(bar);
    let live = true;
    document.fonts?.ready.then(() => { if (live) fit(); });
    return () => { live = false; observer.disconnect(); };
  });
}

/** The turn limit joins the turn label only this close to it; before that it lives in the tooltip (user, 2026-11-15). */
const FINAL_TURNS = 25;

/** The Online chip's tip for the host: keep the tab open, and the game's name in the public list so friends can find it. */
function hostTip(roomId: string | null): string {
  const keep = 'You host this game in this tab, so keep it open.';
  return roomId ? `${keep} In the game list it is “${listedRoomName(roomId)}”.` : keep;
}

export function TopBar() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const observer = useGame((s) => s.observer);
  const spectator = useGame((s) => s.spectator);
  const readOnly = useGame(isReadOnlyObserver);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const set = useGame((s) => s.set);
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const phone = usePhoneLayout();
  const bar = useRef<HTMLElement>(null);
  useTopBarCompaction(bar, phone);
  if (!view) return null;
  const spectatorFullMap = !observer.active && spectator.unlocked && spectator.perspective === 'god';
  const spectatorEmpire = !observer.active && spectator.unlocked && spectator.perspective !== 'god';
  const teamFogSpectator = !observer.active && !spectator.unlocked && readOnly;
  const godView = (observer.active && observer.perspective === 'god') || spectatorFullMap;
  const e = view.economy;
  const gold = pendingSpend(view, orders ?? [], errors ?? []).gold;
  const bankruptcy = readOnly ? null : bankruptcyWarning(view);
  const noScience = firstScienceForecast(view);
  const r = view.research;
  const pending = pendingResearchQueue(orders ?? []);
  const queue = effectiveResearchQueue(orders ?? [], r);
  const researching = queue[0];
  // A Treatise ordered this turn takes stored Science before research does, so every date counts it.
  const forecastView = withOrderedTreatise(view, orders ?? [], errors ?? []);
  const notice = treatiseNotice(forecastView);
  // While a Treatise takes all Science, the chip shows the pause in place of the progress bar.
  const pause = treatisePause(forecastView);
  const forecasts = queueSchedule(forecastView.research, queue, e.science_per_turn.total, view.turn, unpaidTreatise(forecastView));
  const phoneResearch = researching ? TECH_NAME[researching] : readOnly ? 'Idle' : 'Choose a technology';
  const turns = forecasts[0]?.turns;
  const mePublic = view.players.find((p) => p.id === view.me);
  const decadence = decadenceRules(view.rule_experiments).decadenceSlope > 0 ? mePublic?.decadence_percent ?? 0 : 0;
  const queued = e.gold - gold;
  const goldNotes = <>
    {queued > 0 && <div className="bd-note" data-testid="queued-gold-note">Treasury {e.gold} · queued this turn −{queued} · left to spend {gold}</div>}
    {phone && gold >= 1000 && queued <= 0 && <div className="bd-note" data-testid="treasury-note">Treasury <Amount n={gold.toLocaleString('en-US')} unit="Gold" /></div>}
    {decadence > 0 && mePublic && <DecadenceNote percent={decadence} lead={mePublic.lead_percent ?? 0} />}
    <div className="bd-note" data-testid="desert-note">If your treasury cannot pay your upkeep, a unit deserts.</div>
  </>;
  const goldSummary = [
    queued > 0 ? `Treasury ${e.gold}, ${queued} queued this turn` : '',
    decadence > 0 ? `Decadence −${decadence}% of growth, Production, Gold and Science` : '',
  ].filter(Boolean).join(' · ');
  const warning = bankruptcy && e.bankruptcy ? <>
    <div><Amounts text={bankruptcy} /></div>
    <BreakdownTable b={e.bankruptcy.gold} title="Next turn Gold before bankruptcy" />
    <div className="bd-note">{FORECAST_ASSUMPTIONS}</div>
  </> : null;
  const lastTurn = effectiveTurnLimit(view.turn_limit);
  const continued = !!view.continued_after_victory;
  const turnTip = continued
    ? `After victory, VP and the turn limit no longer end play. ${CALENDAR_NOTE}`
    : `${counted(Math.max(0, lastTurn - view.turn), 'turn')} until turn ${lastTurn}, when the team with the most VP wins. ${CALENDAR_NOTE}`;
  return (
    <header ref={bar} className="topbar" data-overlay-slot="top-bar">
      <div className="brand">
        <Wordmark height={24} />
      </div>
      <div className="tb-stats">
        {godView ? (
          <span className="obs-god-badge" data-testid="obs-god-badge">{observer.active ? 'Observer · God view' : 'Spectating · Full map'}</span>
        ) : <>
        {observer.active && (
          <span className="obs-seat-badge" data-testid="obs-seat-badge">{empireOfPlayer(view, view.me)}</span>
        )}
        {spectatorEmpire && (
          <span className="obs-seat-badge" data-testid="obs-seat-badge">Viewing {empireOfPlayer(view, view.me)}</span>
        )}
        {teamFogSpectator && (
          <span className="obs-seat-badge" data-testid="obs-team-fog-badge">Observing · Team vision</span>
        )}
        {view.players.find((p) => p.id === view.me)?.faction !== 'Inca' && (
          <Tip content={<>{phone && warning}<BreakdownTable b={e.gold_per_turn} title="Gold per turn" />{goldNotes}</>} summary={goldSummary ? `Gold per turn: ${e.gold_per_turn.total} · ${goldSummary}` : undefined} className={`stat gold-stat${phone && warning ? ' gold-stat-warn' : ''}`}>
            {/* Phones have no room for the warning cell: the Gold cell carries the alarm and its tip the details. */}
            {phone && warning && <span className="gold-warn-mark" role="img" aria-label="Treasury warning"><Icon name="ui-alert" size={14} /></span>}
            <YieldIcon k="gold" size={16} />
            {/* Phones group the figure ("1,234", "12k" from 10,000); under 360 px beside Egypt's tomb cell it shortens
                from 1,000 ("1.2k"). The exact figure is in the tap tip. */}
            <b data-celebration-counter="gold">{phone ? <><span className="gold-full">{shortNumber(gold)}</span><span className="gold-tiny">{tinyGold(gold)}</span></> : gold}<CounterDelta counter="gold" /></b>
            <HoardReadout view={view} gold={gold} />
            <span className={e.gold_per_turn.total < 0 ? 'neg' : 'pos'}>({signed(e.gold_per_turn.total)})</span>
          </Tip>
        )}
        <TombReadout view={view} short={phone} />
        {!phone && warning && e.bankruptcy && (
          <Tip className="gold-warning" content={warning}>
            <span className="gold-warning-text"><b><Icon name="ui-alert" size={13} className="ui-mark" /> Treasury <Quantity value={e.bankruptcy.gold.total} unit="Gold" /><span className="gw-long"> next turn</span></b><span className="gw-long"> {e.bankruptcy.disband ? `${itemName({ kind: 'Unit', unit: e.bankruptcy.disband.kind }, view.players.find((p) => p.id === view.me)?.faction)} will be disbanded` : 'treasury resets to 0'}</span></span>
          </Tip>
        )}
        <Tip
          content={
            <>
              <BreakdownTable b={e.science_per_turn} title="Science per turn" />
              {decadence > 0 && mePublic && <DecadenceNote percent={decadence} lead={mePublic.lead_percent ?? 0} />}
              <div className="bd-note"><Amount n={r.progress} unit="Science" /> {notice ? 'stored; it goes to your Treatise first.' : 'stored toward research.'}</div>
              {notice && <div className="bd-note">{notice}</div>}
              {noScience && <div className="bd-note"><Amounts text={noScience} /></div>}
            </>
          }
          summary={noScience ?? <ScienceHoverSummary view={view} />}
          className="stat science-stat"
        >
          <YieldIcon k="science" size={16} />
          <span className="pos" data-celebration-counter="science">{signed(e.science_per_turn.total)}<CounterDelta counter="science" /></span>
        </Tip>
        <SupplyChips view={view} />
        <Tip hoverOnly content="Total population in your cities"><span className="population-counter" data-celebration-counter="population"><Icon name="title-most-populous" size={12} className="count-icon ui-mark" label="Population" /><span className="count-label">Pop. </span><b>{view.cities.filter((c) => c.owner === view.me && c.detail).reduce((n, c) => n + c.population, 0)}</b><CounterDelta counter="population" /></span></Tip>
        {!phone && <Tip content={<>
          <div className="bd-title">{eraName(r.era)} era</div>
          <div>{r.era_known} of {r.era_total} {eraName(r.era)} technologies known. Finishing all technologies in this era enters the next era.</div>
        </>} summary={`${eraName(r.era)} era: ${r.era_known} of ${r.era_total} technologies known`} className="era-chip-tip">
          <span className="era-chip" data-testid="era-chip" aria-label={`${eraName(r.era)} era, ${r.era_known} of ${r.era_total} technologies known`}>
            <span className="era-chip-numeral" aria-hidden="true">{eraNumeral(r.era)}</span>
            <span className="era-chip-name">{eraName(r.era)}</span>
            <small className="era-chip-count">{r.era_known}/{r.era_total}</small>
          </span>
        </Tip>}
        <div className="research-slot">
          <button className={`research-chip ${researching ? '' : 'needs'}`}
            aria-label={phone ? `Research: ${phoneResearch}` : undefined} title={notice ?? undefined} onClick={() => set({ techOpen: true })}>
            <span className="research-label">Research</span>
            {phone && <span className="research-short"><Icon name="milestone-six-techs" size={16} />
              {researching ? turns == null ? '—' : `${turns}t` : readOnly ? 'Idle' : 'Pick'}
            </span>}
            {researching && <span className="research-phone-tech">{TECH_NAME[researching]}</span>}
            {researching ? <span className="research-chip-plan">
              {pause && <span className="research-chip-pause" data-testid="research-chip-pause">Treatise <small>{pause.resumes === null ? noScience ? 'No Science yet' : 'Needs Science' : `until T${pause.resumes}`}</small></span>}
              {forecasts.slice(0, pause ? 1 : 2).map((f, i, shown) => <span key={f.tech}><span className="research-queue-number">{i + 1}</span> {TECH_NAME[f.tech]} <small>{f.arrivalTurn === null ? noScience ? 'No Science yet' : 'Needs Science' : `T${f.arrivalTurn}`}</small>{i === shown.length - 1 && queue.length > shown.length && ` +${queue.length - shown.length}`}</span>)}
            </span> : <b>{readOnly ? 'Idle' : 'Choose a technology'}</b>}
            {pending !== null && <span className="pending-dot" aria-label="Pending until Ready" />}
            {/* Progress toward the current technology, as the city panel shows production. */}
            {!pause && researching === r.current && r.current && r.cost ? <span className="research-progress" aria-hidden="true">
              <span style={{ width: `${Math.min(100, Math.max(0, researchProgress(forecastView) / r.cost * 100))}%` }} />
            </span> : null}
          </button>
        </div>
        </>}
      </div>
      {phone && <PhoneRace />}
      <div className="tb-right">
        {net && (
          <Tip content={net.status.is_local ? hostTip(hostedRoomId()) : net.conn === 'open' ? 'Connected to the host' : 'Connection lost: reconnecting automatically'} className={`net ${net.conn}`}>
            <span className={`conn-dot ${net.conn === 'open' ? 'on' : 'warn'}`} />
            {net.conn === 'open' ? 'Online' : net.conn === 'taken' ? 'Seat taken' : 'Reconnecting'}

          </Tip>
        )}
        {!godView && !readOnly && !phone && <PointReadyChip view={view} orders={orders ?? []} errors={errors ?? []} />}
        <Tip content={<>{turnTip}<TrainingTip /></>} className="turn">
          <b className="turn-year" data-testid="turn-year">{calendarLabel(view.turn)}</b>
          <span className="turn-meta">
            <span className="turn-sep" aria-hidden="true">·</span>
            <span className="turn-label">Turn</span>
            <span className="turn-number" data-testid="turn-number">{view.turn}</span>
            {!continued && lastTurn - view.turn <= FINAL_TURNS && <span className="turn-of" data-testid="turn-of">of {lastTurn}</span>}
          </span>
          {continued && <span className="turn-continued" data-testid="continued-badge">Post-victory</span>}
          <TrainingLine />
        </Tip>
        {!godView && <CitiesButton />}
        <GameMenu />
      </div>
    </header>
  );
}

/** The phone Gold figure at its narrowest (under 360 px beside Egypt's tomb cell): "1.2k" from 1,000, "12k" from 10,000.
 * Rounds down below 10,000 so 9,999 reads "9.9k", never "10.0k". */
export function tinyGold(n: number): string {
  if (Math.abs(n) < 1000 || Math.abs(n) >= 10_000) return shortNumber(n);
  return `${Math.trunc(n / 100) / 10}k`;
}
