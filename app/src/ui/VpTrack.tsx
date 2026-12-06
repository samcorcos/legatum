import { useMemo, useRef } from 'react';
import { Icon } from './bits';
import { relationWith, warDeclaration } from '../diplomacy';
import { coalitionTarget, PACT_AGAINST_YOU_RULE, pactAgainstYouLine } from '../rivalWin';
import { Tip } from './Tip';
import { CoalitionStrip, PactBreakdown } from './RivalWin';
import { pendingDecisions } from '../turnFlow';
import { isReadOnlyObserver, useGame } from '../store';
import { buildTracks } from '../vp';
import { buildVpModel, type VpRow } from '../vpModel';
import { usePhoneLayout } from './usePhoneLayout';
import { feel } from '../feel';
import { HoldStrips, type RowRelation } from './VpHoldings';
import { RivalsTable } from './RivalsTable';
import { SidebarAgeCards } from './EraObjectives';
/** Always-visible victory race (pillar 4): every empire's VP, Peace or War and public numbers at a glance (`RivalsTable`). "Score ledger" opens the sheet. */
export function VpTrack() {
  const phone = usePhoneLayout();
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
  const model = useMemo(() => (view ? buildVpModel(view) : null), [view]);
  if (!view) return null;
  const finished = view.finished;
  const victoryClosed = view.finished || !!view.continued_after_victory;
  const tracks = buildTracks(view, { aliveOnly: true });
  // Incoming offers still awaiting a valid response: the same list as "Respond to offer".
  const incoming = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors })
    .filter((d) => d.kind === 'diplomacy').length;
  // This seat's valid, still-pending declaration (the city card shows the same "War declared").
  const declaredOn = (team: number) => relationWith(view, team)?.state !== 'War' && (orders[seat] ?? []).some((o, i) =>
    o.type === 'DeclareWar' && o.against === team && !(errors[seat] ?? []).some((e) => e.index === i));
  const mine = tracks.find((t) => t.isMine);
  const leader = tracks[0];
  // A runaway leader (3 VP ahead of the next team, or close to winning) gets the coalition strip under its row.
  const rival = !victoryClosed && !readOnly ? coalitionTarget(view) : null;
  const fullMap = (observer.active && observer.perspective === 'god') || (spectator.unlocked && spectator.perspective === 'god');
  // A seat's relation with a team, as its row shows it; a declaration queued this turn reads as on the city card.
  const relationOf = (row: VpRow): RowRelation | null => {
    if (fullMap) return null;
    if (row.isMine) return null;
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
      const row = model!.rows.find((r) => r.team === team);
      const target = row?.members[0]?.id;
      if (target !== undefined) {
        setObserverPerspective(observer.perspective === target ? 'god' : target);
      }
      return;
    }
    if (spectator.unlocked) {
      const row = model!.rows.find((r) => r.team === team);
      const target = row?.members[0]?.id;
      if (target !== undefined) {
        setSpectatorPerspective(spectator.perspective === target ? 'god' : target);
      }
      return;
    }
    if (readOnly) return;
    set({ diplomacyOpen: true, diplomacyTeam: team });
  };
  // The coalition pact against your own team (rules 97): the leader sees who has joined and how close it is to War.
  const againstYou = !readOnly && view.diplomacy?.pact ? pactAgainstYouLine(view, view.diplomacy.pact) : null;
  const activePerspective = observer.active ? observer.perspective : spectator.unlocked ? spectator.perspective : undefined;
  const raceDetails = <>
      <header className="ph vhc-head">
        <h3>Victory race</h3>
        <button className="link" aria-haspopup="dialog" onClick={() => set({ vpExpanded: true })}>Score ledger</button>
      </header>
      {!victoryClosed && model!.holds.length > 0 && <div className="race-headline">
        <HoldStrips model={model!} named />
      </div>}
      {againstYou && <div className="rv-coalition rv-coalition-against" data-testid="coalition-against-you" role="status">
        <p className="rv-coalition-line"><Icon name="ui-alert" size={13} />{againstYou.head}</p>
        {againstYou.detail && <Tip as="div" className="rv-coalition-line muted rv-coalition-tip" placement="left" content={<><div>{PACT_AGAINST_YOU_RULE}</div><PactBreakdown view={view} pact={view.diplomacy!.pact!} /></>}>{againstYou.detail}</Tip>}
      </div>}
      <RivalsTable
        view={view}
        model={model!}
        relationOf={relationOf}
        onOpen={onRowClick}
        observerPerspective={activePerspective}
        below={rival ? { team: rival.team, node: <CoalitionStrip view={view} rival={rival} /> } : null}
      />
      {!finished && !readOnly && <footer className="vp-foot rivals-foot">
        <button className="link" onClick={() => set({ diplomacyOpen: true })}>Diplomacy{incoming ? ` (${incoming})` : ''}</button>
      </footer>}
      {!finished && !readOnly && model && <SidebarAgeCards view={view} />}
  </>;
  return (
    <>
    {phone && <button className="phone-vp-strip" data-overlay-slot="victory-race" aria-label={`Victory race: you ${mine?.vp ?? 0} of ${mine?.target ?? 0} VP; leader ${leader?.vp ?? 0} of ${leader?.target ?? 0} VP`}
      aria-haspopup="dialog" onClick={() => { set({ vpExpanded: true }); feel.select(); }}>
      <span>You <b data-celebration-counter="vp">{mine?.vp ?? 0}/{mine?.target ?? 0}</b></span>
      <span>Lead {leader?.vp ?? 0}/{leader?.target ?? 0} <span aria-hidden="true">▾</span></span>
    </button>}
    {!phone && <section ref={panel} className="panel vp" aria-label="Victory race" data-overlay-slot="victory-race" style={{ ['--vp-teams' as string]: tracks.length }}>
      {raceDetails}
    </section>}
    </>
  );
}
