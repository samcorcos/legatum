import { useEffect, useMemo, useRef, useState } from 'react';
import { Icon } from './bits';
import { relationWith, warDeclaration } from '../diplomacy';
import { coalitionTarget, PACT_AGAINST_YOU_RULE, pactAgainstYouLine } from '../rivalWin';
import { Tip, tipOpen } from './Tip';
import { CoalitionStrip, PactBreakdown } from './RivalWin';
import { pendingDecisions } from '../turnFlow';
import { isReadOnlyObserver, useGame } from '../store';
import { buildTracks } from '../vp';
import { VpPips } from './vpParts';
import { playerInk } from '../theme';
import { buildVpModel, type VpRow } from '../vpModel';
import { usePhoneLayout } from './usePhoneLayout';
import { feel } from '../feel';
import { holdHeadline, holdWords, HoldStrips, type RowRelation } from './VpHoldings';
import { RivalsTable } from './RivalsTable';
import { LeaderRibbon } from './LeaderRibbon';
import { SidebarAgeCards } from './EraObjectives';
import { SidebarFactionGoal } from './FactionGoalProgress';
import { useRowsBelow } from './useRowsBelow';

/** Always-visible victory race (pillar 4): Civ 6 horizontal leader ribbon at top-right with on-demand Rivals table popover and 1-click Score ledger. */
export function VpTrack({ showGoal = false }: { showGoal?: boolean } = {}) {
  const phone = usePhoneLayout();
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
  const model = useMemo(() => (view ? buildVpModel(view, { neutral: observer.active }) : null), [view, observer.active]);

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

  if (!view) return null;
  const finished = view.finished;
  const victoryClosed = view.finished || !!view.continued_after_victory;
  const countdown = !victoryClosed && model?.holds[0];
  const tracks = buildTracks(view, { aliveOnly: true, neutral: observer.active });
  // Incoming offers still awaiting a valid response: the same list as "Respond to offer".
  const incoming = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors })
    .filter((d) => d.kind === 'diplomacy').length;
  // This seat's valid, still-pending declaration (the city card shows the same "War declared").
  const declaredOn = (team: number) => relationWith(view, team)?.state !== 'War' && (orders[seat] ?? []).some((o, i) =>
    o.type === 'DeclareWar' && o.against === team && !(errors[seat] ?? []).some((e) => e.index === i));
  const mine = tracks.find((t) => t.isMine);
  const leader = tracks[0];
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
  const relationOf = (row: VpRow): RowRelation | null => {
    if (fullMap) return null;
    if (row.isMine || row.team === view.team) return null;
    if (declaredOn(row.team)) {
      // A surprise war starts this turn; one that breaks an Alliance starts next turn (the War plate says the same).
      const war = warDeclaration(view, row.team);
      const starts = 'action' in war && war.action.effective_turn > view.turn ? `It starts on turn ${war.action.effective_turn}.` : 'It starts this turn.';
      return { kind: 'war', declared: true, text: 'War declared', title: `Your declaration of War. ${starts}` };
    }
    const relation = relationWith(view, row.team);
    const state = relation?.state ?? 'War';
    // An Alliance offer queued this turn shows on the empire's row too (the coalition strip queues them).
    if (state === 'Peace' && (orders[seat] ?? []).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === row.team)) {
      return { kind: 'peace', text: 'Alliance offered', title: 'At Peace. Your Alliance offer, which they answer next turn' };
    }
    const isNew = state === 'War' && !!newWars?.some((a) => a.kind === 'war' && a.team === row.team);
    const guarantee = !relation?.security && (relation?.guarantee_until ?? 0) > view.turn ? ` ≤${relation!.guarantee_until - 1}` : '';
    return {
      kind: state.toLowerCase() as RowRelation['kind'], isNew,
      text: `${state}${isNew ? ' · new' : ''}${guarantee}`,
      title: relation?.security ? `Alliance protected until turn ${relation.security.protected_until}` : relation?.guarantee_until ? `Peace guaranteed through turn ${relation.guarantee_until - 1}` : state,
    };
  };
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
    set({ diplomacyOpen: true, diplomacyTeam: team });
  };
  // The coalition pact against your own team (rules 97): the leader sees who has joined and how close it is to War.
  const againstYou = !readOnly && view.diplomacy?.pact ? pactAgainstYouLine(view, view.diplomacy.pact) : null;
  const activePerspective = observer.active ? observer.perspective : spectator.unlocked ? spectator.perspective : undefined;

  const raceDetails = <>
    <LeaderRibbon
      view={view}
      model={raceModel!}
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
      onOpenScoreLedger={() => { setRivalsOpen(false); set({ vpExpanded: true }); feel.select(); }}
      incomingDiplomacy={finished || readOnly ? 0 : incoming}
    />
    <div ref={sidebarScroll} className="sidebar-scroll" tabIndex={0} aria-label="Race and turn details">
      {rivalsOpen && (
        <div ref={drawerRef} id="leader-ribbon-drawer" className="lr-popover paper-grain" data-testid="leader-ribbon-popover" role="region" aria-label="Rivals ledger">
          <header className="lr-popover-head vhc-head">
            <h3>Victory race</h3>
            <div className="lr-popover-head-actions">
              <button type="button" className="link" aria-haspopup="dialog" onClick={() => { setRivalsOpen(false); set({ vpExpanded: true }); }}>Score ledger</button>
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
              <button type="button" className="link" onClick={() => { setRivalsOpen(false); set({ diplomacyOpen: true }); }}>
                Diplomacy{incoming ? ` (${incoming})` : ''}
              </button>
            </footer>
          )}
        </div>
      )}
      {!rivalsOpen && !victoryClosed && model!.holds.length > 0 && (
        <div className="race-headline hud-card">
          <HoldStrips view={view} model={model!} named />
        </div>
      )}
      {!rivalsOpen && againstYou && (
        <div className="rv-coalition rv-coalition-against hud-card" data-testid="coalition-against-you" role="status">
          <p className="rv-coalition-line"><Icon name="ui-alert" size={13} />{againstYou.head}</p>
          {againstYou.detail && <Tip as="div" className="rv-coalition-line muted rv-coalition-tip" placement="left" content={<><div>{PACT_AGAINST_YOU_RULE}</div><PactBreakdown view={view} pact={view.diplomacy!.pact!} /></>}>{againstYou.detail}</Tip>}
        </div>
      )}
      {!rivalsOpen && rival && (
        <div className="hud-card lr-coalition-card">
          <CoalitionStrip view={view} rival={rival} />
        </div>
      )}
      {!rivalsOpen && showGoal && !finished && !readOnly && <SidebarFactionGoal view={view} />}
      {!rivalsOpen && !finished && !readOnly && model && <SidebarAgeCards view={view} />}
      {empiresBelow > 0 && <button type="button" className="sidebar-more" data-testid="sidebar-more" onClick={() => sidebarScroll.current?.scrollBy({ top: sidebarScroll.current.clientHeight * 0.8, behavior: 'smooth' })}>+{empiresBelow} more {empiresBelow === 1 ? 'empire' : 'empires'}</button>}
    </div>
  </>;

  return (
    <>
      {phone && <button className="phone-vp-strip" data-overlay-slot="victory-race" aria-label={`Victory race: you ${mine?.vp ?? 0} of ${mine?.target ?? 0} VP; ${countdown ? holdWords(countdown) : `leader ${leader?.vp ?? 0} of ${leader?.target ?? 0} VP`}`}
        aria-haspopup="dialog" onClick={() => { set({ vpExpanded: true }); feel.select(); }}>
        <span aria-hidden="true">You <span data-celebration-counter="vp"><VpPips vp={mine?.vp ?? 0} target={mine?.target ?? 10} perRow={10} mine /></span></span>
        {countdown ? <span className="phone-countdown" aria-hidden="true">
          {!countdown.isMine && <b>{countdown.label}</b>}
          {countdown.isMine ? holdWords(countdown) : holdHeadline(countdown).toLowerCase()} ▾
        </span> : <span aria-hidden="true">Lead <VpPips vp={leader?.vp ?? 0} target={leader?.target ?? 10} perRow={10} mine={!!leader?.isMine} ink={leader?.members[0] ? playerInk(leader.members[0].id) : undefined} /> <span>▾</span></span>}
      </button>}
      {!phone && <section ref={panel} className="panel vp leader-ribbon-dock" aria-label="Victory race" data-overlay-slot="victory-race">
        {raceDetails}
      </section>}
    </>
  );
}
