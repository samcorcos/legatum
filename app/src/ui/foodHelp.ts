// How a city that loses yields to corruption can get more Food (#4755). The advisor's card, its written answer and the
// growth tooltip all take the choice from here.
import { buildingFamily, itemName, sameItem } from '../data';
import { missionAt } from '../missions/model';
import { acceptedOrders, effectiveProduction, effectiveResearchQueue, onTheWay, productionQueue } from '../orders';
import { withArticle } from '../resources';
import type { CityView, CityYields, Order, OrderError, PlayerView, ProductionItem, ProductionOption } from '../types';
import { liveResourceBlocker, pendingSpend } from './productionPurchases';

export type FoodHelp =
  /** A building that adds Food was bought this turn, is being built, or waits in the queue. */
  | { status: 'bought' | 'building' | 'queued'; option: ProductionOption }
  /** It runs the Food project. A build would interrupt that, so none is named. */
  | { status: 'running' }
  /** Build this, or choose the Food project. */
  | { status: 'build' | 'project'; option: ProductionOption }
  | { status: 'nothing' };
/** What would help later, when there is nothing to choose now. */
export type FoodLater = 'research' | 'researching' | 'road' | null;

const isFoodProject = (item: ProductionItem | null | undefined) => item?.kind === 'Project' && item.project === 'Food';
const projectFood = (y: CityYields) => y.sources.filter((s) => s.label.startsWith('Food project')).reduce((n, s) => n + s.yields.food, 0);

/**
 * Null in a city that loses nothing to corruption. `food`: its Food with this turn's orders. An improvement is never named,
 * since its gain here isn't known.
 */
export function foodHelp(v: PlayerView, city: CityView, orders: readonly Order[], errors: readonly OrderError[], food: number): (FoodHelp & { later: FoodLater }) | null {
  const d = city.detail;
  if (!d?.corruption) return null;
  const given = acceptedOrders(orders, errors), queue = productionQueue(given, city.id, d.producing, d.production_queue);
  const office = d.buildings.some((b) => buildingFamily(b) === 'Market') || v.research.known.includes('Currency');
  const later = d.corruption.lost.food > 1 && !office ? effectiveResearchQueue(given, v.research).includes('Currency') ? 'researching' : 'research'
    : d.corruption.shares_food ? null : 'road';
  // The Food a building adds by itself: what it adds through a running Food project goes when the build interrupts it.
  const added = (o: ProductionOption) => o.gain ? o.gain.total.food - projectFood(o.gain.after) + projectFood(d.yields) : 0;
  const helps = d.options.filter((o) => o.item.kind === 'Building' && added(o) > 0).sort((a, b) => added(b) - added(a));
  // A project never finishes, so nothing behind one is on its way.
  const project = queue.findIndex((q) => q.kind === 'Project'), coming = project < 0 ? queue : queue.slice(0, project);
  const bought = helps.find((o) => onTheWay(given, city.id, [], o.item));
  if (bought) return { status: 'bought', option: bought, later };
  if (isFoodProject(queue[0])) return { status: 'running', later };
  const queued = coming.flatMap((q) => helps.filter((o) => sameItem(o.item, q)))[0];
  if (queued) return { status: sameItem(queued.item, effectiveProduction(given, city.id, d.producing)) ? 'building' : 'queued', option: queued, later };
  const pending = pendingSpend(v, orders, errors);
  const build = helps.find((o) => !o.no_room && !liveResourceBlocker(v, city, o, pending));
  if (build) return { status: 'build', option: build, later };
  // A mission here would wait behind a project.
  const run = !missionAt(v, city.id, given) && d.options.find((o) => isFoodProject(o.item) && o.yields.total.food > food);
  return run ? { status: 'project', option: run, later } : { status: 'nothing', later };
}

const nameOf = (o: ProductionOption) => itemName(o.item, 'India');
/** The choice in one short sentence. `city`: its name, where the words around it don't already say it. */
function foodHelpText(help: FoodHelp, city?: string): string {
  switch (help.status) {
    case 'bought': return `The ${nameOf(help.option)} you bought will add Food.`;
    case 'building': return `The ${nameOf(help.option)} ${city ?? 'it'} is building will add Food.`;
    case 'queued': return `The ${nameOf(help.option)} in the queue will add Food.`;
    case 'running': return `${city ?? 'It'} is already running the Food project.`;
    case 'build': return `Build ${withArticle(nameOf(help.option))} to add Food.`;
    case 'project': return `Choose the ${nameOf(help.option)} to add Food.`;
    case 'nothing': return `No building ${city ?? 'it'} can make now adds Food.`;
  }
}
const LATER: Record<NonNullable<FoodLater>, string> = {
  research: 'Research Currency for a Revenue Office, which halves the corruption rate here.',
  researching: 'Currency will unlock the Revenue Office, which halves the corruption rate here.',
  road: 'If a road links it to your other cities, they can share Food with it.',
};
const SHORT_LATER: Record<NonNullable<FoodLater>, string> = {
  research: 'Research Currency to unlock the Revenue Office.',
  researching: 'Currency will unlock the Revenue Office.',
  road: 'A road to your other cities lets them share Food.',
};
/** For the card and the written answer, which have room for the reason: the choice, then what would help later. */
export const foodHelpFull = (help: FoodHelp & { later: FoodLater }, city?: string): string =>
  foodHelpText(help, city) + (help.later && (help.status === 'nothing' || help.status === 'running') ? ` ${LATER[help.later]}` : '');
/** The growth tooltip's one sentence: it has room for a single one. */
export const foodHelpShort = (help: FoodHelp & { later: FoodLater }): string =>
  help.status === 'nothing' && help.later ? SHORT_LATER[help.later] : foodHelpText(help);
/** A building that adds Food is on its way: there is nothing more to choose. */
export const foodComing = (help: FoodHelp): boolean => help.status === 'bought' || help.status === 'building' || help.status === 'queued';
