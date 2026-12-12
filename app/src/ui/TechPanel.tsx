import { useEffect, useId, useLayoutEffect, useRef } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import { feel } from '../feel';
import type { TechId } from '../types';
import { effectiveResearchQueue, pendingResearchQueue, setResearchQueue } from '../orders';
import { firstScienceForecast } from '../research';
import { Icon, YieldIcon } from './index';
import { closeTips } from './Tip';
import { Amount, Amounts } from './Amounts';
import { TechTree } from './TechTree';
import { usePhoneLayout } from './usePhoneLayout';
import { legalQueue, queueThrough, removeFromQueue, queueSchedule, researchCatalog, unpaidTreatise, researchFirst, withOrderedTreatise } from './eraResearch';
import './research.css';

export function TechPanel() {
  const open = useGame((s) => s.techOpen);
  const observerActive = useGame(isReadOnlyObserver);
  const view = useGame((s) => s.views ? s.views[s.seat] : null);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  // A phone closes the tree with Done at the thumb (TechTree), so the head has no second Close.
  const phone = usePhoneLayout();
  const closing = useRef(false);
  const titleId = useId();
  const visible = open && !!view;
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!visible || !el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    el.showModal();
    closeButton.current?.focus({ preventScroll: true });
    return () => {
      // Cleanup is not a user dismissal (including StrictMode's effect replay).
      closing.current = true;
      el.close();
      closing.current = false;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, [visible]);
  // Clearing a queue can remove the focused control and leave focus on <body>.
  // Keep Escape available even when focus has fallen outside the dialog.
  useEffect(() => {
    if (!visible) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || dialog.current?.contains(e.target as Node)) return;
      e.preventDefault();
      set({ techOpen: false });
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [visible, set]);
  if (!visible || !view) return null;
  const r = view.research;
  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const seatOrders = orders ?? [];
  const queue = effectiveResearchQueue(seatOrders, r);
  const science = view.economy.science_per_turn.total;
  const conversionOrder = orders?.findLast((o) => o.type === 'SetScienceConversion');
  const conversion = conversionOrder?.type === 'SetScienceConversion' ? conversionOrder.to : r.science_conversion ?? 'Gold';
  const cityScience = view.economy.science_per_turn.parts.filter(([label]) => view.cities.some((c) => c.owner === view.me && c.name === label));
  const localForecast = cityScience.reduce((sum, [, amount]) => sum + Math.floor(amount / 2), 0);
  const chooseConversion = (to: 'Gold' | 'Food' | 'Production') => editOrders((current) => [
    ...current.filter((o) => o.type !== 'SetScienceConversion'),
    { type: 'SetScienceConversion', to },
  ], 'queue');
  const noScience = firstScienceForecast(view);
  // The techs this faction researches: a skipped one (it gives the faction nothing) is not counted.
  const catalog = researchCatalog(r);
  const knownCount = catalog.filter((t) => r.known.includes(t.tech)).length;
  const locked = view.finished || observerActive;
  const complete = knownCount === catalog.length;
  // A Treatise ordered this turn takes stored Science before research does, so every date counts it.
  const forecastView = withOrderedTreatise(view, seatOrders, errors ?? []);
  const schedule = queueSchedule(forecastView.research, queue, science, view.turn, unpaidTreatise(forecastView));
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
  const goalOrder = orders?.findLast((o) => o.type === 'SetResearchGoal');
  const goal = goalOrder?.type === 'SetResearchGoal' ? goalOrder.tech : r.goal ?? null;
  const setGoal = (tech: TechId | null) => {
    if (locked) return;
    feel.select();
    editOrders((current) => {
      const rest = current.filter((o) => o.type !== 'SetResearchGoal');
      return tech === (r.goal ?? null) ? rest : [...rest, { type: 'SetResearchGoal', tech }];
    }, 'queue');
  };

  return <dialog ref={dialog} className="modal tech-modal research-takeover" data-game-overlay aria-labelledby={titleId} data-dismissible="research"
    onCancel={(e) => { e.preventDefault(); set({ techOpen: false }); }}
    onClose={(e) => { if (!closing.current && !e.currentTarget.open) set({ techOpen: false }); }}
    onPointerDown={(e) => {
      if (e.target !== e.currentTarget) return;
      const rect = e.currentTarget.getBoundingClientRect();
      if (e.clientX < rect.left || e.clientX > rect.right || e.clientY < rect.top || e.clientY > rect.bottom) set({ techOpen: false });
    }}
    onKeyDown={(e) => {
      // Keep game shortcuts out of the modal, but retain native control keys.
      e.stopPropagation();
      if (e.key === 'Escape') { e.preventDefault(); set({ techOpen: false }); }
      if (e.key !== 'Tab') return;
      const stops = [...e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled), select:not(:disabled), summary, [tabindex="0"]')]
        .filter((el) => !el.closest('[hidden], [inert]') && (!el.closest('details:not([open])') || (el.tagName === 'SUMMARY' && el.parentElement?.matches('details:not([open])'))));
      const first = stops[0], last = stops.at(-1);
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
    }}>
      <div className="modal-head">
        <div className="research-head-main"><h2 id={titleId}>Research</h2><div className="muted"><Amount n={science} unit="Science" /> per turn · <Amount n={r.progress} unit="Science" /> stored{unpaidTreatise(forecastView) !== null ? ', going to your Treatise' : ''} · {knownCount} of {catalog.length} technologies known</div>
          {noScience && <p className="research-no-science"><Amounts text={noScience} /></p>}</div>
        {!(phone && !complete) && <div className="research-head-actions"><button ref={closeButton} className="btn quiet" onClick={() => set({ techOpen: false })} aria-label="Close research">Close <kbd>Esc</kbd></button></div>}
      </div>
      {!complete ? <TechTree view={forecastView} faction={faction} queue={queue} schedule={schedule} goal={goal} locked={locked} open={visible} pending={pendingResearchQueue(seatOrders) !== null} onResearchNow={researchNow} onReplace={replaceOnTree} onQueue={queueOnTree} onRemove={remove} onClearQueue={locked ? undefined : () => editQueue([])} onGoal={setGoal} onClose={() => set({ techOpen: false })} /> :
      <div className="research-scroll">
        {knownCount === catalog.length && <section className="science-conversion" aria-label="Science after research">
          <h3>After the last technology</h3>
          <p>Every technology is known. Half your Science now becomes Gold, Food or Production: choose which. You can change it every turn.</p>
          <div className="science-conversion-options" role="group" aria-label="What half your Science becomes">
            {(['Gold', 'Food', 'Production'] as const).map((to) => {
              const gain = to === 'Gold' ? Math.floor(science / 2) : localForecast;
              const chosen = conversion === to;
              return <button key={to} type="button" className={`science-choice${chosen ? ' chosen' : ''}`} data-conversion={to} disabled={locked} aria-pressed={chosen} onClick={() => chooseConversion(to)}>
                <span className="science-choice-name"><YieldIcon k={to.toLowerCase() as 'gold' | 'food' | 'production'} size={20} /><b>{to}</b>{chosen && <span className="science-choice-mark"><Icon name="ui-check" size={12} /> Chosen</span>}</span>
                <span className="science-choice-gain"><Amount sign="+" n={gain} unit={to} /> per turn</span>
                <small>{to === 'Gold' ? 'Half of your empire’s Science goes to the treasury.' : `Each city turns half its own Science into ${to}: ${cityScience.map(([name, amount]) => `${name} +${Math.floor(amount / 2)}`).join(', ')}.`}</small>
              </button>;
            })}
          </div>
        </section>}
      </div>}
      <div className="modal-foot muted">Forecasts use today's Science, prices and discounts; other empires and city growth can change them. Stored Science carries over, with at most one technology finished per turn.</div>
  </dialog>;
}
