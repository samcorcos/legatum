import { AskNudge } from './ask/AskLink';
import { useEffect, useMemo, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { Icon } from './bits';
import { coalitionTarget, NEAR_VP, PACT_AGAINST_YOU_RULE, pactAgainstYouLine } from '../rivalWin';
import { Tip, tipOpen } from './Tip';
import { CoalitionStrip, PactBreakdown } from './RivalWin';
import { pendingDecisions } from '../turnFlow';
import { showEmpire } from '../map/empireOpen';
import { isReadOnlyObserver, useGame } from '../store';
import { effectiveTurnLimit, showsTurnLimit } from '../data';
import { FIGHT_RULE, FIGHT_TO_WIN } from '../vp';
import { buildVpModel, type VpRow } from '../vpModel';
import { feel } from '../feel';
import { HoldStrips, rowRelation, type RowRelation } from './VpHoldings';
import { RivalsTable } from './RivalsTable';
import { hasCharts } from '../postgame';
import { ChartsDialog } from './ChartsDialog';
import { LeaderRibbon } from './LeaderRibbon';
import { useRowsBelow } from './useRowsBelow';
import { SidebarMissions } from '../missions/SidebarMissions';
import { missionsLaid } from '../missions/model';
import { openLedger } from '../missions/state';
import { useEmpirePanel } from '../map/empirePanelShown';

/** Always-visible victory race (pillar 4): Civ 6 horizontal leader ribbon at top-right with on-demand Rivals table popover and 1-click Score ledger. */
export function VpTrack({ showGoal = false, inPanel = false }: { showGoal?: boolean; /** In the Empire view's panel, which shows the race in place of the sidebar. */ inPanel?: boolean } = {}) {
  const panelShown = useEmpirePanel((s) => s.shown);
  const sidebarScroll = useRef<HTMLDivElement>(null);
  const empiresBelow = useRowsBelow(sidebarScroll, '.rv-row');
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const observer = useGame((s) => s.observer);
  const spectator = useGame((s) => s.spectator);
  const readOnly = useGame(isReadOnlyObserver);
  const setObserverPerspective = useGame((s) => s.observerSetPerspective);
  const setSpectatorPerspective = useGame((s) => s.setSpectatorPerspective);
  const set = useGame((s) => s.set);
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  // Wars declared on you in the turn that just resolved read "War · new" until the next one.
  const newWars = useGame((s) => s.report?.alarms?.[s.seat]);
  const panel = useRef<HTMLElement>(null);
  const drawerRef = useRef<HTMLDivElement>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const [rivalsOpen, setRivalsOpen] = useState(false);
  const [chartsOpen, setChartsOpen] = useState(false);
  const model = useMemo(() => (view ? buildVpModel({ ...view, players: missionsLaid(view, orders[seat] ?? []).players }, { neutral: observer.active }) : null), [view, orders, seat, observer.active]);

  const restoreOpenerFocus = () => {
    const opener = openerRef.current?.isConnected
      ? openerRef.current
      : panel.current?.querySelector<HTMLElement>('[data-testid="leader-ribbon-toggle"]');
    opener?.focus({ preventScroll: true });
  };

  useEffect(() => {
    if (!rivalsOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
      if (document.querySelector('dialog[open], [data-game-overlay]')) return;
      if (e.key === 'Escape') {
        if (tipOpen()) return;
        e.preventDefault();
        e.stopPropagation();
        const active = document.activeElement;
        const wasInDrawer = !!(drawerRef.current && active instanceof Node && drawerRef.current.contains(active));
        setRivalsOpen(false);
        if (wasInDrawer) restoreOpenerFocus();
        return;
      }
      if (e.key === 'Enter' && !e.shiftKey) {
        const target = e.target as HTMLElement | null;
        // Only intercept gameplay Return on the map/page surface; preserve native Return on any focused control.
        const onGameSurface = target === document.body || target === document.documentElement || !!target?.matches?.('[data-game-map]');
        if (!onGameSurface) return;
        e.preventDefault();
        e.stopPropagation();
        setRivalsOpen(false);
      }
    };
    const onPointerDown = (e: PointerEvent) => {
      if (panel.current && !panel.current.contains(e.target as Node)) {
        setRivalsOpen(false);
      }
    };
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('pointerdown', onPointerDown, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('pointerdown', onPointerDown, true);
    };
  }, [rivalsOpen]);

  if (!view || panelShown !== inPanel) return null;
  const finished = view.finished;
  const victoryClosed = view.finished || !!view.continued_after_victory;
  // Incoming offers still awaiting a valid response: the same list as "Answer offer".
  const incoming = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors })
    .filter((d) => d.kind === 'diplomacy').length;
  // A runaway leader (3 VP ahead of the next team, or close to winning) gets the coalition strip.
  const rival = !victoryClosed && !readOnly ? coalitionTarget(view) : null;
  const fullMap = (observer.active && observer.perspective === 'god') || (spectator.unlocked && spectator.perspective === 'god');
  // In God view (Observer or Spectator), there is no personal seat: drop an eliminated Seat 0 across both
  // LeaderRibbon and RivalsTable so fallen empires never appear or offer an inspect-perspective action.
  const isMemberAlive = (id: number) => !!view.players.find((p) => p.id === id)?.alive;
  const raceModel = fullMap && model
    ? { ...model, rows: model.rows.filter((r) => r.members.some((m) => isMemberAlive(m.id))) }
    : model;
  // A seat's relation with a team, as its row shows it; a declaration queued this turn reads as on the city card.
  const relationOf = (row: VpRow): RowRelation | null =>
    fullMap ? null : rowRelation(view, row, orders[seat] ?? [], errors[seat] ?? [], newWars);
  const onRowClick = (team: number) => {
    if (observer.active) {
      const row = raceModel!.rows.find((r) => r.team === team);
      const target = row?.members.find((m) => isMemberAlive(m.id))?.id;
      if (target !== undefined) {
        setObserverPerspective(observer.perspective === target ? 'god' : target);
      }
      return;
    }
    if (spectator.unlocked) {
      const row = raceModel!.rows.find((r) => r.team === team);
      const target = row?.members.find((m) => isMemberAlive(m.id))?.id;
      if (target !== undefined) {
        setSpectatorPerspective(spectator.perspective === target ? 'god' : target);
      }
      return;
    }
    if (readOnly) return;
    setRivalsOpen(false);
    if (!showEmpire(team)) set({ diplomacyOpen: true, diplomacyTeam: team });
  };
  // The coalition pact against your own team (rules 97): the leader sees who has joined and how close it is to War.
  const againstYou = !readOnly && view.diplomacy?.pact ? pactAgainstYouLine(view, view.diplomacy.pact) : null;
  const activePerspective = observer.active ? observer.perspective : spectator.unlocked ? spectator.perspective : undefined;

  // The strip goes to the top of the open table: the table's sticky footer would cover the end of a tall one.
  const showCoalitionDetails = () => {
    flushSync(() => setRivalsOpen(true));
    const strip = drawerRef.current?.querySelector<HTMLElement>('[data-testid="coalition-strip"]');
    strip?.scrollIntoView({ block: 'start' });
    strip?.focus({ preventScroll: true });
    feel.select();
  };
  // Close to an ending it cannot win: say so with the race panel shut too.
  const own = !readOnly && !victoryClosed ? raceModel?.rows.find((r) => r.isMine) : undefined;
  const mustFight = !!own && !own.fought && (own.vp >= own.target - NEAR_VP || showsTurnLimit(view.turn, effectiveTurnLimit(view.turn_limit)));

  const openCharts = () => {
    setRivalsOpen(false);
    if (finished) useGame.getState().openGameReport(); else setChartsOpen(true);
    feel.select();
  };

  const raceDetails = <>
    <LeaderRibbon
      view={view}
      model={raceModel!}
      compact={inPanel}
      relationOf={relationOf}
      onOpen={onRowClick}
      observerPerspective={activePerspective}
      rivalsOpen={rivalsOpen}
      onToggleRivals={(trigger) => {
        setRivalsOpen((open) => {
          if (!open) openerRef.current = trigger ?? null;
          return !open;
        });
        feel.select();
      }}
      onOpenScoreLedger={() => { setRivalsOpen(false); openLedger(); feel.select(); }}
      incomingDiplomacy={finished || readOnly ? 0 : incoming}
    />
    <div ref={sidebarScroll} className="sidebar-scroll" tabIndex={0} aria-label="Race and turn details">
      {rivalsOpen && (
        <div ref={drawerRef} id="leader-ribbon-drawer" className="lr-popover paper-grain" data-testid="leader-ribbon-popover" role="region" aria-label="Rivals ledger">
          <header className="lr-popover-head vhc-head">
            <h3>Victory race</h3>
            <div className="lr-popover-head-actions">
              {hasCharts(view) && <button type="button" className="link" aria-haspopup="dialog" onClick={openCharts}>Charts</button>}
              <button type="button" className="link" aria-haspopup="dialog" onClick={() => { setRivalsOpen(false); openLedger(); }}>Score ledger</button>
              <button type="button" className="lr-popover-close" aria-label="Close Rivals table" onClick={() => { setRivalsOpen(false); restoreOpenerFocus(); }}>×</button>
            </div>
          </header>
          {!victoryClosed && model!.holds.length > 0 && (
            <div className="race-headline">
              <HoldStrips view={view} model={model!} named />
            </div>
          )}
          <RivalsTable
            view={view}
            model={raceModel!}
            relationOf={relationOf}
            onOpen={onRowClick}
            observerPerspective={activePerspective}
            below={rival ? { team: rival.team, node: <CoalitionStrip view={view} rival={rival} /> } : null}
          />
          {!finished && !readOnly && (
            <footer className="vp-foot rivals-foot">
              <button type="button" className="link" onClick={() => { setRivalsOpen(false); if (!showEmpire(null)) set({ diplomacyOpen: true }); }}>
                Diplomacy{incoming ? ` (${incoming})` : ''}
              </button>
              <AskNudge id="win" when={!victoryClosed && raceModel!.rows.some((r) => r.isMine && r.vp === 0)} />
            </footer>
          )}
        </div>
      )}
      {!rivalsOpen && !victoryClosed && model!.holds.length > 0 && (
        <div className="race-headline hud-card">
          <HoldStrips view={view} model={model!} named />
        </div>
      )}
      {!rivalsOpen && mustFight && (
        <Tip as="div" hoverOnly placement="left" className="hud-card race-fight" content={FIGHT_RULE}><Icon name="mark-lock" size={12} />{FIGHT_TO_WIN}</Tip>
      )}
      {!rivalsOpen && againstYou && (
        <div className="rv-coalition rv-coalition-against hud-card" data-testid="coalition-against-you" role="status">
          <p className="rv-coalition-line"><Icon name="ui-alert" size={13} />{againstYou.head}</p>
          {againstYou.detail && <Tip as="div" className="rv-coalition-line muted rv-coalition-tip" placement="left" content={<><div>{PACT_AGAINST_YOU_RULE}</div><PactBreakdown view={view} pact={view.diplomacy!.pact!} /></>}>{againstYou.detail}</Tip>}
        </div>
      )}
      {!rivalsOpen && rival && (
        <div className="hud-card lr-coalition-card">
          {/* Only the sidebar folds orders away beside a city alert. The Empire view's panel shows every one in full. */}
          <CoalitionStrip view={view} rival={rival} onDetails={inPanel ? undefined : showCoalitionDetails} />
        </div>
      )}
      {!rivalsOpen && showGoal && <SidebarMissions view={view} />}


      {empiresBelow > 0 && <button type="button" className="sidebar-more" data-testid="sidebar-more" onClick={() => sidebarScroll.current?.scrollBy({ top: sidebarScroll.current.clientHeight * 0.8, behavior: 'smooth' })}>+{empiresBelow} more {empiresBelow === 1 ? 'empire' : 'empires'}</button>}
    </div>
  </>;

  return (
    <section ref={panel} className={inPanel ? 'ep-race' : 'panel vp leader-ribbon-dock'} aria-label="Victory race" data-overlay-slot={inPanel ? undefined : 'victory-race'}>
      {raceDetails}
      {chartsOpen && !finished && <ChartsDialog view={view} neutral={fullMap} onClose={() => { setChartsOpen(false); restoreOpenerFocus(); }} />}
    </section>
  );
}
