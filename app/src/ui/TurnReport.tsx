import { openLedger } from '../missions/state';
import { CALENDAR_NOTE, calendarLabel } from '../data';
import { useCelebration } from '../celebrate/MomentLane';
import { useFightsPlaying } from '../celebrate/FightStrip';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { laneDrop } from '../celebrate/laneDrop';
import { hasHeldReportRequest, isGodView, isReadOnlyObserver, stepReport, toggleLastTurnReport, useGame, viewedReport } from '../store';
import {
  CATEGORY_LABEL, contextFromViews, filterLines, groupLines, keepTurns, lineSegments, toneCounts,
  type EventCategory, type ReportFilter, type ReportLine, type Tone,
} from '../format';
import { EmpireMark } from './EmpireIdentity';
import { Icon, Kbd, ToneIcon } from './bits';
import { CATEGORY_ICON } from '../reportIcons';
import { RingMedallion, TreatyEmblem } from './ringMedallion';
import { StarDivider } from './premium';
import { useCoarsePointer } from './useCoarsePointer';
import { Amounts } from './Amounts';
import { RankMark } from './RankMark';

/** Never colour alone: each tone has a mark and words for screen readers. */
const TONE_MARK: Record<Tone, { label: string }> = {
  good: { label: 'Good for you' },
  bad: { label: 'Bad for you' },
  neutral: { label: '' },
};

/** "1 bad · 1 good · 2 other", or just the count when nothing is good or bad. */
export function chipCounts(lines: ReportLine[]): { text: string; tone: Tone }[] {
  const c = toneCounts(lines);
  if (!c.bad && !c.good) return [{ text: String(c.neutral), tone: 'neutral' }];
  return [
    ...(c.bad ? [{ text: `${c.bad} bad`, tone: 'bad' as const }] : []),
    ...(c.good ? [{ text: `${c.good} good`, tone: 'good' as const }] : []),
    ...(c.neutral ? [{ text: `${c.neutral} other`, tone: 'neutral' as const }] : []),
  ];
}

/**
 * The always-visible way back to the turn report (This Turn panel; L). It shows how
 * the last turn went for you, so a hit you missed while the report flashed by is still findable.
 */
export function LastTurnButton({ className = '' }: { className?: string }) {
  const report = useGame((s) => s.report);
  const requested = useGame((s) => s.reportOpen);
  const open = !useReportHeldBack() && requested;
  const seat = useGame((s) => s.seat);
  const godView = useGame(isGodView);
  const touch = useCoarsePointer();
  const views = useGame((s) => s.views);
  const counts = useMemo(() => {
    const view = views?.[seat];
    if (!report || !view) return null;
    const ctx = contextFromViews(null, view);
    return toneCounts(filterLines(report.lines[seat] ?? [], godView ? 'all' : 'team', ctx));
  }, [report, views, seat, godView]);
  return (
    <button className={`btn quiet last-turn ${className}`} disabled={!report} aria-expanded={open}
      onClick={toggleLastTurnReport}
      title={report ? `${open ? 'Close' : 'Open'} the turn report (L)` : 'No report yet: one appears when this turn ends'}>
      <span className="last-turn-label">{`Turn report${report ? ` · T${report.turn}` : ''}`}</span>
      {counts && (counts.bad > 0 || counts.good > 0) && <span className="last-turn-counts">
        {counts.bad > 0 && <span className="chip-count bad"><ToneIcon tone="bad" />{counts.bad}<span className="sr-only"> bad</span></span>}
        {counts.good > 0 && <span className="chip-count good"><ToneIcon tone="good" />{counts.good}<span className="sr-only"> good</span></span>}
      </span>}
      {!touch && <Kbd>L</Kbd>}
    </button>
  );
}

/** Up to 960 px the report takes the left column: over the unit and city panel (touch.css). */
const COLUMN_QUERY = '(min-width: 700px) and (max-width: 960px)';
const matches = (query: string) => !!globalThis.matchMedia?.(query).matches;
const reportTakesColumn = () => matches(COLUMN_QUERY);
/** A media query, followed while the window is resized. */
const useWindowIs = (query: string) => useSyncExternalStore(useCallback((changed: () => void) => {
  const media = globalThis.matchMedia?.(query);
  media?.addEventListener?.('change', changed);
  return () => media?.removeEventListener?.('change', changed);
}, [query]), () => matches(query), () => false);
/** Up to this height a story card leaves the report under it a heading and no whole line to read (#2535). */
const SHORT_QUERY = '(max-height: 800px)';
/**
 * Is a requested report waiting for the turn's story cards? The first card always holds it; a tall window then shows it
 * under the later ones, a short one shows it once they end. A card reopened from the report's own line leaves it up.
 */
function useReportHeldBack(embedded = false): boolean {
  const { active, holding } = useCelebration();
  const reopened = useGame((s) => !!s.unlockReopen || !!s.eraReopen);
  const researching = useGame((s) => s.techOpen && hasHeldReportRequest(s));
  const short = useWindowIs(SHORT_QUERY);
  return researching || holding || (short && !embedded && !reopened && !!active && active.tier !== 'minor');
}

/** Drawer with a turn's events, grouped and filterable, steppable through recent turns; click a line to jump there. */
export function TurnReport({ embedded = false }: { embedded?: boolean }) {
  const report = useGame(viewedReport);
  const latest = useGame((s) => s.report);
  const history = useGame((s) => s.reportHistory);
  const reportFocus = useGame((s) => s.reportFocus);
  const requested = useGame((s) => s.reportOpen);
  const godView = useGame(isGodView);
  // An observer and an eliminated player have no This Turn panel to name.
  const observing = useGame(isReadOnlyObserver);
  // Someone watching AI empires has no side: the playback bar picks whose news this is, so there is no Mine or Team.
  const watching = useGame((s) => s.observer.active);
  const heldBack = useReportHeldBack(embedded);
  const open = requested && !heldBack;
  const seat = useGame((s) => s.seat);
  const views = useGame((s) => s.views);
  const set = useGame((s) => s.set);
  const jumpTo = useGame((s) => s.jumpTo);
  const touch = useCoarsePointer();
  // Null until the player picks: the phone's sheet then opens on Everyone when the team's view has nothing to say.
  const [picked, setFilter] = useState<ReportFilter | null>(() => (godView ? 'all' : embedded ? null : 'team'));
  useEffect(() => { if (godView) setFilter('all'); }, [godView]);
  const [hidden, setHidden] = useState<Set<EventCategory>>(new Set(['movement']));
  const [expanded, setExpanded] = useState<number | null>(null);
  // Phone sheet: the filters fold into one control so the events lead (playtest-6 H3).
  const [filtersOpen, setFiltersOpen] = useState(false);
  const closeButton = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLElement>(null);
  const storyCard = useCelebration().active, fighting = useFightsPlaying();
  // A wide leader ribbon (8 empires at 1000 px) reaches over the report: move the report below it (#2167). Measured again
  // as a story card or the fight strip above it leaves, before the camera reads where the report stands (#2535).
  useLayoutEffect(() => {
    if (!open || !report || embedded) return;
    const el = panelRef.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    const ribbon = game.querySelector<HTMLElement>('.leader-ribbon');
    if (!ribbon) return;
    let drop = 0;
    const measure = () => {
      drop = laneDrop(el.getBoundingClientRect(), ribbon.getBoundingClientRect(), drop);
      game.style.setProperty('--report-drop', `${drop}px`);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    observer.observe(ribbon);
    // The fight strip comes and goes in the lane above, and moves the report without resizing it.
    const lane = game.querySelector('.moment-lane');
    if (lane) observer.observe(lane);
    window.addEventListener('resize', measure);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', measure);
      game.style.removeProperty('--report-drop');
    };
  }, [open, report, embedded, storyCard, fighting]);
  useEffect(() => {
    if (!open || !reportFocus) return;
    setFilter('team');
    setHidden((old) => { const next = new Set(old); next.delete(reportFocus); return next; });
    const frame = requestAnimationFrame(() => document.querySelector(`.report-group[data-category="${reportFocus}"]`)?.scrollIntoView({ block: 'nearest', behavior: 'instant' }));
    return () => cancelAnimationFrame(frame);
  }, [open, reportFocus, report]);
  // A tall window can show the drawer under a second card. Keep the request until
  // the story ends so that card's Choose research can still put the drawer back.
  useEffect(() => {
    if (((open && !storyCard) || !requested) && useGame.getState().heldReportRequest) set({ heldReportRequest: undefined });
  }, [open, requested, storyCard, set]);
  // A closed report reopens on the latest turn, and its arrow leaves the map.
  useEffect(() => {
    if (!requested) set({ reportTurn: null, reportArrow: null });
  }, [requested, set]);
  // Choosing something closes the report where it hides the panel, also while a celebration still holds the report back:
  // the choice ends the celebration, and the report would open over the panel just chosen. Picking the same thing again
  // counts: callers pass a new object to `select`.
  useEffect(() => {
    if (!requested || embedded) return;
    return useGame.subscribe((s, prev) => {
      if (s.reportOpen && s.selection && s.selection !== prev.selection && reportTakesColumn()) set({ reportOpen: false });
    });
  }, [requested, embedded, set]);
  useEffect(() => { setExpanded(null); }, [report]);
  // An opened line's detail is brought into view (#2174: near the bottom at 1000x600 it opened below the fold).
  // 'nearest' leaves the list where it is when the detail is already fully visible.
  useEffect(() => {
    if (expanded !== null) document.getElementById(`report-details-${expanded}`)?.scrollIntoView?.({ block: 'nearest', behavior: 'instant' });
  }, [expanded]);
  useEffect(() => {
    if (!open || !report) return;
    // The report is a non-modal drawer: it opens after most turns without taking focus, so arrows
    // keep panning and Return keeps selecting decisions. Opened from the game menu (a keyboard path), it
    // takes focus and gives it back.
    const opener = document.activeElement as HTMLElement | null;
    if (!opener?.closest('.menu')) return;
    closeButton.current?.focus();
    return () => { if (opener?.isConnected) opener.focus({ preventScroll: true }); };
  }, [open, !!report]); // eslint-disable-line react-hooks/exhaustive-deps

  const seatView = views?.[seat];
  const ctx = useMemo(() => (seatView ? contextFromViews(null, seatView) : null), [seatView]);
  // Alone on a team, Team says the same as Mine: a phone offers only Mine and Everyone.
  const solo = embedded && !!ctx && ctx.team.length <= 1;
  const teamShows = (f: ReportFilter) => !!report && !!ctx && groupLines(filterLines(report.lines[seat] ?? [], f, ctx)).some((g) => !hidden.has(g.category));
  const auto: ReportFilter = solo ? 'mine' : 'team';
  const filter: ReportFilter = watching ? 'all' : picked === null ? (teamShows(auto) ? auto : 'all') : solo && picked === 'team' ? 'mine' : picked;
  const lines = report && ctx ? filterLines(report.lines[seat] ?? [], filter, ctx) : [];
  const groups = groupLines(lines);
  if (!open || !report) return null;
  // The category controls and event list must count the same Mine / Team / Everyone scope.
  const shownGroups = groups.filter(({ category }) => !hidden.has(category));
  const hiddenCount = groups.length - shownGroups.length;
  const index = history.findIndex((r) => r.turn === report.turn);
  const older = index > 0 ? history[index - 1] : null;
  const newer = index >= 0 && index < history.length - 1 ? history[index + 1] : null;
  const isLatest = report === latest;
  const close = () => set({ reportOpen: false });
  const turnsAgo = (latest?.turn ?? report.turn) - report.turn;
  const age = !isLatest && <span className="report-age">{turnsAgo} turn{turnsAgo === 1 ? '' : 's'} ago</span>;
  const show = (l: ReportLine) => {
    if (!l.at) return;
    jumpTo(l.at, true);
    // A fight of the last turn replays on the map (#2097 Part 2); an older one, or with animations off, gets the arrow.
    const fight = l.category === 'combat' || l.category === 'losses';
    if (fight && !(isLatest && useGame.getState().replayFight(l.at))) set({ reportArrow: { from: l.from ?? null, to: l.at, seq: Date.now() } });
  };

  return (
    <aside ref={panelRef} className="report" data-dismissible="report" data-overlay-slot={embedded ? undefined : 'story-report'} aria-label="Turn report" data-report-turn={report.turn} onKeyDown={(e) => {
      if (e.key === 'Escape' && !e.repeat) { e.preventDefault(); e.stopPropagation(); close(); }
    }}>
      <div className={`report-head${embedded ? ' compact' : ''}`}>
        <div className="report-head-main">
          {!embedded && <div className="report-title"><h3>Turn report</h3>{age}</div>}
          <div className="report-stepper" role="group" aria-label="Turn">
            <button className="icon-btn report-step" disabled={!older} onClick={() => stepReport(-1)}
              aria-label={older ? `Previous turn: turn ${older.turn}` : 'No earlier report'} title={older ? `Turn ${older.turn} ([)` : `Reports are kept for the last ${history.length} turns`}>{'\u25C0\uFE0E'}</button>
            <span className="report-turn" title={CALENDAR_NOTE}>Turn {report.turn} · {calendarLabel(report.turn)}{embedded && age}</span>
            <button className="icon-btn report-step" disabled={!newer} onClick={() => stepReport(1)}
              aria-label={newer ? `Next turn: turn ${newer.turn}` : 'This is the latest report'} title={newer ? `Turn ${newer.turn} (])` : 'Latest report'}>{'\u25B6\uFE0E'}</button>
          </div>
        </div>
        {embedded && <button className="btn quiet report-filter-toggle" aria-expanded={filtersOpen} aria-controls="report-filters"
          onClick={() => setFiltersOpen(!filtersOpen)}>
          Filter <span className="muted">{filter === 'mine' ? 'Mine' : filter === 'team' ? 'Team' : 'Everyone'}{hiddenCount > 0 ? ` · ${hiddenCount} hidden` : ''}</span> <Icon name={filtersOpen ? 'ui-chevron-up' : 'ui-chevron-down'} size={12} className="ui-mark" />
        </button>}
        {!embedded && <button ref={closeButton} className="icon-btn" onClick={close} aria-label="Close report" title="Close (Esc, or L)">
          <Icon name="ui-cross" size={14} />
        </button>}
      </div>
      <div className="report-filters" id="report-filters" hidden={embedded && !filtersOpen}>
        {!watching && <div className="seg small">
          {((solo ? ['mine', 'all'] : ['mine', 'team', 'all']) as ReportFilter[]).map((f) => (
            <button key={f} className={filter === f ? 'on' : ''} aria-pressed={filter === f} onClick={() => setFilter(f)}>
              {f === 'mine' ? 'Mine' : f === 'team' ? 'Team' : 'Everyone'}
            </button>
          ))}
        </div>}
        <div className="chips">
          {groups.map(({ category: c, lines: categoryLines }) => (
            <button
              key={c}
              className={`chip ${hidden.has(c) ? '' : 'on'}`}
              aria-pressed={!hidden.has(c)}
              data-category={c}
              onClick={() => {
                const n = new Set(hidden);
                if (n.has(c)) n.delete(c);
                else n.add(c);
                setHidden(n);
              }}
            >
              <span aria-hidden="true" className="chip-icon"><RingMedallion icon={CATEGORY_ICON[c]} tone="neutral" size={18} /></span>
              {CATEGORY_LABEL[c]}{' '}
              {chipCounts(categoryLines).map((p, i) => <span key={i} className={`chip-count ${p.tone}`}>{i > 0 && <span className="muted"> · </span>}{p.tone !== 'neutral' && <ToneIcon tone={p.tone} />}{p.text}</span>)}
            </button>
          ))}
        </div>
      </div>
      <div className="report-body">
        {shownGroups.length === 0 && (
          <div className="muted report-empty">{filter === 'all' && hiddenCount === 0 ? `Nothing happened on turn ${report.turn}.` : 'Nothing to report with these filters.'}</div>
        )}
        {shownGroups.map((g, gi) => (
            <div key={g.category} className="report-group" data-category={g.category}>
              {gi > 0 && <StarDivider className="report-sd" />}
              <div className="report-cat">
                <RingMedallion icon={CATEGORY_ICON[g.category]} tone="neutral" size={22} />
                <span>{CATEGORY_LABEL[g.category]}</span>
              </div>
              {g.lines.map((l, i) => {
                const id = lines.indexOf(l) * 1000 + i;
                const isOpen = expanded === id;
                const detailsId = `report-details-${id}`;
                const Line = l.at || l.details.length || l.reopenTech || l.reopenEra ? 'button' : 'div';
                const mark = TONE_MARK[l.tone];
                return (
                  <div
                    key={i}
                    className={`rline ${l.tone} w${l.weight} ${l.at || l.reopenTech || l.reopenEra ? 'jump' : ''}`}
                    data-tone={l.tone}
                  >
                    <Line className="rline-text"
                      aria-expanded={l.details.length ? isOpen : undefined}
                      aria-controls={l.details.length ? detailsId : undefined}
                      title={l.reopenTech ? 'Show the unlock card again' : l.reopenEra ? (l.reopenEra.age != null ? 'Show the score check again' : 'Show the era card again') : l.at ? (l.from ? 'Show on the map, with an arrow from the attacker' : 'Show on the map') : undefined}
                      onClick={() => {
                        if (l.reopenTech) { useGame.getState().reopenUnlock(l.reopenTech); return; }
                        if (l.reopenEra) { useGame.getState().reopenEra(l.reopenEra.era, l.reopenEra.first, l.reopenEra.age); return; }
                        show(l);
                        if (l.details.length) setExpanded(isOpen ? null : id);
                      }}
                    >
                      <span className="rline-main">
                        <span className={`rline-tone ${l.tone}`} aria-hidden="true">{l.treaty ? <TreatyEmblem kind={l.treaty} size={26} /> : <RingMedallion icon={l.icon ?? CATEGORY_ICON[l.category]} tone={l.tone} size={26} />}</span>
                        {mark.label && <span className="sr-only">{mark.label}: </span>}
                        {l.empire !== undefined && seatView && <EmpireMark view={seatView} team={l.empire} size={18} />}
                        {l.promotion && <RankMark level={l.promotion.level} faction={l.promotion.faction} compact />}
                        <span>
                          {lineSegments(l).map((p, k) => p.tone
                            ? <b key={k} className={`hp-delta ${p.tone}`}>{p.text}</b>
                            : p.literal
                              ? <span key={k}>{p.text}</span>
                              : <span key={k}><Amounts text={keepTurns(p.text)} /></span>)}
                        </span>
                      </span>
                      {l.details.length > 0 && <span className="rline-more">{isOpen ? '−' : '+'}</span>}
                    </Line>
                    {l.at && <button className="link rline-show-map" onClick={() => show(l)}>Show on map</button>}
                    {l.reopenTech && <button className="link rline-show-card" onClick={() => useGame.getState().reopenUnlock(l.reopenTech!)}>Show card</button>}
                    {l.reopenEra && <button className="link rline-show-card" onClick={() => useGame.getState().reopenEra(l.reopenEra!.era, l.reopenEra!.first, l.reopenEra!.age)}>{l.reopenEra.age != null ? 'Show score check' : 'Show card'}</button>}
                    {l.openLedger && <button className="link rline-show-card" onClick={openLedger}>Score ledger</button>}
                    {l.reopenHold && <button className="link rline-show-card" onClick={() => set({ holdReopen: l.reopenHold! })}>Show card</button>}
                    {l.openInboxTeam !== undefined && <button className="btn" onClick={() => set({
                      diplomacyOpen: true, diplomacyTeam: l.openInboxTeam!, reportOpen: false,
                    })}>Open Diplomacy</button>}
                    {l.findResource && seatView?.diplomacy?.deals && <button className="btn" data-testid="report-find-resource" onClick={() => set({
                      diplomacyOpen: true, diplomacyTab: 'trade', dealsTab: 'buy', dealsResource: l.findResource!, reportOpen: false, techOpen: false,
                    })}>Find {l.findResource}</button>}
                    {l.renewLease && seatView?.diplomacy?.deals && (() => {
                      const partnerTeam = seatView.players.find((p) => p.id === l.renewLease!.from && p.alive)?.team;
                      if (partnerTeam === undefined) return null;
                      return <button className="btn" data-testid="report-renew-lease" onClick={() => set({
                        diplomacyOpen: false,
                        reportOpen: false,
                        techOpen: false,
                        diplomacyTakeover: {
                          mode: 'deal',
                          team: partnerTeam,
                          kind: 'Trade',
                          resources: [{ resource: l.renewLease!.resource, amount: -l.renewLease!.amount }],
                        },
                      })}>Renew</button>;
                    })()}
                    {l.details.length > 0 && (
                      <div id={detailsId} className="rline-details" hidden={!isOpen}>
                        {l.details.map((d, k) => (
                          <div key={k}><Amounts text={d} /></div>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
      </div>
      {!touch && <div className="report-foot muted">Reopen any time: <b>Turn report</b>{observing ? '' : ' in This Turn,'} or <Kbd>L</Kbd></div>}
    </aside>
  );
}
