import { createPortal, flushSync } from 'react-dom';
import { useEffect, useState } from 'react';
import { itemKey, itemName, sameItem } from '../data';
import { nileYields } from '../resources';
import type { CityYields, Faction, PlayerView, ProductionItem, ProductionOption } from '../types';
import { AdvisorRing, targetElement } from './Advisor';
import './ProductionAdvice.css';

interface Facts {
  view: PlayerView;
  cityId: number;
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
export function productionAdvice({ view, cityId, faction, yields, idle, options, queue, producing, turns, warning }: Facts) {
  const egypt = faction === 'Egypt';
  const key = egypt ? 'food' : 'production';
  const unit = egypt ? 'Food' : 'Production';
  const sources = yields.sources.filter(s => s.yields[key]).map(s => s.label + ' ' + s.yields[key]);
  const why = egypt ? 'Egypt builds with the Food left after feeding the city. Choose Grow to put that Food into growth instead.'
    : 'You get ' + yields.total.production + ' Production per turn' + (sources.length ? ' (' + sources.join(', ') + ')' : '') + '.';
  const keep = producing ? itemName(producing, faction) + (turns && turns > 0 ? ' should finish in ' + duration(turns) + ' at this pace.' : ' has no finish date yet.')
    : 'There’s no active build. Choose one in the list below.';
  const picks = options.flatMap(o => {
    if (!(o.turns > 0) || o.resource_blocker || o.no_room || sameItem(o.item, producing) || queue.some(item => sameItem(item, o.item))) return [];
    const tile = o.improvement;
    const after = o.item.kind === 'Building' && view.research.unlocks.find(u => sameItem(u.item, o.item))?.cities?.find(c => c.city === cityId && !c.blocker);
    const gain = tile ? nileYields(faction, tile.gain)[key] : after ? after.yields_after.total[key] - idle.total[key] : 0;
    if (gain <= 0) return [];
    const name = itemName(o.item, faction);
    const effect = tile ? 'That tile gains ' + gain + ' ' + unit + '.' : 'With no build selected, the city would make ' + gain + ' more ' + unit + ' per turn.';
    return [{ name, value: itemKey(o.item), turns: o.turns, text: (tile?.repair ? 'Repair the ' : 'Consider the ') + name + ' (' + duration(o.turns) + '). ' + effect }];
  });
  const pick = picks.sort((a, b) => a.turns - b.turns)[0];
  return { why, keep, pick, warning, active: !!producing };
}

export function ProductionAdvice(props: Facts) {
  const [open, setOpen] = useState(false);
  return <details className="production-advice" onToggle={e => setOpen(e.currentTarget.open)}>
    <summary>{props.faction === 'Egypt' ? 'How can I build faster here?' : 'How can I improve production here?'}</summary>
    {open && <Answer {...productionAdvice(props)} />}
  </details>;
}

function Answer({ why, keep, pick, warning, active }: ReturnType<typeof productionAdvice>) {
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
    return () => button.removeEventListener('blur', clear);
  }, [ring, pick?.value]);
  return <>
    {warning && <p>{warning}</p>}
    <p>{why}</p>
    <p>{pick ? pick.text : 'I can’t see a build that would raise it right now.'}</p>
    {pick && <button className="btn" onClick={() => {
      const find = () => targetElement({ kind: 'control', name: 'build', value: pick.value });
      const first = find();
      // The phone groups builds under “All”. Expand only that list, never click a build.
      if (first?.hasAttribute('data-advisor-unfold')) flushSync(() => first.click());
      const button = find();
      button?.scrollIntoView({ block: 'center' });
      button?.focus({ preventScroll: true });
      if (button && !document.querySelector('[data-testid="advisor"]')) setRing(pick.value);
    }}>Show me</button>}
    {ring && ring === pick?.value && createPortal(<AdvisorRing target={{ kind: 'control', name: 'build', value: ring }} still />, document.body)}
    <details><summary>{active ? 'What if I keep my plan?' : 'What am I building?'}</summary><p>{keep}</p></details>
    {active ? <details><summary>What if I switch?</summary><p>Building something else first delays your current build. Its progress stays with it. Queue the new item to finish the current one first.</p></details>
      : <details><summary>Where do I start?</summary><p>Look below for a build you want. Check how many turns it takes before you choose it.</p></details>}
  </>;
}
