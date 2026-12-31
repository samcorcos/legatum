import { useEffect, useId, useRef, type CSSProperties } from 'react';
import { isNoGoldPlayer } from '../data';
import { isReadOnlyObserver, useGame } from '../store';
import { feel } from '../feel';
import type { TechId } from '../types';
import { effectiveResearchQueue, pendingResearchQueue, recursiveAiRefusal, researchGoal, setResearchGoal, setResearchQueue, toggleRecursiveAi } from '../orders';
import { firstScienceForecast, researchTitle } from '../research';
import { thousands } from '../score';
import { Icon, YieldIcon } from './index';
import { Tip } from './Tip';
import { useModalDialog } from './useModalDialog';
import { Amount, Amounts } from './Amounts';
import { TechTree } from './TechTree';
import { RecursiveAiChoice } from './RecursiveAiChoice';
import { legalQueue, queueThrough, removeFromQueue, queueSchedule, researchCatalog, researchFirst } from './eraResearch';
import './research.css';

export function TechPanel() {
  const open = useGame((s) => s.techOpen);
  const focus = useGame((s) => s.techFocus);
  const observerActive = useGame(isReadOnlyObserver);
  const view = useGame((s) => s.views ? s.views[s.seat] : null);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const closeButton = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const visible = open && !!view;
  useEffect(() => { if (!open) set({ techFocus: null }); }, [open]);
  const close = () => set({ techOpen: false });
  const { dialogProps } = useModalDialog({ open: visible, onClose: close, initialFocus: closeButton, restoreFocus: true, backdrop: 'pointerdown', windowEscape: true, trapKeys: true });
  if (!visible || !view) return null;
  const r = view.research;
  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const seatOrders = orders ?? [];
  const queue = effectiveResearchQueue(seatOrders, r);
  const science = view.economy.science_per_turn.total;
  const conversionOrder = orders?.findLast((o) => o.type === 'SetScienceConversion');
  // The Inca have no Gold, so Science never becomes any.
  const conversions = (['Gold', 'Food', 'Production'] as const).filter((to) => to !== 'Gold' || !isNoGoldPlayer(view));
  const chosenConversion = conversionOrder?.type === 'SetScienceConversion' ? conversionOrder.to : r.science_conversion ?? 'Gold';
  const conversion = conversions.includes(chosenConversion) ? chosenConversion : 'Production';
  const anyConversion = conversions.length === 3 ? 'Gold, Food or Production' : 'Food or Production';
  const cityScience = view.economy.science_per_turn.parts.filter(([label]) => view.cities.some((c) => c.owner === view.me && c.name === label));
  const localForecast = cityScience.reduce((sum, [, amount]) => sum + Math.floor(amount / 2), 0);
  const conversionGain = (to: 'Gold' | 'Food' | 'Production', sign: '+' | '' = '+') => <Amount sign={sign} n={thousands(to === 'Gold' ? Math.floor(science / 2) : localForecast)} unit={to} />;
  const chooseConversion = (to: 'Gold' | 'Food' | 'Production') => editOrders((current) => [
    ...current.filter((o) => o.type !== 'SetScienceConversion'),
    { type: 'SetScienceConversion', to },
  ], 'queue');
  const noScience = firstScienceForecast(view, observerActive);
  // The techs this faction researches: a skipped one (it gives the faction nothing) is not counted.
  const catalog = researchCatalog(r);
  const knownCount = catalog.filter((t) => r.known.includes(t.tech)).length;
  const locked = view.finished || observerActive;
  const complete = knownCount === catalog.length;
  const again = complete ? r.again : undefined;
  // Researching Recursive AI again takes all the Science, so none is converted.
  const repeating = !!again && (again.under_way || recursiveAiRefusal(seatOrders, errors ?? []) === null);
  const schedule = queueSchedule(r, queue, science, view.turn);
  const editQueue = (techs: TechId[]) => editOrders((o) => setResearchQueue(o, techs, r), 'queue');
  const researchNow = (tech: TechId) => {
    if (locked || queue[0] === tech) return;
    editQueue(legalQueue(r, researchFirst(queue, tech)));
  };
  const remove = (tech: TechId) => { if (!locked) editQueue(removeFromQueue(r, queue, tech)); };
  // Plain click replaces the queue with the chosen technology (and its prerequisite path);
  // Shift+click or the card's + button appends to the existing queue.
  const replaceOnTree = (tech: TechId) => {
    if (locked || r.known.includes(tech)) return;
    editQueue(queueThrough(r, [], tech));
  };
  const queueOnTree = (tech: TechId) => {
    if (locked) return;
    if (!queue.includes(tech)) editQueue(queueThrough(r, queue, tech));
  };
  const goal = researchGoal(seatOrders, r);
  const setGoal = (tech: TechId | null) => {
    if (locked) return;
    feel.select();
    editOrders((current) => setResearchGoal(current, tech, r), 'queue');
  };

  return <dialog {...dialogProps} className="modal tech-modal research-takeover" data-game-overlay aria-labelledby={titleId} data-dismissible="research">
      <div className="modal-head">
        <div className="research-head-main"><h2 id={titleId}>{researchTitle(view, observerActive)}</h2><div className="muted"><Amount n={thousands(science)} unit="Science" /> per turn · <Amount n={thousands(r.progress)} unit="Science" /> stored · {knownCount} of {catalog.length} technologies known</div>
          {noScience && <p className="research-no-science"><Amounts text={noScience} /></p>}</div>
        <div className="research-head-actions"><button ref={closeButton} className="btn quiet" onClick={() => set({ techOpen: false })} aria-label="Close research">Close <kbd>Esc</kbd></button></div>
      </div>
      {complete && <section className="science-conversion" aria-label="Science after research">
        <h3>After the last technology</h3>
        {locked ? <p>Every technology is known. {repeating ? <>All {observerActive ? 'the' : 'your'} Science goes to Recursive AI.</> : <>Half {observerActive ? 'the' : 'your'} Science becomes {conversionGain(conversion, '')} per turn.</>}</p> : <>
          <p>Every technology is known. {repeating ? `All your Science goes to Recursive AI. After that, half of it becomes your choice of ${anyConversion}.`
            : again ? `Turn half your Science into ${anyConversion}, or put all of it into Recursive AI.`
              : `Half your Science now becomes ${anyConversion}: choose which. You can change it every turn.`}</p>
          <div className={`science-conversion-options${again ? ' with-again' : ''}`} style={{ '--conversions': conversions.length } as CSSProperties} role="group" aria-label={again ? 'What your Science does now' : 'What half your Science becomes'}>
            {conversions.map((to) => {
              const chosen = conversion === to;
              const card = <button type="button" className={`science-choice${chosen ? ' chosen' : ''}`} data-conversion={to} aria-pressed={chosen} onClick={() => chooseConversion(to)}>
                <span className="science-choice-name"><YieldIcon k={to.toLowerCase() as 'gold' | 'food' | 'production'} size={20} /><b>{to}</b>{chosen && <span className="science-choice-mark"><Icon name="ui-check" size={12} /> {repeating ? 'Next' : 'Chosen'}</span>}</span>
                <span className="science-choice-gain">{conversionGain(to)} per turn</span>
                <small>{again ? (to === 'Gold' ? 'Half of all your Science.' : 'Half of each city’s Science.') : to === 'Gold' ? 'Half of your empire’s Science goes to the treasury.' : `Each city turns half its own Science into ${to}.`}</small>
              </button>;
              // The cities behind the total: one list for Food and Production, so the cards leave it to a tooltip.
              return <Tip key={to} as="div" content={to === 'Gold' ? null : `${to} from each city: ${cityScience.map(([name, amount]) => `${name} +${Math.floor(amount / 2)}`).join(', ')}`}>{card}</Tip>;
            })}
            {again && <RecursiveAiChoice view={view} again={again} orders={seatOrders} errors={errors ?? []} forgone={conversionGain(conversion, '')}
              onToggle={() => { feel.select(); editOrders(toggleRecursiveAi, 'queue'); }} />}
          </div>
        </>}
      </section>}
      <TechTree view={view} faction={faction} queue={complete ? [] : queue} schedule={complete ? [] : schedule} goal={goal} locked={locked} complete={complete} watching={observerActive} open={visible} focus={focus} pending={pendingResearchQueue(seatOrders) !== null} onResearchNow={researchNow} onReplace={replaceOnTree} onQueue={queueOnTree} onRemove={remove} onClearQueue={locked ? undefined : () => editQueue([])} onGoal={setGoal} />
      <div className="modal-foot muted">Forecasts use today's Science, prices and discounts; other empires and city growth can change them. Stored Science carries over, with at most one technology finished per turn.</div>
  </dialog>;
}
