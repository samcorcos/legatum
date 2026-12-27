// The goal rites that are one-time actions: the Swarm (the Aztecs' New Fire), Japan's Sakoku vow, the Athens' broadcast, the
// Celts's Call the warbands, Egypt's Royal Tomb (built and paused) and Sparta's retirement of a veteran. The race panel carries the
// action row (where the goals live; Sparta also offers retirement on the veteran itself),
// a confirm dialog says what the action does and costs before it is
// ordered (and the map marks it), and the order stays pending, undoable, until the turn ends.
// Rules live in the core (`rules::actions`); every number here comes from the view, and the
// wording of the goal from `FACTION_GOAL`.
import { forMission, goalRuleIn, goalVpIn, greatDeedOpen, missionsOn } from '../missions/model';
import { useEffect, useId, useRef } from 'react';
import { FACTION_GOAL, FACTION_INFO, RULES, SWARM_GOAL, factionGoalTerms, itemName } from '../data';
import { empireIfMet, empireOfPlayer, unmetPlayer } from '../empires';
import { empireHolds } from '../resources';
import { answerDecision } from '../notice';
import { clearAction, pendingRetire, retireEntry, retireProgress, sakokuDiffusion, swarmRows, swarmTotals, wildRows } from '../goalActions';
import { effectiveProduction } from '../orders';
import { tombSiteName } from '../goalCities';
import { useGame } from '../store';
import { goalActionState, goalDialogScores, goalRow, goalDialogAvailable, goalDialogBlocker, goalDialogButton, goalDialogFor, goalDialogHeading, goalDialogOrder } from '../goalActionModel';
import { playerColor } from '../theme';
import type { PlayerView } from '../types';
import { Amount } from './Amounts';
import { Icon, Kbd } from './bits';
import { CostChip, ForYouLine } from './CostChip';
import { PortraitFrame, PortraitRoundel, Ribbon } from './premium';
import { ProgressBar } from './ProgressBar';
import { RingMedallion } from './ringMedallion';
import { closeTips, Tip } from './Tip';
import { VpSeal } from './vpParts';
import { useCoarsePointer } from './useCoarsePointer';
import { useModalDialog } from './useModalDialog';
import './EndTurnConfirmation.css';
import './goalActions.css';

const dialogFor = goalDialogFor;

/** The race panel's own-goal action: what it is, what it scores, and the one button to take it. */
export function GoalActionRow() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const touch = useCoarsePointer();
  const me = view?.players.find((p) => p.id === view.me);
  if (!view || !me || view.finished || !me.alive || !greatDeedOpen(view)) return null;
  const st = goalActionState(view, orders);
  if (!st) return view.actions?.retire ? <RetireProgressRow view={view} orders={orders} /> : null;
  const goal = st.kind === 'Swarm' ? SWARM_GOAL : FACTION_GOAL[me.faction];
  const wild = view.actions?.wild, sakoku = view.actions?.sakoku, tomb = view.actions?.tomb, se = view.actions?.scorched_earth;
  // A standing tomb has nothing to build: one line and Show on map, like Rome's held Colonia Victrix.
  const standing = st.kind === 'Tomb' && tomb?.tomb != null ? (view.royal_tombs ?? []).find((g) => g.of === view.me) : undefined;
  if (standing) return <TombStandingRow view={view} tomb={standing} />;
  const row = goalRow(view, orders);
  if (row?.type !== 'action') return null;
  const { label, goalName, progress } = row;
  const why = row.why, whyText = row.why;
  // Pausing the tomb or reopening the country scores nothing: those buttons carry no VP.
  const undoing = !row.scores;
  const rule = st.kind === 'Sakoku' ? `Close the country for ${sakoku?.target ?? 30} turn ends${goalVpIn(view, me.faction) ? ` to hold +${goalVpIn(view, me.faction)} VP` : ''}` : goalRuleIn(view, me.faction);
  const terms = missionsOn(view) ? forMission(view) : st.kind === 'Sakoku' ? 'Reopening loses the held VP' : factionGoalTerms(me.faction);
  // The button's hover carries everything the short window's one-line row leaves out: the rule, the reason it is blocked and the progress.
  const how = st.kind === 'Tomb' ? 'build or pause; you confirm first, and it happens when the turn ends' : 'one action; you confirm first, and it happens when the turn ends';
  const buttonTip = <><p>{rule}.</p>{whyText && <p>{whyText}</p>}{progress && <p>{progress}</p>}<p className="muted">{terms} · {how}.</p></>;
  return <section className={`goal-action${st.ordered ? ' ordered' : ''}${why ? ' blocked' : ''}`} aria-label={`${goalName}: your ${missionsOn(view) ? 'mission' : 'faction goal'}`} data-goal-action={st.kind}>
    <Tip as="div" className="goal-action-head" content={<><p>{rule}.</p><p className="muted">{terms} · {how}.</p></>}>
      <RingMedallion icon={goal.icon} tone={st.ordered || (st.kind === 'Tomb' && tomb?.tomb != null) ? 'gilt' : 'hollow'} size={28} />
      <h3>{goalName}</h3>
      {goalVpIn(view, me.faction) > 0 && <VpSeal vp={goalVpIn(view, me.faction)} />}
    </Tip>
    <Tip as="div" className="goal-action-btn-wrap" content={buttonTip}>
      {st.ordered
        ? <button className="btn goal-action-btn" onClick={() => editOrders((o) => clearAction(o, st.kind))}>Cancel the order</button>
        : <button className="btn goal-action-btn" disabled={!!st.blocker} onClick={() => { closeTips(); set({ goalDialog: dialogFor(view, st.kind), goalDecisionSeen: { ...useGame.getState().goalDecisionSeen, [view.me]: true } }); }}>
          {/* One inline run, so a narrow button wraps "Build the Royal Tomb · +2 VP" as text, keeping "· +2 VP" whole. */}
          <span>{label}{!undoing && <span className="goal-action-vp"> · +{goalVpIn(view, me.faction)} VP</span>}</span>{!touch && <> <Kbd>G</Kbd></>}
        </button>}
    </Tip>
    {sakoku && <SakokuMeter view={view} />}
    {tomb && <TombMeter view={view} />}
    {wild && <p className="goal-action-note goal-action-progress" data-testid="wild-progress">{progress}</p>}
    {se && <p className="goal-action-note goal-action-progress" data-testid="scorched-earth-progress">{progress}</p>}
    {st.ordered && <p className="goal-action-note" role="status">Ordered: it happens when the turn ends.</p>}
    {whyText && <p className="goal-action-why">{whyText}</p>}
  </section>;
}

/** Egypt's row once the tomb stands: where, and who holds it (a rival that took the city is named). */
function TombStandingRow({ view, tomb }: { view: PlayerView; tomb: import('../types').GoalCityView }) {
  const goal = FACTION_GOAL.Egypt, vp = goalVpIn(view, 'Egypt');
  const held = tomb.holder === view.me;
  const line = held ? `It stands in ${tomb.name}` : `${empireHolds([empireIfMet(view, tomb.holder)])} it in ${tomb.name}. Retake the city.`;
  return <section className={`goal-action${held ? ' ordered' : ''}`} aria-label={`${goal.name}: your ${missionsOn(view) ? 'mission' : 'faction goal'}`} data-goal-action="Tomb" data-tomb-state={held ? 'held' : 'lost'}>
    <Tip as="div" className="goal-action-head" content={<><p>{goalRuleIn(view, 'Egypt')}.</p><p className="muted">{missionsOn(view) ? forMission(view) : factionGoalTerms('Egypt')}.</p></>}>
      <RingMedallion icon={goal.icon} tone={held ? 'gilt' : 'hollow'} size={28} />
      <h3>{goal.name}</h3>
      {vp > 0 && <VpSeal vp={vp} />}
    </Tip>
    <p className="goal-action-note goal-action-progress colonia-status" data-testid="tomb-standing">{line}</p>
    <p className="goal-action-note colonia-compact" data-testid="tomb-standing-compact">{goal.name}{vp > 0 && ` · +${vp} VP`}: {held ? `it stands in ${tomb.name}` : line}</p>
    <button className="link" onClick={() => useGame.getState().jumpTo(tomb.at)}>Show on map</button>
  </section>;
}

/**
 * A count of turns toward a goal as the shared bar: the count, and the turns still needed while the count runs
 * (the exact sentence is its accessible name). Before any progress "0/15 · 15 turns" says one number twice, and
 * beside a paused bar a turns figure reads as a time estimate, so both show the count alone.
 */
function GoalTurnsBar({ label, name, value, target, paused = false }: { label: string; name: string; value: number; target: number; paused?: boolean }) {
  const left = Math.max(0, target - value);
  return <ProgressBar className="goal-action-bar" label={label} name={name} value={value} max={target} color="var(--gilt)"
    amount={`${Math.min(value, target)}/${target}`} turns={value > 0 && !paused ? `${left} ${left === 1 ? 'turn' : 'turns'}` : undefined} tone={paused ? 'paused' : 'neutral'} />;
}

/** Sakoku's countdown in the race panel's row: turns closed against the turns needed; once held, the one line says so. */
function SakokuMeter({ view }: { view: PlayerView }) {
  const g = view.faction_goal, s = view.actions!.sakoku!;
  if (!g) return null;
  return <div className="goal-action-sakoku" data-testid="sakoku-progress">
    {s.holding
      ? <span className="goal-action-note goal-action-progress">{g.label}</span>
      : <GoalTurnsBar label={s.closed ? 'Turns closed' : 'Not closed yet'} name={`Sakoku: ${g.label}`} value={s.closed ? s.turns : 0} target={s.target} />}
  </div>;
}

/** Egypt's tomb count in the race panel's row: turns of work done against the turns needed (kept across a pause). */
function TombMeter({ view }: { view: PlayerView }) {
  const g = view.faction_goal, t = view.actions!.tomb!;
  if (!g) return null;
  const standing = t.tomb !== null, paused = !standing && !t.working && t.turns > 0;
  return <>
    <div className="goal-action-sakoku" data-testid="tomb-progress">
      {standing
        ? <span className="goal-action-note goal-action-progress">{g.label}</span>
        : <GoalTurnsBar label={paused ? 'Paused' : t.working ? 'Building' : 'Turns of work'} name={`The Royal Tomb: ${paused ? 'paused at ' : ''}${t.turns} of ${t.target} turns of work`}
          value={t.turns} target={t.target} paused={paused} />}
    </div>
    {/* The short window hides the bar above; a paused count still shows, since the top bar drops it while paused. */}
    {paused && <p className="goal-action-note goal-compact" data-testid="tomb-compact">Paused at {t.turns} of {t.target} turns</p>}
  </>;
}

/** Sparta's goal progress and a direct confirm for the first veteran ready to retire. */
function RetireProgressRow({ view, orders }: { view: PlayerView; orders: readonly import('../types').Order[] }) {
  const touch = useCoarsePointer();
  const me = view.players.find((p) => p.id === view.me);
  const r = view.actions?.retire;
  if (!me || !r) return null;
  const goal = FACTION_GOAL[me.faction];
  const readyVeteran = r.veterans.find((v) => !v.blocker && !pendingRetire(orders, v.unit));
  // "In place" counts only veterans still free to order: one already ordered to retire is shown as a pip instead.
  const ready = r.veterans.filter((v) => !v.blocker && !pendingRetire(orders, v.unit)).length;
  // Retirements already ordered this turn show as outlined pips after the retired ones, so the order reads in place.
  const ordered = Math.min(r.veterans.filter((v) => pendingRetire(orders, v.unit)).length, Math.max(0, r.target - r.retired));
  const retiredText = `${r.retired} of ${r.target} veterans retired`;
  const pipsText = ordered ? `${retiredText}, ${ordered} more retiring with honour this turn` : retiredText;
  const statusText = `${r.shrines.length ? `${r.shrines.length} Agoge ${r.shrines.length === 1 ? 'city' : 'cities'}` : 'no Agoge yet'} · ${r.veterans.length ? `${r.veterans.length} ${r.veterans.length === 1 ? 'veteran' : 'veterans'} at level ${r.level}+${ready ? `, ${ready} in place` : ''}` : `no veteran at level ${r.level} yet`}`;
  const progressText = `${retiredText} · ${statusText}`;
  const whyText = r.veterans.some((v) => !v.blocker) ? 'Every ready veteran is already retiring with honour this turn.' : r.veterans[0]?.blocker ?? (r.shrines.length ? `Promote a veteran to level ${r.level} and move it to an Agoge city.` : 'Build an Agoge and promote a veteran.');
  return <section className="goal-action" aria-label={`${goal.name}: your ${missionsOn(view) ? 'mission' : 'faction goal'}`} data-goal-action="Retire">
    <Tip as="div" className="goal-action-head" content={<><p>{goalRuleIn(view, me.faction)}.</p><p className="muted">{missionsOn(view) ? forMission(view) : factionGoalTerms(me.faction)} · retire a veteran here or from its unit panel, in a city with an Agoge.</p></>}>
      <RingMedallion icon={goal.icon} tone={r.retired ? 'gilt' : 'hollow'} size={28} />
      <h3>{goal.name}</h3>
      {goalVpIn(view, me.faction) > 0 && <VpSeal vp={goalVpIn(view, me.faction)} />}
    </Tip>
    <Tip as="div" className="goal-action-btn-wrap" content={<><p>{goalRuleIn(view, me.faction)}.</p>{!readyVeteran && <p>{whyText}</p>}<p>{progressText}</p><p className="muted">{missionsOn(view) ? forMission(view) : factionGoalTerms(me.faction)} · retire a veteran here or from its unit panel, in a city with an Agoge.</p></>}>
      <button className="btn goal-action-btn" disabled={!readyVeteran} onClick={() => { if (readyVeteran) useGame.getState().set({ goalDecisionSeen: { ...useGame.getState().goalDecisionSeen, [view.me]: true }, goalDialog: 'RetireVeteran', goalDialogUnit: readyVeteran.unit }); }}>{ordered ? 'Retire another veteran' : 'Retire this veteran'} {!touch && <Kbd>G</Kbd>}</button>
    </Tip>
    {/* The retired count as a pip per veteran owed (the confirm draws the same track); the rest of the status below.
        Hovering the count or the pips says it in words. The short window hides the label and the pips, so the
        sentence also sits in a screen-reader line that only that layout shows. */}
    <div className="goal-pips-row" data-testid="retire-pips">
      <span className="pbar-label">Veterans retired</span>
      <Tip className="goal-pips-tip" content={<p>{pipsText}.</p>}>
        <span className="pbar-amount" aria-hidden="true">{Math.min(r.retired, r.target)}/{r.target}</span>
        <ol className="goal-pips is-mini" role="img" aria-label={pipsText}>
          {Array.from({ length: r.target }, (_, i) => <li key={i} className={i < r.retired ? 'done' : i < r.retired + ordered ? 'next' : ''} />)}
        </ol>
        <span className="sr-only goal-pips-compact-name">{pipsText}</span>
      </Tip>
    </div>
    <p className="goal-action-note goal-action-progress" data-testid="retire-progress">{statusText}</p>
    {!readyVeteran && <p className="goal-action-why">{whyText}</p>}
  </section>;
}

/** G opens the confirm when the action is available (the race panel's button names the key). */
export function useGoalActionKey() {
  const set = useGame((s) => s.set);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== 'g' || e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      const t = e.target as HTMLElement | null;
      if (t?.closest?.('input, textarea, select, dialog[open], [contenteditable="true"], [data-game-overlay]')) return;
      const s = useGame.getState(), view = s.views?.[s.seat];
      if (s.observer.active || (view && !greatDeedOpen(view))) return;
      const st = view && goalActionState(view, s.orders[s.seat] ?? []);
      if (!st && view?.actions?.retire) {
        const veteran = view.actions.retire.veterans.find((v) => !v.blocker && !pendingRetire(s.orders[s.seat] ?? [], v.unit));
        if (veteran) {
          e.preventDefault();
          set({ goalDecisionSeen: { ...s.goalDecisionSeen, [view.me]: true }, goalDialog: 'RetireVeteran', goalDialogUnit: veteran.unit });
        }
        return;
      }
      if (!st || st.blocker || st.ordered) return;
      e.preventDefault();
      set({ goalDialog: dialogFor(view, st.kind), goalDecisionSeen: { ...s.goalDecisionSeen, [view.me]: true } });
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [set]);
}

/** The confirm: what the action does, per city for the New Fire and the warbands, per receiver for the broadcast, the progress for a retirement, what it scores and what it costs. */
export function GoalActionDialog() {
  const kind = useGame((s) => s.goalDialog);
  const unitId = useGame((s) => s.goalDialogUnit);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const set = useGame((s) => s.set);
  const first = useRef<HTMLButtonElement>(null);
  const chip = useId(), title = useId(), description = useId();
  const touch = useCoarsePointer();
  const pending = useGame((s) => s.orders[s.seat]);
  const me = view?.players.find((p) => p.id === view.me);
  const entry = view && kind === 'RetireVeteran' && unitId !== null ? retireEntry(view, unitId) : undefined;
  const available = !!view && !!kind && goalDialogAvailable(view, kind, unitId);
  const up = !!kind && available;
  const close = () => set({ goalDialog: null, goalDialogUnit: null });
  const { dialogProps } = useModalDialog({
    open: up, onClose: close, reopenKey: `${kind ?? ''}:${unitId ?? ''}`, initialFocus: first, restoreFocus: true,
    // showModal() scrolls its own first focus into view: on a phone that opens a tall confirm at its buttons, below the question.
    onOpen: (el) => { el.scrollTop = 0; },
  });
  if (!up || !view || !me || !kind) return null;
  const goal = kind === 'Swarm' ? SWARM_GOAL : FACTION_GOAL[me.faction];
  const vp = goalVpIn(view, me.faction);
  const swarm = view.actions?.swarm, broadcast = view.actions?.broadcast, wild = view.actions?.wild, sakoku = view.actions?.sakoku, tomb = view.actions?.tomb, se = view.actions?.scorched_earth;
  const tombLeft = tomb ? Math.max(0, tomb.target - tomb.turns) : 0;
  const tombSite = tombSiteName(view);
  const tombCities = kind === 'Tomb' ? view.cities.filter((c) => c.owner === view.me).sort((a, b) => a.id - b.id) : [];
  // What the city builds after this turn's orders (a build picked or cleared this turn), not what it built last turn.
  const tombWaits = (c: PlayerView['cities'][number]) => effectiveProduction(pending ?? [], c.id, c.detail?.producing ?? null);
  const closing = kind === 'Sakoku';
  const sakokuTurns = sakoku?.target ?? 0;
  const diffusion = kind === 'Sakoku' ? sakokuDiffusion(view) : { techs: 0, science: 0 };
  const retiree = kind === 'RetireVeteran' && unitId !== null ? view.units.find((u) => u.id === unitId) : undefined;
  const blocker = goalDialogBlocker(view, kind, unitId);
  const progress = retireProgress(view);
  const retireCity = retiree ? view.cities.find((c) => c.pos.q === retiree.pos.q && c.pos.r === retiree.pos.r) : undefined;
  const retireName = retiree ? itemName({ kind: 'Unit', unit: retiree.kind }, me.faction) : 'veteran';
  const confirm = () => {
    set({ goalDialog: null, goalDialogUnit: null });
    const order = goalDialogOrder(view, kind, unitId);
    if (order) answerDecision(order.message, order.edit, undefined, 'commit');
  };
  const rows = kind === 'Swarm' ? swarmRows(view) : [];
  const totals = kind === 'Swarm' ? swarmTotals(view) : null;
  const tiles = rows.reduce((n, r) => n + r.tiles.length, 0);
  const wildSites = kind === 'CallTheWild' ? wildRows(view) : [];
  const noRoom = kind === 'CallTheWild' ? view.cities.filter((c) => c.owner === view.me && !wildSites.some((r) => r.city.id === c.id)) : [];
  const receivers = (broadcast?.receivers ?? []).map((id) => ({ id, p: view.players.find((p) => p.id === id)! })).filter((r) => r.p);
  const heading = goalDialogHeading(view, kind);
  const buttonLabel = goalDialogButton(view, me.faction, kind);
  return <dialog {...dialogProps} className="modal end-turn-confirmation war-prompt goal-dialog" aria-labelledby={title} aria-describedby={description} data-goal-dialog={kind}
    onKeyDown={(e) => { if (e.key.toLowerCase() === 'c' && !e.repeat && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) { e.preventDefault(); close(); } }}>
    <div className="war-prompt-grid">
      <div className="war-prompt-hero" aria-hidden="true">
        <div className="war-prompt-portraits"><PortraitFrame faction={me.faction} crestSize={32} crestColor={playerColor(me.id)} /></div>
        <Ribbon tone="gilt">{FACTION_INFO[me.faction].name}</Ribbon>
      </div>
      <div className="war-prompt-main">
        <h2 id={title} className="war-prompt-head"><RingMedallion icon={goal.icon} tone="gilt" size={30} /><span>{heading}</span></h2>
        <p id={description}>{kind === 'Tomb'
          ? <>While the work is on, none of your cities builds or grows. Gold and Science still come in, and you can still buy with Gold.{tomb!.turns > 0 && <> <b data-testid="tomb-count">{tomb!.turns} of {tomb!.target} turns</b> are already done.</>}{tombSite && <> It will stand in <b>{tombSite}</b>.</>}</>
          : kind === 'TombPause'
          ? <>Stop the work on the tomb. The count is kept: <b data-testid="tomb-count">{tomb!.turns} of {tomb!.target} turns</b> stay done.</>
          : kind === 'Sakoku'
          ? <>Take the vow of Sakoku, in public: every empire sees the closed country and its count.</>
          : kind === 'SakokuReopen'
            ? <>Open the country again. You have been closed {Math.min(sakoku?.turns ?? 0, sakokuTurns)} of {sakokuTurns} turns{sakoku?.holding && vp > 0 ? ' and hold the VP now' : ''}.</>
            : kind === 'Swarm'
          ? <>Offer {swarm!.population} population, one at a time from your biggest city, and every city keeps at least 1. Your borders shrink with your cities.</>
          : kind === 'ScorchedEarth' && se
          ? <>Destroy every tile improvement your empire owns: <b data-testid="scorched-earth-count">{se.improvements} tile {se.improvements === 1 ? 'improvement' : 'improvements'}</b> will be destroyed{se.strategic_deposits > 0 ? <>, removing the improvement supply bonus from <b data-testid="scorched-earth-strategic">{se.strategic_deposits} strategic resource {se.strategic_deposits === 1 ? 'deposit' : 'deposits'}</b> until rebuilt</> : ''}.</>
          : kind === 'Broadcast'
            ? <>Broadcast once: every empire outside your team gains {broadcast!.techs_each} free technologies of its own choice, at once.</>
            : kind === 'CallTheWild'
              ? <>Raise a warband camp in the territory of {wildSites.length === 1 ? 'your city' : `each of ${wildSites.length} of your cities`}.{vp > 0 && ` You hold ${vp} VP while every city you own has one.`}</>
              : <>Retire this veteran: <b data-testid="retire-progress-line">{progress?.after} of {progress?.target}</b> toward {goal.name}{vp > 0 && ` (+${vp} VP)`}. {retireName.charAt(0).toUpperCase()}{retireName.slice(1)}{retiree ? `, promotion level ${entry?.level}` : ''}{retireCity ? `, in ${retireCity.name}` : ''}.</>}</p>
        {kind === 'RetireVeteran' && progress && <ol className="goal-pips" aria-label={`${progress.retired} of ${progress.target} veterans retired`}>
          {Array.from({ length: progress.target }, (_, i) => <li key={i} className={i < progress.retired ? 'done' : i === progress.retired ? 'next' : ''}>
            {i < progress.retired ? 'Retired' : i === progress.retired ? 'This veteran' : 'To retire'}
          </li>)}
        </ol>}
        {closing && <table className="goal-rows tall" aria-label="What closing the country blocks" data-testid="sakoku-blocks">
          <thead><tr><th scope="col">While closed</th><th scope="col">What it blocks</th></tr></thead>
          <tbody>
            <tr><th scope="row">War</th><td className="cost">You can&apos;t declare it. Wars on you are fought normally; you may make peace.</td></tr>
            <tr><th scope="row">Alliances</th><td className="cost">You can&apos;t join one, and nobody can ally with you.</td></tr>
            <tr><th scope="row">Tech diffusion</th><td className="cost">{diffusion.techs ? <>Technologies others know stop getting cheaper: {diffusion.techs} {diffusion.techs === 1 ? 'technology costs' : 'technologies cost'} <b>{diffusion.science} more Science</b>.</> : 'Technologies others know stop getting cheaper for you.'}</td></tr>
            <tr><th scope="row">Foreign units</th><td className="cost">None may enter your land at Peace, couriers included. At war, they can.</td></tr>
          </tbody>
        </table>}
        {kind === 'Swarm' && <div className="new-fire-torches" aria-label={`${swarm!.population} torches, one for each population offered`}>
          {Array.from({ length: swarm!.population }, (_, i) => <Icon key={i} name="goal-new-fire" size={16} />)}
        </div>}
        {kind === 'Swarm' && <table className="goal-rows" aria-label="Population each city gives up">
          <thead><tr><th scope="col">City</th><th scope="col">Population</th><th scope="col">Territory</th></tr></thead>
          <tbody>{rows.map((r) => <tr key={r.city.id}>
            <th scope="row">{r.city.name}</th>
            <td className="cost"><b>−{r.lost}</b> <span>{r.city.population} → {r.population}</span></td>
            <td>{r.tiles.length ? <span className="cost">releases {r.tiles.length} {r.tiles.length === 1 ? 'tile' : 'tiles'}</span> : <span className="muted">keeps its land</span>}</td>
          </tr>)}</tbody>
        </table>}
        {kind === 'CallTheWild' && <table className="goal-rows" aria-label="The camp each city gets">
          <thead><tr><th scope="col">City</th><th scope="col">Camp</th></tr></thead>
          <tbody>
            {wildSites.map((r) => <tr key={r.city.id}>
              <th scope="row">{r.city.name}</th>
              <td className="cost"><b>+1 camp</b> <span>{r.hexes} {r.hexes === 1 ? 'tile' : 'tiles'} out</span></td>
            </tr>)}
            {noRoom.map((c) => <tr key={c.id}><th scope="row">{c.name}</th><td><span className="muted">no free tile of its territory for a camp</span></td></tr>)}
          </tbody>
        </table>}
        {kind === 'Tomb' && <table className="goal-rows" aria-label="What each city stops while the work is on">
          <thead><tr><th scope="col">City</th><th scope="col">While the work is on</th></tr></thead>
          <tbody>{tombCities.map((c) => <tr key={c.id}>
            <th scope="row">{c.name}</th>
            <td className="cost">{tombWaits(c) ? <>{itemName(tombWaits(c)!, me.faction)} waits · no growth</> : 'No growth'}</td>
          </tr>)}</tbody>
        </table>}
        {kind === 'Broadcast' && <ul className="goal-receivers" aria-label="Empires that receive technologies">
          {receivers.map(({ id, p }) => {
            const hidden = unmetPlayer(view, id);
            return <li key={id} data-unmet={hidden ? 'true' : undefined}>
              {hidden
                ? <span className="goal-receiver-unknown" aria-hidden="true">?</span>
                : <PortraitRoundel faction={p.faction} size={30} color={playerColor(id)} />}
              <span>{hidden ? 'Unknown empire' : empireOfPlayer(view, id)}</span>
            </li>;
          })}
        </ul>}
        <div className="war-prompt-for-you"><span className="war-prompt-label">For you</span><ul className="for-you-list">
          {vp === 0 && goalDialogScores(kind)
            ? <ForYouLine tone="gain">{forMission(view)}.</ForYouLine>
            : kind === 'Tomb'
            ? <ForYouLine tone="gain"><Amount sign="+" n={vp} unit="VP" /> while you hold its city, once the tomb stands: {tombLeft} more {tombLeft === 1 ? 'turn' : 'turns'} of work.</ForYouLine>
            : kind === 'TombPause'
            ? <ForYouLine tone="gain">Your cities build and grow again when this turn ends.</ForYouLine>
            : kind === 'Sakoku'
            ? <ForYouLine tone="gain"><Amount sign="+" n={vp} unit="VP" /> after {sakokuTurns} turns closed.</ForYouLine>
            : kind === 'SakokuReopen'
              ? <ForYouLine tone="cost">{sakoku?.holding && vp > 0 ? <><Amount sign="−" n={vp} unit="VP" /> now, and the </> : 'The '}{sakoku?.turns ?? 0} turns already closed are lost: closing again starts the count at zero.</ForYouLine>
              : kind === 'CallTheWild'
            ? <ForYouLine tone="gain"><Amount sign="+" n={vp} unit="VP" />, held while every city has a camp ({wild!.with_camp} of {wild!.cities} do now) and lost the turn one is cleared. After this call, you wait {RULES.wildCooldownTurns} turns to call again.</ForYouLine>
            : kind === 'RetireVeteran'
              ? <ForYouLine tone="gain">{progress && progress.after >= progress.target
                ? <><Amount sign="+" n={vp} unit="VP" />, kept for good: this is the last veteran owed.</>
                : <>{progress ? progress.target - progress.after : 0} more to retire for <Amount sign="+" n={vp} unit="VP" />, kept for good once the last is retired.</>}</ForYouLine>
              : <ForYouLine tone="gain"><Amount sign="+" n={vp} unit="VP" />, kept for good. It is one action, and cannot be repeated.</ForYouLine>}
          {kind === 'Swarm' && <>
            <ForYouLine tone="cost">{rows.length} {rows.length === 1 ? 'city shrinks' : 'cities shrink'}: their yields and city strength fall with population{tiles ? `, and ${tiles} ${tiles === 1 ? 'tile' : 'tiles'} of territory return to the map` : ''}.</ForYouLine>
            <ForYouLine tone="cost">Rivals will see a thin empire.</ForYouLine>
          </>}
          {kind === 'ScorchedEarth' && se && <>
            <ForYouLine tone="cost">{se.improvements} tile {se.improvements === 1 ? 'improvement' : 'improvements'} destroyed (Farms, Mines, Quarries, Lumber Mills, Pastures, and Aquaculture).</ForYouLine>
            {se.strategic_deposits > 0 && <ForYouLine tone="cost">{se.strategic_deposits} strategic {se.strategic_deposits === 1 ? 'deposit loses its' : 'deposits lose their'} supply bonus until rebuilt.</ForYouLine>}
          </>}
          {kind === 'Tomb' && <ForYouLine tone="cost">{tombCities.length === 1 ? 'Your city stops' : `All ${tombCities.length} of your cities stop`} building and growing for {tombLeft} {tombLeft === 1 ? 'turn' : 'turns'}.</ForYouLine>}
          {kind === 'Tomb' && <ForYouLine tone="note">You may pause at any time: the count is kept.</ForYouLine>}
          {kind === 'TombPause' && <ForYouLine tone="cost">The tomb waits: {tombLeft} {tombLeft === 1 ? 'turn' : 'turns'} of work still to do.</ForYouLine>}
          {kind === 'SakokuReopen' && <ForYouLine tone="gain">You can declare war and sign Alliances again, and technologies others know get cheaper for you again.</ForYouLine>}
          {kind === 'Broadcast' && <ForYouLine tone="cost">Every rival learns {broadcast!.techs_each} technologies without paying for them: {receivers.length} {receivers.length === 1 ? 'empire' : 'empires'} are stronger for it.</ForYouLine>}
          {kind === 'CallTheWild' && <>
            <ForYouLine tone="gain">Barbarians don't attack the Celts.</ForYouLine>
            {wildSites.length > 0 && <ForYouLine tone="cost">Feeding the warbands: <Amount sign="−" n={wildSites.length * RULES.celtsWarbandFeedGold} unit="Gold" /> a turn ({RULES.celtsWarbandFeedGold} for each new camp).</ForYouLine>}
            <ForYouLine tone="cost">The tile a camp stands on, and any tile a barbarian unit holds, gives no yield.</ForYouLine>
            <ForYouLine tone="cost">A rival that clears a camp takes the usual Gold{missionsOn(view) ? '' : ' and ends your VP'}. You get no Gold for clearing the camps you raised, and a city founded later has none until you call again.</ForYouLine>
          </>}
          {kind === 'RetireVeteran' && retiree && <ForYouLine tone="cost">Your {retireName} (level {entry?.level}, {retiree.hp} health) leaves the army for good. It cannot be brought back, and the army is weaker by that veteran.</ForYouLine>}
          <ForYouLine tone="note">It happens when the turn ends. Until then you can cancel it from {kind === 'RetireVeteran' ? 'the unit panel' : 'the Victory race'}.</ForYouLine>
        </ul></div>
      </div>
    </div>
    {blocker && <p className="goal-why" role="alert">{blocker}</p>}
    <div className="end-turn-actions">
      <button ref={first} className={`btn primary${kind === 'Swarm' ? ' spends' : ''}`} disabled={!!blocker} aria-label={buttonLabel} aria-describedby={kind === 'Swarm' ? chip : undefined} onClick={confirm}>
        <span>{buttonLabel}{!touch && <> <Kbd>Return</Kbd></>}</span>
        {kind === 'Swarm' && totals && <CostChip id={chip} spends={[{ unit: 'population', amount: swarm!.population, from: totals.before, to: totals.after }]} />}
      </button>
      <button className="btn" aria-label="Cancel" onClick={close}>Cancel{!touch && <> <Kbd>Esc</Kbd></>}</button>
    </div>
  </dialog>;
}
