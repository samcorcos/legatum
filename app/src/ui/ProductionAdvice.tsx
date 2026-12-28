import { createPortal, flushSync } from 'react-dom';
import { useEffect, useState } from 'react';
import { tombOnAfterOrders } from '../goalCities';
import { nileBuildFood } from '../cityProgress';
import { isGrow, itemKey, itemName, sameItem } from '../data';
import { nileYields } from '../resources';
import type { CityYields, Faction, Order, PlayerView, ProductionItem, ProductionOption } from '../types';
import { AdvisorRing, targetElement } from './Advisor';
import './ProductionAdvice.css';

interface Facts {
  view: PlayerView;
  cityId: number;
  orders: Order[];
  surplus: number;
  faction?: Faction;
  yields: CityYields;
  idle: CityYields;
  options: ProductionOption[];
  queue: ProductionItem[];
  producing: ProductionItem | null;
  turns: number | null;
  warning: string | null;
}

const duration = (n: number) => n === 1 ? '1 turn' : n + ' turns';

// Use the same tile cards and completed-building previews as the picker. Option
// yields describe the build in progress, not the income after it finishes.
export function productionAdvice({ view, cityId, orders, surplus, faction, yields, idle, options, queue, producing, turns, warning }: Facts) {
  const egypt = faction === 'Egypt';
  const next = producing ?? queue[0];
  const bought = (item: ProductionItem) => orders.some(order =>
    order.type === 'BuyItem' && order.city === cityId && sameItem(order.item, item));
  const purchase = next && bought(next) ? 'You bought the ' + itemName(next, faction) + ' with Gold. It arrives when the turn ends.' : null;
  // The Nile line is gross Food converted to progress. The tomb takes it back,
  // even when Build was just ordered. Only a fully funded build can finish.
  if (egypt && tombOnAfterOrders(view, orders)) {
    // The suggestion list omits some queued items, including units. Check the full forecast.
    const waiting = !producing && next
      ? view.cities.find(c => c.id === cityId)?.detail?.options.find(o => sameItem(o.item, next)) : null;
    const funded = producing ? turns === 1 : waiting && !waiting.resource_blocker && !waiting.no_room
      && waiting.production_stored >= waiting.cost;
    const keep = purchase ?? (next && next.kind !== 'Project' && funded
      ? itemName(next, faction) + ' is already paid for and still finishes this turn.'
      : next ? itemName(next, faction) + ' waits until you pause or finish the Royal Tomb.'
      : 'You can leave this city idle until you pause or finish the Royal Tomb.');
    return { tomb: true as const, why: 'The Royal Tomb takes this city’s surplus Food. No new progress goes into local builds.', keep, pick: undefined };
  }
  const key = egypt ? 'food' : 'production';
  const unit = egypt ? 'Food' : 'Production';
  const sources = yields.sources.filter(s => s.yields[key]).map(s => s.label + ' ' + s.yields[key]);
  const growing = isGrow(producing);
  const food = producing && !growing ? nileBuildFood(yields) : surplus;
  const why = egypt ? 'Egypt builds with surplus Food. ' + (growing
    ? 'Grow is selected. Your Food balance is ' + food + ' per turn.'
    : producing ? food + ' Food goes into this build each turn.' : 'Your Food balance is ' + food + ' per turn.')
    : 'You get ' + yields.total.production + ' Production per turn' + (sources.length ? ' (' + sources.join(', ') + ')' : '') + '.';
  const keep = purchase ?? (producing?.kind === 'Project'
    ? growing ? 'Grow puts surplus Food into population growth.' : itemName(producing, faction) + ' runs until you switch.'
    : producing ? itemName(producing, faction) + (turns && turns > 0 ? ' should finish in ' + duration(turns) + ' at this pace.' : ' has no finish date yet.')
    : queue[0] ? itemName(queue[0], faction) + ' is next in your queue.'
    : 'There’s no active build. Choose one in the list below.');
  const picks = options.flatMap(o => {
    if (!(o.turns > 0) || o.resource_blocker || o.no_room || sameItem(o.item, producing) || queue.some(item => sameItem(item, o.item))) return [];
    if (bought(o.item)) return [];
    const tile = o.improvement;
    const after = o.item.kind === 'Building' && view.research.unlocks.find(u => sameItem(u.item, o.item))?.cities?.find(c => c.city === cityId && !c.blocker);
    const gain = tile ? nileYields(faction, tile.gain)[key] : after ? after.yields_after.total[key] - idle.total[key] : 0;
    if (gain <= 0) return [];
    const name = itemName(o.item, faction);
    const effect = tile ? 'That tile gains ' + gain + ' ' + unit + '.' : 'With no build selected, the city would make ' + gain + ' more ' + unit + ' per turn.';
    return [{ gain, tile: !!tile, value: itemKey(o.item), turns: o.turns, text: (tile?.repair ? 'Repair the ' : 'Consider the ') + name + ' (' + duration(o.turns) + '). ' + effect }];
  });
  // Keep the first category on a tie. A tile gain and a city forecast have different baselines.
  const pick = picks.reduce<typeof picks[number] | undefined>((best, p) =>
    !best || p.turns < best.turns || (p.turns === best.turns && p.tile === best.tile && p.gain > best.gain) ? p : best, undefined);
  return { tomb: false as const, why, keep, pick, warning: purchase ? null : warning, purchased: !!purchase, active: !!producing || queue.length > 0, project: producing?.kind === 'Project' };
}

export function ProductionAdvice(props: Facts) {
  const [open, setOpen] = useState(false);
  return <details className="production-advice" onToggle={e => setOpen(e.currentTarget.open)}>
    <summary>{props.faction === 'Egypt' ? 'How can I build faster here?' : 'How can I improve production here?'}</summary>
    {open && <Answer {...productionAdvice(props)} />}
  </details>;
}

function Answer(advice: ReturnType<typeof productionAdvice>) {
  if (advice.tomb) return <>
    <p>{advice.why}</p>
    <details><summary>What if I keep my plan?</summary><p>{advice.keep}</p></details>
    <details><summary>Would switching help?</summary><p>Changing the city’s build won’t free up Food. Pause work on the Royal Tomb to use surplus Food here again.</p></details>
  </>;
  return <BuildAnswer {...advice} />;
}

function BuildAnswer({ why, keep, pick, warning, purchased, active, project }: Extract<ReturnType<typeof productionAdvice>, { tomb: false }>) {
  const [ring, setRing] = useState('');
  useEffect(() => {
    if (!ring) return;
    const button = targetElement({ kind: 'control', name: 'build', value: ring });
    if (!button || document.activeElement !== button || ring !== pick?.value) {
      setRing('');
      return;
    }
    const clear = () => setRing('');
    button.addEventListener('blur', clear);
    const cards = new MutationObserver(() => {
      if (document.querySelector('[data-advisor-id]')) clear();
    });
    cards.observe(document.body, { childList: true, subtree: true });
    return () => {
      cards.disconnect();
      button.removeEventListener('blur', clear);
    };
  }, [ring, pick?.value]);
  return <>
    {warning && <p>{warning}</p>}
    <p>{why}</p>
    <p>{pick ? pick.text : 'I don’t see another build that would help right now.'}</p>
    {pick && <button className="btn" onClick={() => {
      const find = () => targetElement({ kind: 'control', name: 'build', value: pick.value });
      const first = find();
      // The phone groups builds under “All”. Expand only that list, never click a build.
      if (first?.hasAttribute('data-advisor-unfold')) flushSync(() => first.click());
      const button = find();
      button?.scrollIntoView({ block: 'center' });
      button?.focus({ preventScroll: true });
      if (button && !document.querySelector('[data-advisor-id]')) setRing(pick.value);
    }}>Show me</button>}
    {ring && ring === pick?.value && createPortal(<AdvisorRing target={{ kind: 'control', name: 'build', value: ring }} still />, document.body)}
    <details><summary>{active ? 'What if I keep my plan?' : 'What am I building?'}</summary><p>{keep}</p></details>
    {active ? <details><summary>What if I switch?</summary><p>{purchased ? 'Switching builds does not cancel your purchase.' : project ? 'Choosing a build stops the project.' : 'Building something else first delays your current plan. Progress stays with each item.'}</p></details>
      : <details><summary>Where do I start?</summary><p>Look below for a build you want. Check how many turns it takes before you choose it.</p></details>}
  </>;
}
