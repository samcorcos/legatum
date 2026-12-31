// Provinces (Beta): after you lose a city you ran, which province city takes its place, in a card over the map that never
// blocks the turn. It waits for a full-screen moment and for the governors' questions, which are stops in the turn's
// queue (`governorAsk.ts`). Its × puts it away until next turn.
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { cityRows, replacementRows } from '../citiesOverview';
import { feel } from '../feel';
import { newForgeAsks, openForgeAsk } from '../governorAsk';
import { answerDecision } from '../notice';
import { runByHandAnswer, withRunByHand } from '../provinces';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { Icon } from './bits';
import { ReplacementChoice } from './ProvinceControls';

export function ProvincePrompts() {
  const view = useGame((s) => (s.views ? s.views[s.seat] ?? null : null));
  const readOnly = useGame(isReadOnlyObserver);
  if (!view?.provinces?.offer || view.finished || readOnly) return null;
  return <Offer key={`${view.me}:${view.turn}`} view={view} />;
}

function Offer({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const busy = useGame((s) => !!s.busy);
  const asked = useGame((s) => s.forgeAsked);
  const selection = useGame((s) => s.selection);
  const { active, holding } = useCelebration();
  const [closed, setClosed] = useState(false);
  // One question at a time.
  const asking = newForgeAsks(view, orders, errors, asked).length > 0 || !!openForgeAsk(view, orders, errors, selection);
  const shown = !closed && !busy && !holding && !heldMoment(active) && !asking && runByHandAnswer(orders) === undefined;
  const rows = useMemo(() => replacementRows(view, cityRows(view, orders)), [view, orders]);
  const card = useRef<HTMLElement>(null);
  // The line about the last answer goes under the card (ProvinceControls.css).
  useLayoutEffect(() => {
    const el = card.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    const observer = new ResizeObserver(() => game.style.setProperty('--prompts-bottom', `${el.offsetTop + el.offsetHeight}px`));
    observer.observe(el);
    return () => observer.disconnect();
  }, [shown]);
  if (!shown) return null;
  return <section ref={card} className="pv-prompts paper-grain" role="region" aria-label="Run another city yourself?" data-testid="run-by-hand-offer" data-tip-avoid>
    <button type="button" className="icon-btn pv-prompts-x" aria-label="Close until next turn" onClick={() => { feel.select(); setClosed(true); }}><Icon name="ui-cross" size={12} /></button>
    <h3>Run another city yourself?</h3>
    <p className="pv-note">You lost a city you ran. Choose one to take its place.</p>
    <ReplacementChoice view={view} rows={rows} orders={orders} disabled={false} />
    <button type="button" className="btn" onClick={() => answerDecision(`Governors keep these cities. You can still choose one ${view.provinces?.free_choice ? 'in its city panel' : 'on the Cities screen'}.`, (list) => withRunByHand(list, null), undefined, 'commit')}>No, leave them to governors</button>
  </section>;
}
