// The great deeds that are one-time actions: Athens' broadcast, the Celts' warbands, Egypt's Royal Tomb (built and paused)
// and Sparta's retirement of a veteran. The sidebar's missions carry the action row (Sparta also offers retirement on the
// veteran itself), a confirm dialog says what the action does and costs before it is ordered (and the map marks it), and
// the order stays pending, undoable, until the turn ends. Rules live in the core (`rules::actions`); every number here
// comes from the view, and the wording of the deed from `GREAT_DEED`.
import { forMission, greatDeedOpen, missionOrders, missionsLaid } from '../missions/model';
import { useEffect, useId, useRef } from 'react';
import { FACTION_INFO, GREAT_DEED, RULES, greatDeed, itemName } from '../data';
import { empireOfPlayer, unmetPlayer } from '../empires';
import { answerDecision } from '../notice';
import { clearAction, pendingRetire, retireEntry, retireProgress, wildRows } from '../goalActions';
import { effectiveProduction } from '../orders';
import { tombSiteName } from '../goalCities';
import { useGame } from '../store';
import { goalActionState, goalRow, goalDialogAvailable, goalDialogBlocker, goalDialogButton, goalDialogFor, goalDialogHeading, goalDialogOrder, standingTomb } from '../goalActionModel';
import { playerColor } from '../theme';
import type { PlayerView } from '../types';
import { Amount } from './Amounts';
import { Kbd } from './bits';
import { ForYouLine } from './CostChip';
import { PortraitFrame, PortraitRoundel, Ribbon } from './premium';
import { ProgressBar } from './ProgressBar';
import { RingMedallion } from './ringMedallion';
import { closeTips, Tip } from './Tip';
import { useCoarsePointer } from './useCoarsePointer';
import { useModalDialog } from './useModalDialog';
import { isOccupied } from '../limitedWars';
import './EndTurnConfirmation.css';
import './goalActions.css';

/** The great deed's action: what it is, the mission it is for, and the one button to take it. */
export function GoalActionRow() {
  const standingView = useGame((s) => (s.views ? s.views[s.seat] : null));
  const given = useGame((s) => s.orders[s.seat] ?? []), errors = useGame((s) => s.errors[s.seat]);
  // A mission the game refused to begin opens no deed.
  const orders = missionOrders(given, errors), view = standingView && missionsLaid(standingView, orders);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const touch = useCoarsePointer();
  const me = view?.players.find((p) => p.id === view.me);
  if (!view || !me || view.finished || !me.alive || !greatDeedOpen(view)) return null;
  const st = goalActionState(view, orders);
  if (!st) return view.actions?.retire ? <RetireProgressRow view={view} orders={orders} /> : null;
  const wild = view.actions?.wild, tomb = view.actions?.tomb;
  // A standing tomb has nothing to build: one line and Show on map, like Rome's held Colonia Victrix.
  const standing = st.kind === 'Tomb' && tomb?.tomb != null ? (view.royal_tombs ?? []).find((g) => g.of === view.me) : undefined;
  if (standing) return <TombStandingRow view={view} tomb={standing} />;
  const row = goalRow(view, orders);
  if (row?.type !== 'action') return null;
  const { icon, label, goalName, progress, why } = row;
  const rule = greatDeed(me.faction)!.rule();
  const terms = forMission(view);
  // The button's hover carries everything the short window's one-line row leaves out: the rule, the reason it is blocked and the progress.
  const how = st.kind === 'Tomb' ? 'build or pause; you confirm first, and it happens when the turn ends' : 'one action; you confirm first, and it happens when the turn ends';
  const buttonTip = <><p>{rule}.</p>{why && <p>{why}</p>}{progress && <p>{progress}</p>}<p className="muted">{terms} · {how}.</p></>;
  return <section className={`goal-action${st.ordered ? ' ordered' : ''}${why ? ' blocked' : ''}`} aria-label={`${goalName}: your mission`} data-goal-action={st.kind}>
    <Tip as="div" className="goal-action-head" content={<><p>{rule}.</p><p className="muted">{terms} · {how}.</p></>}>
      <RingMedallion icon={icon} tone={st.ordered ? 'gilt' : 'hollow'} size={28} />
      <h3>{goalName}</h3>
    </Tip>
    <Tip as="div" className="goal-action-btn-wrap" content={buttonTip}>
      {st.ordered
        ? <button className="btn goal-action-btn" onClick={() => editOrders((o) => clearAction(o, st.kind))}>Cancel the order</button>
        : <button className="btn goal-action-btn" disabled={!!st.blocker} onClick={() => { closeTips(); set({ goalDialog: goalDialogFor(view, st.kind) }); }}>
          <span>{label}</span>{!touch && <> <Kbd>G</Kbd></>}
        </button>}
    </Tip>
    {tomb && <TombMeter view={view} />}
    {wild && <p className="goal-action-note goal-action-progress" data-testid="wild-progress">{progress}</p>}
    {st.ordered && <p className="goal-action-note" role="status">Ordered: it happens when the turn ends.</p>}
    {/* A short window shows the reason in the button's place, so it carries the button's hover. */}
    {why && <Tip as="div" className="goal-action-why" content={buttonTip}>{why}</Tip>}
  </section>;
}

/** Egypt's row once the tomb stands: where, and who holds it (a rival that took the city is named, one you only occupy says so). */
function TombStandingRow({ view, tomb }: { view: PlayerView; tomb: import('../types').GoalCityView }) {
  const goal = GREAT_DEED.Egypt;
  const { held, line } = standingTomb(view, tomb);
  return <section className={`goal-action${held ? ' ordered' : ''}`} aria-label={`${goal.name}: your mission`} data-goal-action="Tomb" data-tomb-state={held ? 'held' : 'lost'}>
    <Tip as="div" className="goal-action-head" content={<><p>{goal.rule()}.</p><p className="muted">{forMission(view)}.</p></>}>
      <RingMedallion icon={goal.icon} tone={held ? 'gilt' : 'hollow'} size={28} />
      <h3>{goal.name}</h3>
    </Tip>
    <p className="goal-action-note goal-action-progress colonia-status" data-testid="tomb-standing">{line}</p>
    <p className="goal-action-note colonia-compact" data-testid="tomb-standing-compact">{goal.name}: {held ? `it stands in ${tomb.name}` : line}</p>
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

/** Egypt's tomb count in the sidebar's row: turns of work done against the turns needed (kept across a pause). */
function TombMeter({ view }: { view: PlayerView }) {
  const g = view.faction_goal, t = view.actions!.tomb!;
  if (!g) return null;
  const standing = t.tomb !== null, paused = !standing && !t.working && t.turns > 0;
  return <>
    <div className="goal-action-meter" data-testid="tomb-progress">
      {standing
        ? <span className="goal-action-note goal-action-progress">{g.label}</span>
        : <GoalTurnsBar label={paused ? 'Paused' : t.working ? 'Building' : 'Turns of work'} name={`The Royal Tomb: ${paused ? 'paused at ' : ''}${t.turns} of ${t.target} turns of work`}
          value={t.turns} target={t.target} paused={paused} />}
    </div>
    {/* The short window hides the bar above; a paused count still shows, since the top bar drops it while paused. */}
    {paused && <p className="goal-action-note goal-compact" data-testid="tomb-compact">Paused at {t.turns} of {t.target} turns</p>}
  </>;
}

/** Sparta's retirements and a direct confirm for the first veteran ready to retire. */
function RetireProgressRow({ view, orders }: { view: PlayerView; orders: readonly import('../types').Order[] }) {
  const touch = useCoarsePointer();
  const me = view.players.find((p) => p.id === view.me);
  const r = view.actions?.retire;
  if (!me || !r) return null;
  const goal = GREAT_DEED.Sparta;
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
  const buttonTip = <><p>{goal.rule()}.</p>{!readyVeteran && <p>{whyText}</p>}<p>{progressText}</p><p className="muted">{forMission(view)} · retire a veteran here or from its unit panel, in a city with an Agoge.</p></>;
  return <section className="goal-action" aria-label={`${goal.name}: your mission`} data-goal-action="Retire">
    <Tip as="div" className="goal-action-head" content={<><p>{goal.rule()}.</p><p className="muted">{forMission(view)} · retire a veteran here or from its unit panel, in a city with an Agoge.</p></>}>
      <RingMedallion icon={goal.icon} tone={r.retired ? 'gilt' : 'hollow'} size={28} />
      <h3>{goal.name}</h3>
    </Tip>
    <Tip as="div" className="goal-action-btn-wrap" content={buttonTip}>
      <button className="btn goal-action-btn" disabled={!readyVeteran} onClick={() => { if (readyVeteran) useGame.getState().set({ goalDialog: 'RetireVeteran', goalDialogUnit: readyVeteran.unit }); }}>{ordered ? 'Retire another veteran' : 'Retire this veteran'} {!touch && <Kbd>G</Kbd>}</button>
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
    {!readyVeteran && <Tip as="div" className="goal-action-why" content={buttonTip}>{whyText}</Tip>}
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
      const s = useGame.getState(), orders = missionOrders(s.orders[s.seat] ?? [], s.errors[s.seat]), view = s.views?.[s.seat] && missionsLaid(s.views[s.seat]!, orders);
      if (s.observer.active || (view && !greatDeedOpen(view))) return;
      const st = view && goalActionState(view, orders);
      if (!st && view?.actions?.retire) {
        const veteran = view.actions.retire.veterans.find((v) => !v.blocker && !pendingRetire(orders, v.unit));
        if (veteran) {
          e.preventDefault();
          set({ goalDialog: 'RetireVeteran', goalDialogUnit: veteran.unit });
        }
        return;
      }
      if (!st || st.blocker || st.ordered) return;
      e.preventDefault();
      set({ goalDialog: goalDialogFor(view, st.kind) });
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [set]);
}

/** The confirm: what the action does, per city for the warbands, per receiver for the broadcast, the progress for a retirement, the mission it is for and what it costs. */
export function GoalActionDialog() {
  const kind = useGame((s) => s.goalDialog);
  const unitId = useGame((s) => s.goalDialogUnit);
  const given = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]), pending = given && missionOrders(given, errors);
  const standingView = useGame((s) => (s.views ? s.views[s.seat] : null));
  // A mission begun this turn already opens its deed.
  const view = standingView && missionsLaid(standingView, pending ?? []);
  const set = useGame((s) => s.set);
  const first = useRef<HTMLButtonElement>(null);
  const title = useId(), description = useId();
  const touch = useCoarsePointer();
  const me = view?.players.find((p) => p.id === view.me);
  const entry = view && kind === 'RetireVeteran' && unitId !== null ? retireEntry(view, unitId) : undefined;
  const available = !!view && !!kind && goalDialogAvailable(view, kind, unitId);
  const up = !!kind && available;
  const close = () => set({ goalDialog: null, goalDialogUnit: null });
  const { dialogProps } = useModalDialog({
    open: up, onClose: close, reopenKey: `${kind ?? ''}:${unitId ?? ''}`, initialFocus: first, restoreFocus: true,
    // showModal() scrolls its own first focus into view: in a short window that opens a tall confirm at its buttons, below the question.
    onOpen: (el) => { el.scrollTop = 0; },
  });
  const goal = me && greatDeed(me.faction);
  if (!up || !view || !me || !kind || !goal) return null;
  const broadcast = view.actions?.broadcast, tomb = view.actions?.tomb;
  const tombLeft = tomb ? Math.max(0, tomb.target - tomb.turns) : 0;
  const tombSite = tombSiteName(view);
  const tombCities = kind === 'Tomb' ? view.cities.filter((c) => c.owner === view.me && !isOccupied(c)).sort((a, b) => a.id - b.id) : [];
  // What the city builds after this turn's orders (a build picked or cleared this turn), not what it built last turn.
  const tombWaits = (c: PlayerView['cities'][number]) => effectiveProduction(pending ?? [], c.id, c.detail?.producing ?? null);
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
  const wildSites = kind === 'CallTheWild' ? wildRows(view) : [];
  const noRoom = kind === 'CallTheWild' ? view.cities.filter((c) => c.owner === view.me && !isOccupied(c) && !wildSites.some((r) => r.city.id === c.id)) : [];
  const receivers = (broadcast?.receivers ?? []).map((id) => ({ id, p: view.players.find((p) => p.id === id)! })).filter((r) => r.p);
  const heading = goalDialogHeading(view, kind);
  const buttonLabel = goalDialogButton(view, kind);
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
          : kind === 'Broadcast'
            ? <>Broadcast once: every empire outside your team gains {broadcast!.techs_each} free technologies of its own choice, at once.</>
            : kind === 'CallTheWild'
              ? <>Raise a warband camp in the territory of {wildSites.length === 1 ? 'your city' : `each of ${wildSites.length} of your cities`}.</>
              : <>Retire this veteran: <b data-testid="retire-progress-line">{progress?.after} of {progress?.target}</b> toward {goal.name}. {retireName.charAt(0).toUpperCase()}{retireName.slice(1)}{retiree ? `, promotion level ${entry?.level}` : ''}{retireCity ? `, in ${retireCity.name}` : ''}.</>}</p>
        {kind === 'RetireVeteran' && progress && <ol className="goal-pips" aria-label={`${progress.retired} of ${progress.target} veterans retired`}>
          {Array.from({ length: progress.target }, (_, i) => <li key={i} className={i < progress.retired ? 'done' : i === progress.retired ? 'next' : ''}>
            {i < progress.retired ? 'Retired' : i === progress.retired ? 'This veteran' : 'To retire'}
          </li>)}
        </ol>}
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
          {kind === 'TombPause'
            ? <ForYouLine tone="gain">Your cities build and grow again when this turn ends.</ForYouLine>
            : <ForYouLine tone="gain">{forMission(view)}.</ForYouLine>}
          {kind === 'Tomb' && <ForYouLine tone="cost">{tombCities.length === 1 ? 'Your city stops' : `All ${tombCities.length} of your cities stop`} building and growing for {tombLeft} {tombLeft === 1 ? 'turn' : 'turns'}.</ForYouLine>}
          {kind === 'Tomb' && <ForYouLine tone="note">You may pause at any time: the count is kept.</ForYouLine>}
          {kind === 'TombPause' && <ForYouLine tone="cost">The tomb waits: {tombLeft} {tombLeft === 1 ? 'turn' : 'turns'} of work still to do.</ForYouLine>}
          {kind === 'Broadcast' && <ForYouLine tone="cost">Every rival learns {broadcast!.techs_each} technologies without paying for them: {receivers.length} {receivers.length === 1 ? 'empire' : 'empires'} are stronger for it.</ForYouLine>}
          {kind === 'CallTheWild' && <>
            <ForYouLine tone="gain">Barbarians don't attack the Celts.</ForYouLine>
            {wildSites.length > 0 && <ForYouLine tone="cost">Feeding the warbands: <Amount sign="−" n={wildSites.length * RULES.celtsWarbandFeedGold} unit="Gold" /> a turn ({RULES.celtsWarbandFeedGold} for each new camp).</ForYouLine>}
            <ForYouLine tone="cost">The tile a camp stands on, and any tile a barbarian unit holds, gives no yield.</ForYouLine>
            <ForYouLine tone="cost">A rival that clears a camp takes the usual Gold. You get no Gold for clearing the camps you raised, and a city founded later has none until you call again.</ForYouLine>
          </>}
          {kind === 'RetireVeteran' && retiree && <ForYouLine tone="cost">Your {retireName} (level {entry?.level}, {retiree.hp} health) leaves the army for good. It cannot be brought back, and the army is weaker by that veteran.</ForYouLine>}
          <ForYouLine tone="note">It happens when the turn ends. Until then you can cancel it from {kind === 'RetireVeteran' ? 'the unit panel' : 'the Victory race'}.</ForYouLine>
        </ul></div>
      </div>
    </div>
    {blocker && <p className="goal-why" role="alert">{blocker}</p>}
    <div className="end-turn-actions">
      <button ref={first} className="btn primary" disabled={!!blocker} aria-label={buttonLabel} onClick={confirm}>
        <span>{buttonLabel}{!touch && <> <Kbd>Return</Kbd></>}</span>
      </button>
      <button className="btn" aria-label="Cancel" onClick={close}>Cancel{!touch && <> <Kbd>Esc</Kbd></>}</button>
    </div>
  </dialog>;
}
