import { tombOnAfterOrders } from '../goalCities';
import { nileBuildFood } from '../cityProgress';
import { builtItemName, isConscript, isGrow, itemKey, itemName, sameItem } from '../data';
import { missionWork } from '../missions/model';
import { nileYields } from '../resources';
import { cityAdvised, cityAtTurnEnd, pendingSpend } from './productionPurchases';
import type { CityYields, Faction, Order, OrderError, PlayerView, ProductionItem, ProductionOption } from '../types';

export interface ProductionFacts {
  view: PlayerView;
  cityId: number;
  orders: Order[];
  errors?: OrderError[];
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

// Use the same completed yields as the build list. Option
// yields describe the build in progress, not the income after it finishes.
export function productionAdvice({ view, cityId, orders, errors, surplus, faction, yields, idle, options, queue, producing, turns, warning }: ProductionFacts) {
  const egypt = faction === 'Egypt';
  const next = producing ?? queue[0];
  const bought = (item: ProductionItem) => orders.some(order =>
    order.type === 'BuyItem' && order.city === cityId && sameItem(order.item, item));
  const purchase = next && bought(next) ? isConscript(next, faction) ? 'You bought ' + builtItemName(next, faction) + ' with Gold. They arrive when the turn ends.'
    : 'You bought the ' + itemName(next, faction) + ' with Gold. It arrives when the turn ends.' : null;
  // The Nile line is gross Food converted to progress. The tomb takes it back,
  // even when Build was just ordered. Only a fully funded build can finish.
  if (egypt && tombOnAfterOrders(view, orders)) {
    // The suggestion list omits some queued items, including units. Check the full forecast.
    const city = !producing && next && view.cities.find(c => c.id === cityId);
    const waiting = city ? cityAtTurnEnd(view, city, pendingSpend(view, orders, errors)).detail?.options.find(o => sameItem(o.item, next)) : null;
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
  // A project run for the city's mission stops by itself (core `missions::auto::tend`); one picked for its yield runs on.
  const work = missionWork(view, cityId, orders);
  const keep = purchase ?? (producing?.kind === 'Project'
    ? growing ? 'Grow puts surplus Food into population growth.' : itemName(producing, faction) + (work && sameItem(work.next, producing) ? ` runs for “${work.name}” and stops by itself.` : ' runs until you switch.')
    : producing ? itemName(producing, faction) + (turns && turns > 0 ? ' should finish in ' + duration(turns) + ' at this pace.' : ' has no finish date yet.')
    : queue[0] ? itemName(queue[0], faction) + ' is next in your queue.'
    : 'There’s no active build. Choose one from the city’s build list.');
  // The list shows what the engine accepts. Advice also leaves sales, deals and other cities' queues their materials.
  const here = view.cities?.find(c => c.id === cityId);
  const advised = here && cityAdvised(view, here, pendingSpend(view, orders, errors)).detail?.options;
  const held = (item: ProductionItem) => !!advised?.find(o => sameItem(o.item, item))?.resource_blocker;
  const picks = options.flatMap(o => {
    if (!(o.turns > 0) || o.resource_blocker || o.no_room || sameItem(o.item, producing) || queue.some(item => sameItem(item, o.item))) return [];
    if (bought(o.item) || held(o.item)) return [];
    const tile = o.improvement;
    const after = !o.gain && o.item.kind === 'Building' && view.research.unlocks.find(u => sameItem(u.item, o.item))?.cities?.find(c => c.city === cityId && !c.blocker);
    const tileOnly = !!tile && !o.gain;
    const gain = o.gain?.total[key] ?? (tile ? nileYields(faction, tile.gain)[key] : after ? after.yields_after.total[key] - idle.total[key] : 0);
    if (gain <= 0) return [];
    const name = itemName(o.item, faction);
    const effect = tileOnly ? 'That tile gains ' + gain + ' ' + unit + '.' : 'With no build selected, the city would make ' + gain + ' more ' + unit + ' per turn.';
    return [{ gain, tileOnly, value: itemKey(o.item), turns: o.turns, text: (tile?.repair ? 'Repair the ' : 'Consider the ') + name + ' (' + duration(o.turns) + '). ' + effect }];
  });
  // For equally quick builds, compare city gains together and fallback tile gains separately.
  const pick = picks.reduce<typeof picks[number] | undefined>((best, p) =>
    !best || p.turns < best.turns || (p.turns === best.turns && p.tileOnly === best.tileOnly && p.gain > best.gain) ? p : best, undefined);
  return { tomb: false as const, why, keep, pick, warning: purchase ? null : warning };
}
