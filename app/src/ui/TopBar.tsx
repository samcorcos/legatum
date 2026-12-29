import { useLayoutEffect, useRef, type RefObject } from 'react';
import { endTurn } from '../gameOutcome';
import { CounterDelta } from '../celebrate/MomentLane';
import { isReadOnlyObserver, useGame } from '../store';
import { CALENDAR_NOTE, effectiveTurnLimit, showsTurnLimit, calendarLabel, decadenceRules, techName } from '../data';
import { isIndustryMode } from '../industry';
import { effectiveResearchQueue, pendingResearchQueue, researchGoal } from '../orders';
import { firstScienceForecast } from '../research';
import { allResearched, eraName, eraNumeral, queueSchedule, researchProgress, treatiseNotice, treatisePause, unpaidTreatise, withOrderedTreatise } from './eraResearch';
import { BreakdownTable, Icon, Tip, YieldIcon } from './index';
import { signed } from './bits';
import { GameMenu } from './GameMenu';
import { SupplyChips } from './SupplyChips';
import { Wordmark } from '../brand/ornaments';
import { itemName } from '../data';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS } from './forecastWarnings';
import { ScienceHoverSummary } from './ScienceHover';
import { Amount, Amounts, Quantity } from './Amounts';
import { AskNudge } from './ask/AskLink';
import { CitiesButton } from './CitiesOverview';
import { HoardReadout, TombReadout } from './FactionGoalProgress';
import { DecadenceNote } from './DecadenceNote';
import { pendingSpend } from './productionPurchases';
import { TrainingLine, TrainingTip } from './Training';
import { connectionTip, connectionWord, retrying } from '../connectionWords';
import { empireOfPlayer } from '../empires';
import './eraChip.css';
import { Fill, Roll } from './settle';
import { PointReadyChip } from './ageCard/PointReadyChip';
import { counted } from '../plural';
import { isScoreGame, LAST_TURNS_WARNING, thousands } from '../score';

/**
 * Desktop and tablet top bar compaction, in order: each step hides more secondary text (all of it
 * stays in the tooltips, except the population and an online game's connection word) until the totals fit and the research cell shows its text in full. The
 * Egypt's Royal Tomb readout goes to its short form ("6/15") early, before the brand or the Gold income go. The
 * resource names go late,
 * and the painted resource art keeps the strategic resources apart after them. The "Pop." word goes first, and shortage chips keep their names at every size. The
 * 'words' step, needed mostly on a touch tablet about 800 px wide, drops the population, "of 300", the words "Treasury" and "Turn"
 * (T12) and, beside a treasury warning, the Gold loss.
 * An online game's connection keeps only its coloured mark from the 'online' step (a banner over the map says when the
 * seat is taken or the game is reconnecting; its tooltip says every state).
 * The steps after 'words' are for desktop windows of 700 to about 860 px (#2535): the connection mark closes up, the
 * treasury warning drops its coin and an Age card you can't pay yet leaves the bar (the sidebar shows it); then
 * "+1 VP available" keeps only its gilt "+1"; then the calendar year goes, and the turn number stays.
 * The research cell truncates only after the last step. Measured, not media queries, because what the
 * bar holds varies (0 to 6 supply chips, the treasury warning, a one- or two-line research plan).
 */
const TOP_BAR_COMPACTION = ['counts', 'cities', 'tomb', 'warning', 'tight', 'era', 'brand', 'online', 'incomes', 'hoard', 'art', 'names', 'label', 'eraname', 'erachip', 'words', 'marks', 'point', 'year'] as const;

const compactSteps = TOP_BAR_COMPACTION.map((key, i) => ({
  key, value: TOP_BAR_COMPACTION.slice(0, i + 1).join(' '),
}));

function fitTopBar(bar: HTMLElement) {
  // Labels can expand on a shorter queue even if the header never resized.
  if (bar.dataset.compact !== '') bar.dataset.compact = '';
  const stats = bar.querySelector<HTMLElement>('.tb-stats');
  const research = [...bar.querySelectorAll<HTMLElement>('.research-chip b, .research-chip-plan > span')];
  const fits = () => (!stats || stats.scrollWidth <= stats.clientWidth + 1)
    && research.every((e) => e.scrollWidth <= e.clientWidth);
  for (const { key, value } of compactSteps) {
    // These three CSS steps affect only optional readouts. Keep their
    // tokens in the next prefix, without invalidating style for absent text.
    if ((key === 'tomb' && !bar.querySelector('.tomb-readout')) ||
        (key === 'warning' && !bar.querySelector('.gold-warning')) ||
        (key === 'hoard' && !bar.querySelector('.gold-hoard-readout'))) continue;
    if (fits()) return;
    bar.dataset.compact = value;
  }
}

function useTopBarCompaction(ref: RefObject<HTMLElement | null>, visible: boolean) {
  // Fit every content change before paint. Resize and font notifications
  // stay attached to the same header until it disappears.
  useLayoutEffect(() => {
    if (ref.current) fitTopBar(ref.current);
  });

  useLayoutEffect(() => {
    const bar = ref.current;
    if (!visible || !bar) return;
    const fit = () => { if (ref.current === bar) fitTopBar(bar); };
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(fit);
    observer?.observe(bar);
    const fonts = document.fonts;
    fonts?.addEventListener('loadingdone', fit);
    return () => {
      observer?.disconnect();
      fonts?.removeEventListener('loadingdone', fit);
    };
  }, [ref, visible]);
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
  const bar = useRef<HTMLElement>(null);
  useTopBarCompaction(bar, !!view);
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
  // With nothing queued, a goal fills the queue when the turn ends: nothing to choose.
  const goal = researchGoal(orders ?? [], r);
  const complete = allResearched(r);
  // A Treatise ordered this turn takes stored Science before research does, so every date counts it.
  const forecastView = withOrderedTreatise(view, orders ?? [], errors ?? []);
  const notice = treatiseNotice(forecastView);
  // While a Treatise takes all Science, the chip shows the pause in place of the progress bar.
  const pause = treatisePause(forecastView);
  const forecasts = queueSchedule(forecastView.research, queue, e.science_per_turn.total, view.turn, unpaidTreatise(forecastView));
  const mePublic = view.players.find((p) => p.id === view.me);
  const decadence = decadenceRules(view.rule_experiments).decadenceSlope > 0 ? mePublic?.decadence_percent ?? 0 : 0;
  const queued = e.gold - gold;
  const goldNotes = <>
    {queued > 0 && <div className="bd-note" data-testid="queued-gold-note">Treasury {thousands(e.gold)} · queued this turn −{thousands(queued)} · left to spend {thousands(gold)}</div>}
    {decadence > 0 && mePublic && <DecadenceNote percent={decadence} lead={mePublic.lead_percent ?? 0} />}
    <div className="bd-note" data-testid="desert-note">If your treasury cannot pay your upkeep, a unit deserts.</div>
  </>;
  const goldSummary = [
    queued > 0 ? `Treasury ${thousands(e.gold)}, ${thousands(queued)} queued this turn` : '',
    decadence > 0 ? `Decadence −${decadence}% of growth, Production, Gold and Science` : '',
  ].filter(Boolean).join(' · ');
  const warning = bankruptcy && e.bankruptcy ? <>
    <div><Amounts text={bankruptcy} /></div>
    <BreakdownTable b={e.bankruptcy.gold} title="Next turn Gold before bankruptcy" />
    <div className="bd-note">{FORECAST_ASSUMPTIONS}</div>
  </> : null;
  const lastTurn = effectiveTurnLimit(view.turn_limit);
  const continued = !!view.continued_after_victory;
  const shownTurn = endTurn(view);
  const turnTip = continued
    ? `After victory, VP and the turn limit no longer end play. ${CALENDAR_NOTE}`
    : shownTurn >= lastTurn && isScoreGame(view) ? `Final turn. The highest score wins when it ends. ${CALENDAR_NOTE}`
    : `${counted(Math.max(0, lastTurn - shownTurn), 'turn')} until turn ${lastTurn}, when the team with the ${isScoreGame(view) ? 'highest score' : 'most VP'} wins. ${CALENDAR_NOTE}`;
  return (
    <header ref={bar} className="topbar" data-overlay-slot="top-bar">
      <div className="brand">
        <Wordmark height={24} />
      </div>
      <div className="tb-stats">
        {godView ? (
          <span className="obs-god-badge" data-testid="obs-god-badge">{observer.active ? 'Observer' : 'Spectating'} · God view</span>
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
          <Tip content={<><BreakdownTable b={e.gold_per_turn} title="Gold per turn" />{goldNotes}<AskNudge id="gold" when={e.gold_per_turn.total < 0} /></>} summary={goldSummary ? `Gold per turn: ${e.gold_per_turn.total} · ${goldSummary}` : undefined} className="stat gold-stat">
            <YieldIcon k="gold" size={16} />
            <b data-celebration-counter="gold"><Roll value={gold} format={thousands} /><CounterDelta counter="gold" /></b>
            <HoardReadout view={view} gold={gold} />
            <span className={e.gold_per_turn.total < 0 ? 'neg' : 'pos'}>(<Roll value={e.gold_per_turn.total} format={signed} />)</span>
          </Tip>
        )}
        <TombReadout view={view} />
        {warning && e.bankruptcy && (
          <Tip className="gold-warning" content={warning} summary={bankruptcy}>
            <span className="gold-warning-text"><b><Icon name="ui-alert" size={13} className="ui-mark" /> <span className="gw-name">Treasury </span><Quantity value={e.bankruptcy.gold.total} unit="Gold" /><span className="gw-long"> next turn</span></b><span className="gw-long"> {e.bankruptcy.disband ? `${itemName({ kind: 'Unit', unit: e.bankruptcy.disband.kind }, view.players.find((p) => p.id === view.me)?.faction)} will be disbanded` : 'treasury resets to 0'}</span></span>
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
          <span className="pos" data-celebration-counter="science"><Roll value={e.science_per_turn.total} format={signed} /><CounterDelta counter="science" /></span>
        </Tip>
        <SupplyChips view={view} orders={orders} errors={errors} />
        <Tip hoverOnly content="Total population in your cities"><span className="population-counter" data-celebration-counter="population"><Icon name="title-most-populous" size={12} className="count-icon ui-mark" label="Population" /><span className="count-label">Pop. </span><b><Roll value={view.cities.filter((c) => c.owner === view.me && c.detail).reduce((n, c) => n + c.population, 0)} format={thousands} /></b><CounterDelta counter="population" /></span></Tip>
        <Tip content={<>
          <div className="bd-title">{eraName(r.era)} era</div>
          <div>{r.era_known} of {r.era_total} {eraName(r.era)} technologies known. Finishing all technologies in this era enters the next era.</div>
        </>} summary={`${eraName(r.era)} era: ${r.era_known} of ${r.era_total} technologies known`} className="era-chip-tip">
          <span className="era-chip" data-testid="era-chip" aria-label={`${eraName(r.era)} era, ${r.era_known} of ${r.era_total} technologies known`}>
            <span className="era-chip-numeral" aria-hidden="true">{eraNumeral(r.era)}</span>
            <span className="era-chip-name">{eraName(r.era)}</span>
            <small className="era-chip-count">{r.era_known}/{r.era_total}</small>
          </span>
        </Tip>
        <div className="research-slot">
          <button className={`research-chip ${researching || goal || complete ? '' : 'needs'}`}
            title={notice ?? (!researching && goal ? `Heading for ${techName(goal, isIndustryMode(view))}` : undefined)} onClick={() => set({ techOpen: true })}>
            <span className="research-label">Research</span>
            {researching ? <span className="research-chip-plan">
              {pause && <span className="research-chip-pause" data-testid="research-chip-pause">Treatise <small>{pause.resumes === null ? noScience ? 'No Science yet' : 'Needs Science' : `until T${pause.resumes}`}</small></span>}
              {forecasts.slice(0, pause ? 1 : 2).map((f, i, shown) => <span key={f.tech}><span className="research-queue-number">{i + 1}</span> {techName(f.tech, isIndustryMode(view))} <small>{f.arrivalTurn === null ? noScience ? 'No Science yet' : 'Needs Science' : `T${f.arrivalTurn}`}</small>{i === shown.length - 1 && queue.length > shown.length && ` +${queue.length - shown.length}`}</span>)}
            </span> : <b>{goal ? `Heading for ${techName(goal, isIndustryMode(view))}` : complete ? 'Every technology is known' : readOnly ? 'Idle' : 'Choose a technology'}</b>}
            {pending !== null && <span className="pending-dot" aria-label="Pending until Ready" />}
            {/* Progress toward the current technology, as the city panel shows production. */}
            {!pause && researching === r.current && r.current && r.cost ? <span className="research-progress" aria-hidden="true">
              <Fill subject={researching} share={Math.min(1, Math.max(0, researchProgress(forecastView) / r.cost))} />
            </span> : null}
          </button>
        </div>
        </>}
      </div>
      <div className="tb-right">
        {net && (
          <Tip content={connectionTip(net)} className={`net ${net.conn}`}>
            <span className={`conn-dot ${net.conn === 'open' ? 'on' : retrying(net) ? 'warn retrying' : 'warn'}`} />
            <span className="net-word">{connectionWord(net)}</span>
          </Tip>
        )}
        {!godView && !readOnly && <PointReadyChip view={view} orders={orders ?? []} errors={errors ?? []} />}
        <Tip content={<>{turnTip}<TrainingTip /></>} className="turn">
          <b className="turn-year" data-testid="turn-year">{calendarLabel(shownTurn)}</b>
          <span className="turn-meta">
            <span className="turn-sep" aria-hidden="true">·</span>
            <span className="turn-label">Turn</span>
            <span className="turn-number" data-testid="turn-number">{shownTurn}</span>
            {!continued && showsTurnLimit(shownTurn, lastTurn) && <span className={`turn-of${isScoreGame(view) && lastTurn - shownTurn < LAST_TURNS_WARNING ? ' last' : ''}`} data-testid="turn-of">of {lastTurn}</span>}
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

