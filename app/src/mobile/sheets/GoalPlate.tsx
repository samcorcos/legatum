// The faction goal's confirm on a phone: a plate (docs/design/phone-native/02-spec.md, section 12's shape), never the
// desktop dialog. Your leader over the era's painting, the question, what it gains and costs, a row per city it
// touches, then `Not now` and the one filled button that orders it. Opened by This turn's goal row, its decision row,
// the unit tray's Retire and the G key (the store's `goalDialog`).
import { useEffect } from 'react';
import { leaderPortraitUrl, largePortraitUrl } from '../../brand/ornaments';
import { worldEra } from '../../celebrate/eraArt';
import { factionGoalVp } from '../../data';
import { feel } from '../../feel';
import { goalDialogAvailable, goalDialogBlocker, goalDialogButton, goalDialogHeading, goalDialogOrder, goalDialogScores, goalOf } from '../../goalActionModel';
import { answerDecision } from '../../notice';
import { useGame } from '../../store';
import { Icon } from '../../ui/index';
import { useReducedMotion } from '../../ui/useReducedMotion';
import { eraPic } from '../moments/PhoneMoment';
import { Plate, PlateLink } from '../moments/Plate';
import { goalPlateText } from './goalPlateText';
import '../moments/moments.css';
import './turn.css';

export function GoalPlate() {
  const dialog = useGame((s) => s.goalDialog);
  const unit = useGame((s) => s.goalDialogUnit);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const orders = useGame((s) => s.orders[s.seat]);
  const reduced = useReducedMotion();
  const me = view?.players.find((p) => p.id === view.me);
  const up = !!dialog && !!view && !!me && goalDialogAvailable(view, dialog, unit);
  // Escape is Not now (a keyboard on an iPad or the web).
  useEffect(() => {
    if (!up) return;
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); useGame.getState().set({ goalDialog: null, goalDialogUnit: null }); } };
    window.addEventListener('keydown', esc);
    return () => window.removeEventListener('keydown', esc);
  }, [up]);
  if (!up || !dialog || !view || !me) return null;
  const close = () => { feel.select(); useGame.getState().set({ goalDialog: null, goalDialogUnit: null }); };
  const blocker = goalDialogBlocker(view, dialog, unit);
  const confirm = () => {
    useGame.getState().set({ goalDialog: null, goalDialogUnit: null });
    const order = goalDialogOrder(view, dialog, unit);
    if (order) answerDecision(order.message, order.edit, undefined, 'commit');
  };
  const goal = goalOf(me.faction, dialog);
  const text = goalPlateText(view, dialog, unit, orders ?? []);
  const portrait = leaderPortraitUrl(me.faction);
  const button = goalDialogButton(view, me.faction, dialog);
  return <div className="m-goal-plate">
    <Plate testId="goal-plate" label={goalDialogHeading(view, dialog)} reduced={reduced} className="goal contact" art={eraPic(worldEra(view))}
      figure={portrait ? { src: portrait, x2: largePortraitUrl(me.faction), kind: 'portrait' } : null}
      kicker={<span className="m-goal-kick"><Icon name={goal.icon} size={14} />{dialog === 'Sakoku' || dialog === 'SakokuReopen' ? 'Sakoku' : goal.name}{goalDialogScores(dialog) && <> · +{factionGoalVp(me.faction)} VP</>}</span>}
      title={goalDialogHeading(view, dialog)}
      actions={<>
        <PlateLink testId="goal-not-now" onClick={close}>Not now</PlateLink>
        <button type="button" className="m-plate-go" data-primary-action data-testid="goal-confirm" disabled={!!blocker} onClick={confirm}>{button}</button>
      </>}>
      <ul className="m-plate-rows" data-testid="goal-lines">
        {text.gains.map((l) => <li key={l} className="gain"><Icon name="vp" size={16} />{l}</li>)}
        {text.costs.map((l) => <li key={l} className="cost"><Icon name="ui-cross" size={16} />{l}</li>)}
        {text.notes?.map((l) => <li key={l}><Icon name="ui-check" size={16} />{l}</li>)}
      </ul>
      {text.rows.length > 0 && <ul className="m-goal-cities" data-testid="goal-cities">
        {text.rows.map((r) => <li key={r.name} className={r.tone}><b>{r.name}</b><span>{r.what}</span></li>)}
      </ul>}
      {blocker ? <p className="m-plate-lines warn" role="alert">{blocker}</p> : <p className="m-plate-lines one">{text.when}</p>}
    </Plate>
  </div>;
}
