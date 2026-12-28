import { openLedger } from '../missions/state';
import { GoalActionRow } from './GoalActions';
import { useGame } from '../store';
import { Amounts } from './Amounts';
import { FACTION_GOAL, factionGoalVp, factionGoalRule, factionGoalTerms } from '../data';
import { thousands } from '../score';
import type { PlayerView } from '../types';
import { Tip } from './Tip';
import { cappedGoalLabel } from './goalText';
import { RingMedallion } from './ringMedallion';
import { VpSeal } from './vpParts';
import { atFullHealth, goalCities, COLONIA_SITE_RULE } from '../goalCities';
import { Roll } from './settle';
import { hoardReadout, tombReadout, TOMB_PAUSE, TOMB_RULE } from '../factionReadouts';
import { Icon } from './bits';
import { coloniaFounder } from '../goalDecision';
import { empireIfMet } from '../empires';
import { empireHolds } from '../resources';
import { heldPlace } from '../vpModel';

/** A small This Turn reminder when the faction goal is close or already held. An available goal action already has its own row above, so it gets no second line. */
export function FactionGoalProgressLine({ view }: { view: PlayerView }) {
  const p = view.faction_goal;
  const me = view.players.find((x) => x.id === view.me);
  if (!p || !me) return null;
  const actions = view.actions;
  const achievable = !p.done && (me.faction === 'Athens' ? !!actions?.broadcast && actions.broadcast.blocker === null
      : me.faction === 'Celts' ? !!actions?.wild && actions.wild.blocker === null
        : me.faction === 'Sparta' ? !!actions?.retire?.veterans.some((v) => v.blocker === null)
          : false);
  if (achievable || (!p.done && p.value / Math.max(1, p.target) < 0.75)) return null;
  const name = FACTION_GOAL[me.faction].name;
  const label = cappedGoalLabel(p.label);
  const progressLabel = me.faction === 'Byzantium'
    ? label.replace(/^The Walls of Constantinople stand in .+$/, 'Standing')
    : label;
  return <Tip className="faction-goal-progress" content={<><b>{name}</b><p>{factionGoalRule(me.faction)}.</p><p>{progressLabel} · {factionGoalTerms(me.faction)}</p></>}>
    <span><b>{name}</b> · {progressLabel}</span>
    <span className="faction-goal-meter" role="progressbar" aria-label={`${name}: ${label}`} aria-valuemin={0} aria-valuemax={p.target} aria-valuenow={Math.min(p.value, p.target)}><i style={{ width: `${Math.min(100, Math.max(0, p.value / Math.max(1, p.target) * 100))}%` }} /></span>
  </Tip>;
}

/** The one-line treasury target shown beside the Gold readout for Switzerland. */
export function HoardReadout({ view, gold }: { view: PlayerView; gold?: number }) {
  const r = hoardReadout(view, gold);
  if (!r) return null;
  return <small className="gold-hoard-readout" data-testid="gold-hoard-readout"><Roll value={r.value} format={(n) => hoardReadout(view, n)?.label ?? r.label} /></small>;
}

/** Egypt's own tomb work beside the Gold readout while it is on: every city is stopped, so the count stays in sight. */
/** `short`: phones, where only the icon and "6/15" fit beside Gold. */
export function TombReadout({ view, short = false }: { view: PlayerView; short?: boolean }) {
  const r = tombReadout(view);
  if (!r) return null;
  return <Tip className="stat tomb-stat" content={<><p><b>{r.title}</b></p><p>{TOMB_RULE}</p><p className="muted">{short ? TOMB_PAUSE : TOMB_PAUSE.replace('Victory race.', 'Victory race (G).')}</p></>}>
    <span className={`tomb-readout${short ? ' is-short' : ''}`} data-testid="tomb-readout" style={{ ['--tomb-done' as string]: `${r.percent}%` }}><Icon name="goal-royal-tomb" size={16} /><span className="tomb-long">Royal Tomb</span><b className="tomb-short">{r.chip}</b></span>
  </Tip>;
}

/** Action goals stay in sight when ready; passive and early-game goals fold into a slim collapsible chip. */
export function SidebarFactionGoal({ view }: { view: PlayerView }) {
  const me = view.players.find(p => p.id === view.me), p = view.faction_goal;
  if (!me || !p || view.finished) return null;
  const goal = FACTION_GOAL[me.faction];
  const vp = factionGoalVp(me.faction);
  if (me.faction === 'Rome') return <ColoniaGoalRow view={view} />;
  const action = !!(view.actions?.swarm || view.actions?.sakoku || view.actions?.broadcast || view.actions?.wild || view.actions?.retire || view.actions?.tomb || view.actions?.scorched_earth);
  if (action) return <section className="sidebar-goal sidebar-goal-action goal-chip" data-testid="faction-goal-chip">
    <GoalActionRow />
  </section>;
  // A held goal can be lost, so it is never "Scored". A goal of one step has no count to show: its words are in the body.
  const badge = p.done ? (p.live || goal.held ? 'Held' : 'Scored') : p.target > 1 ? `${thousands(Math.min(p.value, p.target))}/${thousands(p.target)}` : null;
  const where = goal.held ? heldPlace(view, me.id, me.faction) : undefined;
  const tip = <><p><b>{goal.name}</b> · +{vp} VP</p><p>{factionGoalRule(me.faction)}.</p><p className="muted">{cappedGoalLabel(p.label)}</p></>;
  return <details className={`sidebar-goal goal-chip${p.done ? ' is-done' : ''}`} data-testid="faction-goal-chip">
    <summary>
      <Tip hoverOnly placement="left" className="goal-chip-head" content={tip}>
        <RingMedallion icon={goal.icon} tone={p.done ? 'gilt' : 'hollow'} size={18} />
        <span className="goal-chip-name">{goal.name}</span>
      </Tip>
      <span className="goal-chip-meta">{badge && <>{badge} · </>}<Amounts text={`+${vp} VP`} /></span>
    </summary>
    <div className="goal-chip-body">
      <p>{factionGoalRule(me.faction)}. {cappedGoalLabel(p.label)}.</p>
      {!p.done && p.target > 1 && (
        <span className="faction-goal-meter" role="progressbar" aria-label={`${goal.name}: ${cappedGoalLabel(p.label)}`} aria-valuemin={0} aria-valuemax={p.target} aria-valuenow={Math.min(p.value, p.target)}>
          <i style={{ width: `${Math.min(100, 100 * p.value / Math.max(1, p.target))}%` }} />
        </span>
      )}
      <div className="goal-chip-links">
        {where && <button type="button" className="link" onClick={() => useGame.getState().jumpTo(where.pos)}>Show on map</button>}
        <button type="button" className="link" onClick={openLedger}>Score ledger</button>
      </div>
    </div>
  </details>;
}

/**
 * Rome's Colonia Victrix in the HUD: a slim collapsible chip while building toward a level-3
 * veteran, and an inline action chip once a veteran is ready to found or the Colonia stands.
 */
function ColoniaGoalRow({ view }: { view: PlayerView }) {
  const p = view.faction_goal!, goal = FACTION_GOAL.Rome;
  const vp = factionGoalVp('Rome');
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const standing = goalCities(view).find((g) => g.kind === 'colonia' && g.of === view.me);
  const founder = coloniaFounder(view, orders);
  const ordered = !standing && view.actions?.colonia?.founders.some((u) => orders.some((o) => o.type === 'FoundCity' && o.unit === u));
  const state = standing ? (standing.holder === view.me ? 'held' : 'lost') : founder !== null || ordered ? 'ready' : 'before';
  const label = cappedGoalLabel(p.label);
  const selected = useGame((s) => s.selection);
  const founderSelected = founder !== null && selected?.kind === 'unit' && selected.id === founder;
  const tip = <><p><b>{goal.name}</b> · +{vp} VP</p><p>{factionGoalRule('Rome')}.</p><p className="muted">{factionGoalTerms('Rome')}.</p></>;
  const c = view.actions?.colonia, level = c?.level ?? 3;
  const lost = state === 'lost' ? `${empireHolds([empireIfMet(view, standing!.holder)])} it in ${standing!.name}. Retake the city.` : null;
  const short = ordered ? 'founded when the turn ends'
    : state === 'held' ? `you hold it in ${standing!.name}` : lost ? lost
    : state === 'ready' ? (atFullHealth(view, founder) ? `a level ${level} melee veteran is ready` : `your level ${level} melee veteran must heal to full health first`)
    : c && c.best > 0 ? `best melee veteran is level ${c.best} of ${level}` : 'no melee veteran yet';

  if (state === 'before') {
    return (
      <details className="sidebar-goal goal-chip" data-testid="faction-goal-chip" data-goal-action="Colonia" data-colonia-state={state}>
        <summary>
          <Tip hoverOnly placement="left" className="goal-chip-head" content={tip}>
            <RingMedallion icon={goal.icon} tone="hollow" size={18} />
            <span className="goal-chip-name">{goal.name}</span>
          </Tip>
          <span className="goal-chip-meta">{c?.best ?? 0}/{level} · <Amounts text={`+${vp} VP`} /></span>
        </summary>
        <div className="goal-chip-body">
          <p className="goal-action-note goal-action-progress colonia-status" data-testid="colonia-progress">{label}</p>
          <span className="faction-goal-meter" role="progressbar" aria-label={`${goal.name}: ${label}`} aria-valuemin={0} aria-valuemax={p.target} aria-valuenow={Math.min(p.value, p.target)}><i style={{ width: `${Math.min(100, 100 * p.value / Math.max(1, p.target))}%` }} /></span>
          <p className="goal-action-why colonia-why">Promote a melee unit to level {level}. {COLONIA_SITE_RULE}</p>
        </div>
      </details>
    );
  }

  return <section className="sidebar-goal sidebar-goal-action goal-chip" data-testid="faction-goal-chip">
    <section className={`goal-action${state === 'held' ? ' ordered' : ''}`} aria-label={`${goal.name}: your faction goal`} data-goal-action="Colonia" data-colonia-state={state}>
      <Tip as="div" className="goal-action-head" content={tip}>
        <RingMedallion icon={goal.icon} tone={state === 'held' ? 'gilt' : 'hollow'} size={24} />
        <h3>{goal.name}</h3>
        <VpSeal vp={vp} />
      </Tip>
      <p className="goal-action-note goal-action-progress colonia-status" data-testid="colonia-progress">{ordered ? 'Ordered: your veteran founds it when the turn ends' : lost ?? label}</p>
      <p className="goal-action-note colonia-compact" data-testid="colonia-compact">{goal.name} · +{vp} VP: {short}</p>
      {state === 'ready' && founder !== null && !founderSelected && <button className="btn goal-action-btn" onClick={() => useGame.getState().select({ kind: 'unit', id: founder }, true)}>Select the veteran</button>}
      {(state === 'held' || state === 'lost') && standing && <button className="link" onClick={() => useGame.getState().jumpTo(standing.at)}>Show on map</button>}
    </section>
  </section>;
}
