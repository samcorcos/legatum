import type { ReactNode } from 'react';
import { RECURSIVE_AI_PERCENT } from '../data';
import { howToGet } from '../market';
import { recursiveAiRefusal } from '../orders';
import { thousands } from '../score';
import { materialShortage } from '../stockpile';
import type { Order, OrderError, PlayerView, RecursiveAiAgain } from '../types';
import { Amount, Amounts } from './Amounts';
import { queueSchedule } from './eraResearch';
import { Icon } from './index';
import { pendingSpend } from './productionPurchases';
import { Tip } from './Tip';

/** The choice beside Gold, Food and Production: research Recursive AI again (core `recursive_ai`). `forgone` is what half the Science becomes otherwise. */
export function RecursiveAiChoice({ view, again, orders, errors, forgone, onToggle }: {
  view: PlayerView; again: RecursiveAiAgain; orders: Order[]; errors: readonly OrderError[]; forgone: ReactNode; onToggle: () => void;
}) {
  const refusal = recursiveAiRefusal(orders, errors);
  const on = refusal === null || again.under_way;
  // The stockpile after this turn's other orders, in the core's words. A refused order stays removable.
  const blocker = on || refusal ? null : materialShortage(pendingSpend(view, orders, errors).forecast(), [{ kind: 'Microchips', amount: again.microchips }]);
  // The core's words end with how to make more, or when enough will be there. The market or a deal is the other way.
  const get = howToGet(view, 'Microchips'), other = get ? ` Or ${get}.` : '';
  const done = queueSchedule(view.research, ['RecursiveAi'], view.economy.science_per_turn.total, view.turn)[0]?.arrivalTurn;
  const egypt = view.players.find((p) => p.id === view.me)?.faction === 'Egypt';
  const until = done == null ? 'until it is done' : `until turn ${done}`;
  const next = again.percent + RECURSIVE_AI_PERCENT;
  const details = <>
    {refusal && <div><Amounts text={refusal + (refusal.includes('Microchips:') ? other : '')} /></div>}
    <div>{egypt ? `Surplus Food adds ${again.percent}% more build progress now, and ${next}% after this.` : `Every city has +${again.percent}% Production now, and +${next}% after this.`}</div>
    <div>With today’s cities that is +{thousands(again.gain)} {egypt ? 'build progress' : 'Production'} per turn.</div>
    <div>Costs {thousands(again.cost)} Science and {again.microchips} Microchips.</div>
  </>;
  // The card has room for what is missing; the details give the whole refusal.
  const missing = refusal?.replace(/\.( .*)?$/, '');
  const mark = again.under_way ? 'Under way' : refusal ? 'Can’t start' : on ? 'Chosen' : null;
  return <Tip as="div" className="again-tip" info="Details of Recursive AI again" content={details}>
    <button type="button" className={`science-choice${on ? ' chosen' : ''}`} data-testid="recursive-ai-again" aria-pressed={on} disabled={again.under_way || !!blocker} onClick={onToggle}>
      <span className="science-choice-name"><Icon name="milestone-six-techs" size={20} /><b>Recursive AI again</b>{mark && <span className="science-choice-mark">{on && <Icon name="ui-check" size={12} />} {mark}</span>}</span>
      <span className="science-choice-gain">{egypt ? `+${thousands(again.gain)} build progress` : <Amount sign="+" n={thousands(again.gain)} unit="Production" />} per turn</span>
      <small>{again.under_way ? `Takes all your Science ${until}.`
        : refusal ? <><Amounts text={`${missing}.`} /> Choose this again to remove the order.</>
          : blocker ? <Amounts text={blocker + other} />
            : <>{again.microchips} Microchips and all your Science {until}, so no {forgone} per turn. Can’t be stopped.</>}</small>
    </button>
  </Tip>;
}
