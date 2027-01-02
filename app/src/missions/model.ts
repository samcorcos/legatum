// A mission tree as data, for the missions page, the sidebar and the city panels: each mission's words
// joined to where it stands, with this turn's order laid over it. Pure. The rules are the engine's: what is locked,
// which cities fit and why not, and how far each deed is all come in the view.
import { isDeedBuild, isGreatWork, isNoGoldPlayer, itemName, sameItem } from '../data';
import { canGiftTo, dealsOn, giftRecipient, queuedGift } from '../deals';
import type { CityId, CityView, DeedProgress, MissionCity, MissionDemand, MissionStatus, MissionTarget, MissionView, MissionWonderOption, Order, OrderError, PlayerId, PlayerView, ProductionItem, ProductionOption, TeamId } from '../types';
import { acceptedOrders, heldOrder, missionRefusal, productionQueue, refusalLine } from '../orders';
import { HOLD_TURNS } from '../victoryHold';
import { isOccupied } from '../limitedWars';
import { isUnseated } from '../capitalMark';
import { withThe } from '../resources';
import { queuedWarTeams, relationWith } from '../diplomacy';
import { empireIfMet } from '../empires';
import { RESOURCE_INFO } from '../resources';
import { andList } from '../rivalWin';
import { upperFirst } from '../plural';
import { HIRE_DEED } from '../hire';
import { askWords, CHAPTERS, ROUTES, missionText, type MissionText, type MissionTreeText } from './catalog';

/** The first chapter whose missions score only while their city is held (the tree's `held`, for the map, which draws before the words load). */
export const HELD_FROM = 4;
/** How many missions an empire works on at once, each in its own city (core `MAX_UNDER_WAY`). */
export const MAX_UNDER_WAY = 2;
/** Missions open with this World Age, the Classical; until then their screens only say how to win (#3566). */
const OPENS_AT = 2;
export interface Slot { chapter: number; route: number }
export type PursueMission = Extract<Order, { type: 'PursueMission' }>;

/** A mission's mark wherever a point or a city wears one. */
export const MISSION_ICON = 'mark-mission';
/** The mark of a city a mission names. */
export const TARGET_ICON = 'ui-tally-city';
export const sameSlot = (a: Slot, b: Slot): boolean => a.chapter === b.chapter && a.route === b.route;

const deedOf = (view: Pick<PlayerView, 'me' | 'players'>, slot: Slot) => missionText(view.players.find((p) => p.id === view.me)?.faction, slot.chapter, slot.route)?.great_deed;
/** The mission under way that asks for the people's great deed. */
const deedMission = (view: Pick<PlayerView, 'missions' | 'me' | 'players'>) => {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return view.missions?.filter((m) => m.player === view.me && m.status === 'active')
    .map((m) => missionText(faction, m.chapter, m.route)).find((t) => t?.great_deed !== undefined);
};
/** What the great deed is for: the mission under way that asks for it, by name. */
export function forMission(view: Pick<PlayerView, 'missions' | 'me' | 'players'>): string {
  const name = deedMission(view)?.name;
  return `Counts toward your mission${name ? `: ${name}` : ''}`;
}
/** Whether the people's own act can be ordered at all: only while a mission under way asks for it, one begun this turn included when the view is `missionsLaid`. */
export const greatDeedOpen = (view: Pick<PlayerView, 'missions' | 'me' | 'players'>): boolean => !!deedMission(view);

/** The name of the great deed's mission while it is not under way, or null once it is, begun this turn included. */
export function deedLocked(view: PlayerView, orders: readonly Order[]): string | null {
  if (greatDeedOpen(missionsLaid(view, orders))) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return view.missions?.filter((m) => m.player === view.me).map((m) => missionText(faction, m.chapter, m.route)).find((t) => t?.great_deed !== undefined)?.name ?? null;
}

/** The World Age now, 1-based: the newest one any empire has entered. The view holds back every later one. */
export const worldAge = (view: Pick<PlayerView, 'world_age'>): number => view.world_age;
/** The tree is hidden until its first Age begins. */
export const missionsOpen = (view: Pick<PlayerView, 'world_age'>): boolean => worldAge(view) >= OPENS_AT;
/** Until then, how to win, from the game's own numbers (#3566). */
export const winRule = (view: Pick<PlayerView, 'standings' | 'team'>): string => `Get ${view.standings.find((s) => s.team === view.team)?.target ?? 10} VP and hold them for ${HOLD_TURNS} turns.`;
export const beforeMissions = (view: Pick<PlayerView, 'standings' | 'team'>): string => `${winRule(view)} Missions open in the Classical Age.`;
export const viewOf = (view: PlayerView, player: PlayerId, slot: Slot): MissionView | undefined =>
  view.missions?.find((m) => m.player === player && sameSlot(m, slot));

/** This turn's order for a mission, if one is given, refused or not: what Cancel takes back. */
export const missionOrder = (orders: readonly Order[], slot: Slot): PursueMission | undefined =>
  orders.find((o): o is PursueMission => o.type === 'PursueMission' && sameSlot(o, slot));

/** The same once the game has accepted it. A refused start, move or stop changes nothing (#5197), so everything laid over the view reads this. */
const acceptedMission = (orders: readonly Order[], slot: Slot): PursueMission | undefined => { const order = missionOrder(orders, slot); return missionRefusal(order) === undefined ? order : undefined; };

export type NodeState = MissionStatus | 'unknown';
export interface MissionNode extends Slot {
  text: MissionText;
  /** Where it stands with this turn's order laid over it: from the click, a mission begun is under way. `unknown`: another empire's that is not begun. */
  state: NodeState;
  view?: MissionView;
  /** This turn's order for it, which can still be taken back. */
  order?: PursueMission;
  /** This turn's order for it that the game refused, and why. The mission stands where the turn found it. */
  refused?: { order: PursueMission; why: string };
  /** Where the turn found it. */
  was: NodeState;
  /** 0 to 100, for a mission under way whose deeds you can see. */
  percent: number;
  done: number;
  /** Your treasury and the total a saving of Gold must bring it to, while the mission is under way. Never a rival's: it would show its treasury. */
  treasury?: { gold: number; goal: number };
  /** Each deed as it stands now. A Royal Tomb in lost hands can't be built again: its city must be retaken. */
  words: { mine: readonly string[]; rival: readonly string[] };
}

export const percentOf = (deeds: readonly DeedProgress[] | undefined): number => !deeds?.length ? 0
  : Math.floor(deeds.reduce((n, d) => n + (d.done ? 100 : Math.min(99, (Math.max(0, d.have) * 100) / Math.max(1, d.need))), 0) / deeds.length);

/** A mission of yours as this turn's order leaves it: under way in the city you chose, with what that city already has, or stopped. */
function laid(view: PlayerView, v: MissionView, order: PursueMission): MissionView {
  const at = v.cities?.find((c) => c.city === order.city);
  return order.city === null ? { ...v, status: 'available', city: undefined, city_name: undefined, deeds: undefined, next: undefined, targets: undefined, demand: undefined, travellers: undefined }
    : { ...v, status: 'active', city: order.city, city_name: view.cities.find((c) => c.id === order.city)?.name, since: view.turn, deeds: at?.deeds, next: at?.next, targets: order.target === undefined ? at?.targets : at?.targets?.filter((t) => t.city === order.target), travellers: undefined };
}

/** One answer for a view and its orders: what hangs on the laid view is remembered with it. A laid view answers for itself. */
const laidViews = new WeakMap<PlayerView, { orders: readonly Order[]; laid: PlayerView }>();
const standingViews = new WeakMap<PlayerView, PlayerView>();
/** The view as the turn began, under a `missionsLaid` one. */
export const standingView = (view: PlayerView): PlayerView => standingViews.get(view) ?? view;
const makesLandmark = (o: Order): boolean => o.type === 'SetProductionQueue' ? o.queue.some(isDeedBuild) : (o.type === 'SetProduction' || o.type === 'BuyItem') && !!o.item && isDeedBuild(o.item);

/**
 * The view with this turn's mission orders laid over it, and the one place they are: the missions, what the people's own act
 * can do, and what each city makes and may make. A reader of any of these starts here (or from `cityAfterMission`, for one
 * city), so a mission begun, moved or stopped this turn reads the same everywhere.
 */
export function missionsLaid(view: PlayerView, orders: readonly Order[]): PlayerView {
  const { missions } = standingView(view);
  if (!missions || !orders.some((o) => (o.type === 'PursueMission' && missionRefusal(o) === undefined) || makesLandmark(o))) return standingView(view);
  const known = laidViews.get(view);
  if (known?.orders === orders) return known.laid;
  view = standingView(view);
  const next: PlayerView = { ...view, missions: missions.map((m) => { const order = m.player === view.me ? acceptedMission(orders, m) : undefined; return order ? laid(view, m, order) : m; }) };
  const begun = view.deed_preview && acceptedMission(orders, view.deed_preview);
  if (begun && begun.city !== null) next.actions = { ...view.deed_preview!.actions, free_techs: view.actions?.free_techs };
  // The Royal Tomb's turns start over when its mission moves, and its work ends when the mission stops.
  const left = greatDeedOpen(view) && missions.some((m) => m.player === view.me && m.status === 'active' && acceptedMission(orders, m) && deedOf(view, m) !== undefined);
  if (left && next.actions?.tomb) {
    next.actions = { ...next.actions, tomb: { ...next.actions.tomb, working: false, turns: 0 } };
    next.faction_goal = null;
    next.tomb_sites = view.tomb_sites?.filter((t) => t.of !== view.me);
    next.players = view.players.map((p) => (p.id === view.me ? { ...p, tomb_work: false, tomb_turns: 0 } : p));
  }
  if (next.actions?.colonia && !greatDeedOpen(next)) next.actions = { ...next.actions, colonia: null };
  next.cities = view.cities.map((c) => layCity(view, next, c, orders));
  laidViews.set(view, { orders, laid: next });
  laidViews.set(next, { orders, laid: next });
  standingViews.set(next, view);
  return next;
}

/** Every site of the engine's forecasts as an option of its own. */
const siteOptions = (wonders: readonly MissionWonderOption[] = []): ProductionOption[] => wonders.flatMap(({ option, other_sites }) => {
  const { item } = option;
  return [option, ...(item.kind === 'Wonder' ? other_sites.map((wonder) => ({ ...option, item: { ...item, tile: wonder.tile }, wonder })) : [])];
});
/** Where this turn's orders leave the great deed's landmark: an empire has one, so no other city of yours can start it. */
export function landmarkOrdered(view: PlayerView, orders: readonly Order[]): { city: CityView; item: ProductionItem; bought: boolean } | null {
  for (const city of view.cities) {
    if (city.owner !== view.me || !city.detail) continue;
    const buy = orders.find((o) => o.type === 'BuyItem' && o.city === city.id && isDeedBuild(o.item));
    const item = buy?.type === 'BuyItem' ? buy.item : productionQueue(orders, city.id, city.detail.producing, city.detail.production_queue).find(isDeedBuild);
    if (item) return { city, item, bought: !!buy };
  }
  return null;
}
/** Said where the landmark can't start because another city of yours has it, as the engine says it. */
export const landmarkTaken = (view: PlayerView, at: NonNullable<ReturnType<typeof landmarkOrdered>>): string => {
  const name = itemName(at.item, view.players.find((p) => p.id === view.me)?.faction);
  return at.bought ? `You are buying the ${name} in ${at.city.name}` : `The ${name} is already being built in ${at.city.name}`;
};

/** The city as this turn's mission orders leave it: a mission begun offers its landmark at once, and one stopped takes it away.
 * The engine supplies what becomes legal. */
export function cityAfterMission(view: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  return layCity(view, missionsLaid(view, orders), city, orders);
}

function layCity(view: PlayerView, next: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  if (!city.detail || city.owner !== view.me || next === view) return city;
  return landmarkElsewhere(view, cityAfterDeed(view, next, cityAfterWonder(view, city, orders)), orders);
}

/** Without the landmark another city of yours has this turn. Its reason stands in the list, as for one begun earlier; the
 * Yam Relay Station, placed on a tile, says it in its own section (`yamRelayHint`). */
function landmarkElsewhere(view: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  const offered = city.detail!.options.find((o) => isDeedBuild(o.item)), at = offered && landmarkOrdered(view, orders);
  if (!at || at.city.id === city.id) return city;
  return { ...city, detail: { ...city.detail!, options: city.detail!.options.filter((o) => !isDeedBuild(o.item)),
    unavailable: offered.item.kind === 'Wonder' ? city.detail!.unavailable : [...city.detail!.unavailable ?? [], { item: offered.item, cost: offered.cost, reason: landmarkTaken(view, at), production_banked: offered.production_banked }] } };
}

/** A city whose mission no longer lets it make some of what it makes: it goes on with the next build, at that build's own forecast. */
function released(city: CityView, gone: (item: ProductionItem) => boolean): CityView {
  const d = city.detail!, queue = (d.production_queue ?? []).filter((x) => !gone(x)), old = d.producing;
  if (!old || !gone(old)) return queue.length === (d.production_queue?.length ?? 0) ? city : { ...city, detail: { ...d, production_queue: queue } };
  const first = queue[0] && d.options.find((o) => sameItem(o.item, queue[0]!)), next = first && !first.resource_blocker && !first.no_room ? first : undefined;
  const banked = [...(d.production_banked ?? []).filter((b) => !next || !sameItem(b.item, next.item)), ...(d.production_stored > 0 ? [{ item: old, progress: d.production_stored }] : [])];
  return { ...city, detail: { ...d, producing: next?.item ?? null, production_queue: next ? queue.slice(1) : queue, production_banked: banked, production_stall: null,
    production_stored: next?.production_stored ?? 0, production_cost: next?.cost ?? null, turns_to_complete: next && next.turns > 0 ? next.turns : null, buy_cost: next?.buy_cost ?? null,
    yields: next?.yields ?? d.idle_yields ?? d.yields } };
}

/** Any city of yours may build the great deed's landmark, not only the mission's own. */
function cityAfterDeed(view: PlayerView, next: PlayerView, city: CityView): CityView {
  const open = greatDeedOpen(next);
  if (!city.detail || open === greatDeedOpen(view)) return city;
  if (!open) { const c = released(city, isDeedBuild); return { ...c, detail: { ...c.detail!, options: c.detail!.options.filter((o) => !isDeedBuild(o.item)) } }; }
  const at = view.deed_preview?.builds?.find((b) => b.city === city.id);
  const { options, unavailable = [] } = city.detail;
  return { ...city, detail: { ...city.detail,
    options: [...options, ...siteOptions(at?.options)],
    unavailable: at ? [...unavailable.filter((u) => !isDeedBuild(u.item)), ...(at.unavailable ? [at.unavailable] : [])] : unavailable } };
}

/** A move also withdraws the old city's world wonders. */
function cityAfterWonder(view: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  if (!city.detail) return city;
  for (const order of orders) {
    if (order.type !== 'PursueMission' || missionRefusal(order) !== undefined) continue;
    const mission = viewOf(view, view.me, order);
    if (!mission || (order.city !== city.id && mission.city !== city.id)) continue;
    const faction = view.players.find((p) => p.id === view.me)?.faction;
    if (missionText(faction, order.chapter, order.route)?.wonder === undefined) continue;
    const host = order.city === city.id ? mission.cities?.find((c) => c.city === city.id) : undefined;
    const isWonder = (item: ProductionItem) => item.kind === 'Wonder' && isGreatWork(item.building), c = host ? city : released(city, isWonder);
    return { ...c, detail: { ...c.detail!, options: [...c.detail!.options.filter((o) => !isWonder(o.item)), ...siteOptions(host?.wonders)] } };
  }
  return city;
}

/** A deed as the catalog words it, with the mission's own city in place of "the city" and "here", so it can't be read as the one under attack. */
const inCity = (words: string, city: string): string => words.replace(/\b(the city|here)\b/g, (said) => (said === 'here' ? `in ${city}` : city));
/** How long its VP last: for good, or while its city is held. */
export const keepWords = (text: MissionText, city: string | null, mine: boolean): string =>
  (text.held ? `Scores only while ${mine ? 'you hold' : 'they hold'} ${city ?? 'the city'}.` : 'Kept for good once scored.');

export function missionNode(view: PlayerView, player: PlayerId, text: MissionText, orders: readonly Order[] = []): MissionNode {
  const found = viewOf(standingView(view), player, text), given = player === view.me ? missionOrder(orders, text) : undefined;
  const why = missionRefusal(given), order = why === undefined ? given : undefined;
  const v = found && order ? laid(view, found, order) : found;
  const d = player === view.me && v?.status === 'active' && text.treasury !== undefined ? v.deeds?.[text.treasury] : undefined, gold = view.economy.gold;
  const at = text.great_deed, tomb = at !== undefined && v?.status === 'active' && v.deeds?.[at]?.done === false ? view.royal_tombs?.find((t) => t.of === player) : undefined;
  const occupied = tomb?.holder === player && view.cities.some((c) => c.id === tomb.city && isOccupied(c));
  const lost = tomb && (occupied || tomb.holder !== player) ? tomb : undefined;
  const muster = v?.muster;
  const names = orList(v?.targets?.filter((t) => !t.done).map((t) => t.name) ?? []);
  const asks = v?.status === 'active' ? v.demand : undefined;
  const city = v?.status === 'active' ? cityOf(view, v) : null;
  // Under the peoples test the Celts hire a soldier where the rite was (core `hire`).
  const hires = at !== undefined && !!view.rule_experiments?.peoples_test && view.players.find((p) => p.id === player)?.faction === 'Celts';
  const say = (words: readonly string[]) => lost || muster || names || asks || city || hires ? words.map((said, i) => {
    if (hires && i === at) return HIRE_DEED;
    const w = (city ? inCity(said, city) : said).replace('the rival city', () => names || 'the rival city');
    if (asks && i === text.concession) return `Take a city from ${withThe(empireIfMet(view, asks.payer))}, then give it back in a Peace that pays ${words === text.deeds ? 'you' : 'them'} ${sumWords(asks)}`;
    if (names && i === text.take) return `${w}: ${names}`;
    if (lost && i === at) return occupied ? `Keep ${lost.name} in a Peace for its Royal Tomb` : `Retake ${lost.name} and its Royal Tomb`;
    if (muster && i === muster[0] && !v?.deeds?.[i]?.done) return `${w} (${muster[1]})`;
    return w;
  }) : words;
  return { chapter: text.chapter, route: text.route, text, words: { mine: say(text.deeds), rival: say(text.rival_deeds) }, state: v?.status ?? 'unknown', was: found?.status ?? 'unknown', view: v, order, ...(given && why !== undefined ? { refused: { order: given, why } } : {}),
    percent: percentOf(v?.deeds), done: v?.deeds?.filter((d) => d.done).length ?? 0,
    // `have` keeps the best, so once some is spent the total comes from what is saved now.
    treasury: d && !d.done ? { gold, goal: gold - (d.saved ?? d.have) + d.need } : undefined };
}

/** The tree's 16 missions: a row for each Age, two in each. */
export function missionRows(view: PlayerView, tree: MissionTreeText, player: PlayerId, orders: readonly Order[] = []): MissionNode[][] {
  return CHAPTERS.map((chapter) => ROUTES.map((route) => missionNode(view, player, tree.missions.find((m) => m.chapter === chapter && m.route === route)!, orders)));
}

/** The one mission the whole tree builds to: drawn alone, last and largest. It opens with its partner, not after it. */
export const isFinish = (slot: Slot): boolean => slot.chapter === CHAPTERS.at(-1) && slot.route === ROUTES.at(-1);
/** `won`: it scores. `open`: done once, then lost, so the way stays open but wears no gold. */
export type Way = 'won' | 'open' | 'shut';
/** What a mission does for the way down to the next Age. */
export const wayFrom = (node: MissionNode): Way => (node.was === 'scored' ? 'won' : node.was === 'lost' ? 'open' : 'shut');

/** Your own missions as the sidebar and the advisor need them. */
export interface MissionSummary {
  /** Under way, begun this turn included: one that waits for its world wonder first, then nearest to done. */
  active: MissionNode[];
  /** Can be begun now in some city of yours, and no order is given: the prompt. */
  ready: MissionNode[];
  scored: MissionNode[];
  /** The game refused this turn's order for it: it says why, and can be cancelled. One refused a move is under way as well. */
  refused: MissionNode[];
}
export const ownNodes = (view: PlayerView, orders: readonly Order[]): MissionNode[] => {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return (view.missions ?? []).filter((m) => m.player === view.me).flatMap((m) => {
    const text = missionText(faction, m.chapter, m.route);
    return text ? [missionNode(view, view.me, text, orders)] : [];
  });
};
/** Only the engine knows how much each team has given back. Never count queued gifts as progress. */
export function giftLeft(node: MissionNode): number {
  const deed = node.state === 'active' && node.text.gift !== undefined ? node.view?.deeds?.[node.text.gift] : undefined;
  return deed && !deed.done ? deed.need - deed.have : 0;
}

export const pursuingGift = (view: PlayerView, orders: readonly Order[]): boolean =>
  !view.finished && !!view.missions?.length && ownNodes(view, orders).some((node) => giftLeft(node) > 0);

export function missionSummary(view: PlayerView, orders: readonly Order[] = [], live = orders): MissionSummary {
  const nodes = ownNodes(view, orders), waits = (n: MissionNode) => Number(wonderToChoose(view, n, orders, live) === 'now');
  return {
    active: nodes.filter((n) => n.state === 'active').sort((a, b) => waits(b) - waits(a) || b.percent - a.percent || a.chapter - b.chapter || a.route - b.route),
    ready: nodes.filter((n) => (n.state === 'available' || n.state === 'lost') && !n.order && !n.refused && cityChoices(view, n, orders).some((c) => !c.blocker)),
    scored: nodes.filter((n) => n.state === 'scored'),
    refused: nodes.filter((n) => n.refused),
  };
}

export const readyLine = (n: number): string => (n === 1 ? '1 mission can begin' : `${n} missions can begin`);

export interface CityChoice extends MissionCity { name: string; population: number }

/** Your missions under way and their cities, as this turn's orders leave them. */
export const underWay = (view: PlayerView, orders: readonly Order[]): (Slot & { city: CityId })[] => [
  ...(view.missions ?? []).flatMap((m) => m.player === view.me && m.status === 'active' && m.city !== undefined && !acceptedMission(orders, m) ? [{ chapter: m.chapter, route: m.route, city: m.city }] : []),
  ...orders.flatMap((o) => o.type === 'PursueMission' && o.city !== null && missionRefusal(o) === undefined ? [{ chapter: o.chapter, route: o.route, city: o.city }] : []),
];

/** Your cities for a mission: the engine's list. Which other missions stand in the way is read from this turn's orders. */
export function cityChoices(view: PlayerView, node: Slot & Partial<MissionNode>, orders: readonly Order[] = []): CityChoice[] {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const others = underWay(view, orders).filter((m) => !sameSlot(m, node));
  // One capture never pays for two missions, and the names are the ones shown now (core `targets::stale`).
  const taken = (view.missions ?? []).flatMap((m) => {
    const order = m.player === view.me && !sameSlot(m, node) ? acceptedMission(orders, m) : undefined;
    return order && order.city !== null ? laid(view, m, order).targets ?? [] : [];
  });
  const clash = (c: MissionCity) => c.targets?.find((t) => taken.some((x) => x.city === t.city));
  const all = (node.view?.cities ?? []).flatMap((c): CityChoice[] => {
    const city = view.cities.find((x) => x.id === c.city);
    if (!city) return [];
    const busy = others.find((m) => m.city === c.city);
    const inTheWay = busy ? `Already has a mission: ${missionText(faction, busy.chapter, busy.route)?.name ?? 'another mission'}`
      : others.length >= MAX_UNDER_WAY ? HANDS_FULL
      : clash(c) ? `${clash(c)!.name} is named by a mission you begin this turn. Begin this one next turn` : undefined;
    return [{ ...c, name: city.name, population: city.population, blocker: c.deeds ? inTheWay ?? (node.refused?.order.city === c.city ? node.refused.why : undefined) : c.blocker }];
  });
  // A mission being moved: the city it is in heads the list, not among the ones that can't take it.
  const here = (c: CityChoice) => node.state === 'active' && c.city === node.view?.city;
  return [...all.filter(here), ...all.filter((c) => !here(c) && !c.blocker), ...all.filter((c) => !here(c) && c.blocker)];
}
const HANDS_FULL = `${MAX_UNDER_WAY} missions are under way: finish or stop one first`;
/** Why a mission that is open cannot begin now, or null when some city of yours can take it. */
export function cannotBegin(view: PlayerView, node: MissionNode, orders: readonly Order[] = []): string | null {
  const cities = cityChoices(view, node, orders);
  if (cities.some((c) => !c.blocker)) return null;
  // A city that fits but is busy with one of the two counts as well: making room is what helps, not another city.
  const full = underWay(view, orders).filter((m) => !sameSlot(m, node)).length >= MAX_UNDER_WAY;
  if (full && cities.some((c) => c.deeds)) return HANDS_FULL;
  return node.view?.blocker ?? cities.find((c) => c.deeds)?.blocker ?? 'No city of yours fits yet';
}
/** The missions under way that leave no room for another, or none when something else is in the way. */
export function inTheWay(view: PlayerView, node: MissionNode, orders: readonly Order[] = []): MissionNode[] {
  if (cannotBegin(view, node, orders) !== HANDS_FULL) return [];
  return ownNodes(view, orders).filter((n) => n.state === 'active' && !sameSlot(n, node));
}

/** The mission a city hosts, with this turn's orders laid over it, whoever owns it. */
export function missionAt(view: PlayerView, city: CityId, orders: readonly Order[] = []): MissionNode | null {
  const mine = ownNodes(view, orders).find((n) => n.state === 'active' && n.view?.city === city);
  if (mine) return mine;
  const m = view.missions?.find((x) => x.player !== view.me && x.status === 'active' && x.city === city);
  const text = m && missionText(view.players.find((p) => p.id === m.player)?.faction, m.chapter, m.route);
  return m && text ? missionNode(view, m.player, text) : null;
}
/** What a city of yours makes for its mission by itself, and the mission. */
export function missionWork(view: PlayerView, city: CityId, orders: readonly Order[] = []): { name: string; next: ProductionItem } | null {
  const node = missionAt(view, city, orders);
  return node?.view && node.view.player === view.me && node.view.next ? { name: node.text.name, next: node.view.next } : null;
}
/** A project the player picked by hand: it never finishes, so the city's mission waits until they change it. One a governor chose gives way when the turn ends. */
export function projectHolds(view: PlayerView, city: CityId, orders: readonly Order[], now: ProductionItem | null): boolean {
  if (now?.kind !== 'Project') return false;
  const d = view.cities.find((c) => c.id === city)?.detail;
  const ordered = orders.some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city);
  return ordered || !d?.governed;
}
/** What a city's work has to do with its mission: "For “Nine Ways”", or, after a build picked by hand, "Then back to “Nine Ways”". */
export function missionTag(view: PlayerView, city: CityId, orders: readonly Order[], now: ProductionItem | null): string | null {
  const work = missionWork(view, city, orders);
  if (!work) return null;
  if (!now) return `Next for “${work.name}”`;
  if (sameItem(now, work.next)) return `For “${work.name}”`;
  return projectHolds(view, city, orders, now) ? `Holds up “${work.name}” until you change it` : `Then back to “${work.name}”`;
}
/** What the mission's city makes once its present build is finished, ahead of its own queue (core `missions::fill`). Null when it is making it already, or runs a project that never finishes. */
export function missionThen(view: PlayerView, city: CityId, orders: readonly Order[], now: ProductionItem | null): { name: string; next: ProductionItem } | null {
  const work = missionWork(view, city, orders);
  return work && !(now && sameItem(now, work.next)) && !projectHolds(view, city, orders, now) ? work : null;
}
/** Said after a build picked by hand replaces a mission's work: the city goes back to it by itself, except from a project, which never ends. */
export function handPickNote(view: PlayerView, city: CityId, orders: readonly Order[], item: ProductionItem): string {
  const work = missionWork(view, city, orders);
  if (!work || sameItem(item, work.next)) return '';
  return item.kind === 'Project' ? ` “${work.name}” waits until you change the project.` : ` Then it goes back to “${work.name}”.`;
}
/** A landmark can be built anywhere the deed allows. A world wonder must be in the mission city. */
export function chosenMissionBuild(view: PlayerView, node: MissionNode, orders: readonly Order[]) {
  if (node.state !== 'active' || node.view?.player !== view.me) return null;
  const { great_deed, wonder } = node.text;
  if (great_deed !== undefined && !node.view.deeds?.[great_deed]?.done) return landmarkOrdered(view, orders);
  if (wonder === undefined || node.view.deeds?.[wonder]?.done) return null;
  const city = view.cities.find((c) => c.id === node.view?.city && c.owner === view.me);
  if (!city?.detail) return null;
  const item = productionQueue(orders, city.id, city.detail.producing, city.detail.production_queue)
    .find((x) => x.kind === 'Wonder' && isGreatWork(x.building));
  return item ? { city, item, bought: false } : null;
}

/** A mission of yours under way still waits for you to start its world wonder. `none`: the city can build none yet. */
export function wonderToChoose(view: PlayerView, node: MissionNode, orders: readonly Order[], live = orders): 'now' | 'none' | null {
  const at = node.text.wonder, city = view.cities.find((c) => c.id === node.view?.city), d = city?.detail;
  if (at === undefined || node.state !== 'active' || node.view?.player !== view.me || !d || node.view.deeds?.[at]?.done) return null;
  // A refused pick holds the wonder's place. A refused switch also leaves the previous wonder in production.
  if (chosenMissionBuild(view, node, orders) || (live !== orders && chosenMissionBuild(view, node, live))) return null;
  if (cityAfterMission(view, city!, orders).detail!.options.some((o) => o.item.kind === 'Wonder' && isGreatWork(o.item.building))) return 'now';
  return 'none';
}
/** The landmark a mission under way still waits for you to start, and a city that can: its own first. Null once it is in a queue or bought. */
export function deedToStart(view: PlayerView, node: MissionNode, orders: readonly Order[]): { city: CityView; item: ProductionItem } | null {
  const at = node.text.great_deed;
  if (at === undefined || node.state !== 'active' || node.view?.player !== view.me || node.view.deeds?.[at]?.done) return null;
  if (landmarkOrdered(view, orders)) return null;
  const mine = missionsLaid(view, orders).cities.filter((c) => c.owner === view.me && c.detail).sort((a, b) => Number(b.id === node.view!.city) - Number(a.id === node.view!.city));
  for (const city of mine) {
    const option = city.detail!.options.find((o) => isDeedBuild(o.item));
    if (option) return { city, item: option.item };
  }
  return null;
}
/** Where a city's world wonders are listed: the panel's section. */
export const WONDER_LIST: readonly string[] = ['.city-panel .cp-great-works'];
/** A landmark's own row there, when the city can start it. */
export const LANDMARK_BUILD = '.city-panel [data-landmark] button.prod';
/** Whether this city's mission waits, now, for you to start its world wonder. */
export const wonderWaits = (view: PlayerView, city: CityId, orders: readonly Order[]): boolean => ownNodes(view, orders).some((n) => n.view?.city === city && wonderToChoose(view, n, orders) === 'now');
/** Whether your mission under way in this city asks for a world wonder still to build. */
export const wonderAskedIn = (view: PlayerView, city: CityId, orders: readonly Order[] = []): boolean => ownNodes(view, orders).some((n) => n.state === 'active' && n.view?.city === city && n.text.wonder !== undefined && !n.view.deeds?.[n.text.wonder]?.done);
/** The saving of Gold a mission under way asks for, until it is reached. */
export function savingFor(view: PlayerView, orders: readonly Order[] = []): { name: string; gold: number; goal: number } | null {
  const n = ownNodes(view, orders).find((x) => x.treasury);
  return n ? { name: n.text.name, ...n.treasury! } : null;
}
/** The one line beside anything that costs Gold, while a mission saves it. */
export function savingWarning(view: PlayerView, orders: readonly Order[] = []): string | null {
  const s = savingFor(view, orders);
  return s && `Saving for “${s.name}”: ${s.gold.toLocaleString('en-US')} of ${s.goal.toLocaleString('en-US')} Gold. Spending slows it.`;
}
/** The missions that score only while this city is held. */
export function missionsHeldBy(view: PlayerView, city: CityId): { text: MissionText; player: PlayerId }[] {
  return (view.missions ?? []).flatMap((m) => {
    const text = m.status === 'scored' && m.city === city ? missionText(view.players.find((p) => p.id === m.player)?.faction, m.chapter, m.route) : null;
    return text?.held ? [{ text, player: m.player }] : [];
  });
}

/** The seal a mission's city wears on the map: dashed while the mission is under way, whole while it scores for holding the city. */
export function missionSeal(view: Pick<PlayerView, 'missions'>, city: CityId): { of: PlayerId; dashed: boolean } | null {
  const here = view.missions?.filter((m) => m.city === city) ?? [];
  const m = here.find((x) => x.status === 'active') ?? here.find((x) => x.status === 'scored' && x.chapter >= HELD_FROM);
  return m ? { of: m.player, dashed: m.status === 'active' } : null;
}

/** The seal a city wears when a mission names it: yours to take, or yours to keep from a rival. */
export function targetSeal(view: Pick<PlayerView, 'missions' | 'me' | 'team' | 'players'>, city: CityId): { of: PlayerId } | null {
  const team = (p: PlayerId) => view.players.find((x) => x.id === p)?.team;
  const named = view.missions?.filter((m) => m.status === 'active' && m.targets?.some((t) => t.city === city && !t.done)) ?? [];
  const m = named.find((x) => x.player === view.me) ?? named.find((x) => team(x.player) === view.team)
    ?? named.find((x) => x.targets!.some((t) => t.city === city && team(t.owner) === view.team));
  return m ? { of: m.player } : null;
}

/** Whether Gold for `team` counts for a subsidy (core `fights_for_us`): it is at War with a rival, and you with neither. `wars`: those you join this turn. */
export function subsidyCounts(view: Pick<PlayerView, 'diplomacy' | 'players' | 'team'>, team: TeamId, wars: ReadonlySet<TeamId> = new Set()): boolean {
  const war = (a: TeamId, b: TeamId) => view.diplomacy.relations.some((r) => r.state === 'War' && ((r.a === a && r.b === b) || (r.a === b && r.b === a)));
  const mine = (t: TeamId) => t === view.team || wars.has(t) || war(view.team, t);
  return !mine(team) && view.players.some((p) => p.alive && p.team !== team && !mine(p.team) && war(team, p.team));
}

const fmtCount = (x: number) => x.toLocaleString('en-US');

/** "3/4", with what stands there this turn for a deed that counts turns. */
export function deedCount(d: DeedProgress): string | null {
  const now = d.now && !d.done ? `${fmtCount(d.now[0])}/${fmtCount(d.now[1])} there now` : null;
  const [have, need] = d.total ?? [d.have, d.need], count = need > 1 ? `${fmtCount(Math.min(have, need))}/${fmtCount(need)}` : null;
  return [count, now].filter(Boolean).join(' · ') || null;
}

/** How far one unfinished deed is, matching the mission card: treasury total, city population, or count/turns. */
export function deedProgressText(
  d: DeedProgress,
  opts: { saving?: boolean; treasury?: { gold: number; goal: number }; grow?: boolean } = {},
): string | null {
  if (d.done) return null;
  if (opts.saving && opts.treasury) return `${fmtCount(opts.treasury.gold)} of ${fmtCount(opts.treasury.goal)} Gold`;
  if (opts.saving) return `${fmtCount(d.have)} of ${fmtCount(d.need)} Gold saved`;
  if (opts.grow && d.total) return `${fmtCount(d.total[0])} of ${fmtCount(d.total[1])} population`;
  return deedCount(d);
}

export interface MissionGiftTarget {
  to: PlayerId;
  queued: boolean;
  promised: number;
  arrives: number;
}

export interface MissionGiftOptions {
  rule: string;
  targets: MissionGiftTarget[];
  reason: string | null;
}

/** Who can receive Gold for a gift or subsidy mission, the rule, and why nobody can when `targets` is empty. */
export function missionGiftOptions(
  view: PlayerView,
  node: MissionNode,
  orders: readonly Order[],
  errors?: readonly OrderError[],
): MissionGiftOptions {
  const met = new Set(view.players.filter((p) => p.alive && p.team !== view.team &&
    (view.diplomacy.met === undefined || view.diplomacy.met.includes(p.team))).map((p) => p.team));
  // A surprise war also brings in defenders. Keep direct declarations even when they take effect later.
  const live = acceptedOrders(orders, errors), wars = new Set(queuedWarTeams(view, live));
  for (const order of live) if (order.type === 'DeclareWar') wars.add(order.against);
  const subsidy = !!node.text.subsidy;
  const targets = [...met].flatMap((team) => {
    const to = giftRecipient(view, team);
    if (to === null || !canGiftTo(view, team) || wars.has(team) || (subsidy && !subsidyCounts(view, team, wars))) return [];
    // A refused gift keeps its place and its Cancel, but gives nothing.
    return [{ to, queued: !!heldOrder(orders, errors, (o) => o.type === 'GiveGold' && o.to === to), ...queuedGift(view, to, live) }];
  });
  const reason = targets.length ? null
    : isNoGoldPlayer(view) ? 'Your empire doesn’t use Gold.'
    : !dealsOn(view) ? 'Gifts to other teams are off in this game.'
    : !met.size ? 'Meet another team first.'
    : ![...met].some((team) => giftRecipient(view, team) !== null) ? 'No other team you’ve met uses Gold.'
    : subsidy ? 'No empire you can give Gold to is at War while you are at Peace with both sides.'
    : 'You can’t give Gold to teams at War with you or joining a War against you.';
  const rule = `${subsidy ? 'Only an empire at War counts, while you are at Peace with both sides.' : 'Allies count.'} Teammates and deals don’t. Each team’s gifts back to yours count against what you give them.`;
  return { rule, targets, reason };
}

/** That the targets are set already and when one can be taken, so the player never looks for a way to choose one and never
 * takes one too early: the turn a mission begins, a capture doesn't count (#5028). Null once one is taken. */
export function targetRule(node: MissionNode): string | null {
  const targets = node.view?.targets ?? [];
  if (node.text.take === undefined || !targets.length || targets.some((t) => t.done || t.taken !== undefined)) return null;
  const take = targets.length === 1 ? 'take it' : 'take any one of them';
  return `${targets.length === 1 ? 'Your target is' : 'Your targets are'} set. ${node.order ? `From next turn, ${take}` : upperFirst(take)}.`;
}

/** What a named city still needs, in a few words. */
export function targetWords(t: MissionTarget, terms: MissionText['terms'], turn: number): string {
  if (t.done) return 'Done';
  if (t.taken === undefined) return t.own ? 'Your city. Drive their army out' : t.ringed ? 'Surrounded. Now take it' : t.stand_in ? 'To take. The nearest, as none fits better' : 'To take';
  switch (terms?.kind) {
    // The turn it falls counts as the first.
    case 'hold': return `Held for ${turn - t.taken} of ${terms.turns} turns`;
    case 'keep': return 'Taken. Keep it in the Peace';
    case 'return': return 'Taken. Give it back in a Peace';
    case 'triumph': return 'Taken. Make Peace, then bring the unit home';
    default: return 'Taken';
  }
}

/** What a mission asks a rival to pay, on its card: "100 Gold, or 5 Gold a turn", "5 Gold a turn for 30 turns". */
export const sumWords = (d: MissionDemand): string => `${askWords(d)}${d.gold || d.resource ? '' : ' for 30 turns'}`;

/** What is left to do for a payment, in one or two sentences. */
export function demandWords(view: PlayerView, d: MissionDemand): string {
  const payer = withThe(empireIfMet(view, d.payer)), city = (id: CityId) => view.cities.find((c) => c.id === id)?.name ?? 'a city';
  if (d.done) return 'Paid';
  if (d.taken?.length) {
    const held = `You hold ${andList(d.taken.map(city))}`;
    return d.fought ? `${held}. Now make a Peace that gives ${d.taken.length > 1 ? 'one or more of them' : 'it'} back for ${sumWords(d)}`
      : `${held}. Your army must also fight ${payer} in this War`;
  }
  if (d.claimed?.length) return `You hold ${andList(d.claimed.map(city))}, which a mission you began earlier waits to give back. ${d.city === undefined ? `No known way to another city of ${payer} now` : `Take another city of ${payer} for this one`}`;
  if (d.city === undefined) return `No known way to a city of ${payer} now`;
  return `The nearest city is ${city(d.city)}. ${wayWords(view, { city: d.city, name: '', owner: d.payer, way: d.way })}`;
}

/** What the player should know of the payment before the peace table: why this resource, or what an imposed Peace can take. */
export function demandNotes(view: PlayerView, d: MissionDemand): string[] {
  if (d.done) return [];
  const both = d.claimed?.length && d.taken?.length
    ? [`A Peace that also gives back ${andList(d.claimed.map((id) => view.cities.find((c) => c.id === id)?.name ?? 'a city'))} counts for the mission you began earlier, not for this one.`] : [];
  if (d.resource) {
    const name = RESOURCE_INFO[d.resource.resource].name;
    return [...both, ...(d.lacks ? [`You lack ${d.lacks} ${name} for one use. Their known deposits bring ${d.output ?? 0} a turn.`] : []),
      `The first turn’s ${name} must arrive in full. ${name} paid all at once does not count.`];
  }
  if (!d.gold) return [...both, 'The mission is done when the Peace is made. Gold paid all at once does not count.'];
  const gold = view.players.find((p) => p.id === d.payer)?.gold ?? 0;
  return [...both, `Their treasury holds ${gold} Gold, but some may be promised to others. A Peace they sign can take all that is free. One you impose takes at most half of it, so ${2 * d.gold} must be free. Gold a turn needs nothing in their treasury.`];
}

/** For the peace table: the terms that finish a mission of yours that asks this team for a payment, once your army did its part. */
export function peaceTerms(view: PlayerView, team: number): string | null {
  const m = view.missions?.find((x) => x.player === view.me && x.status === 'active' && x.demand?.fought && !x.demand.done && x.demand.taken?.length
    && view.players.find((p) => p.id === x.demand!.payer)?.team === team);
  if (!m) return null;
  const d = m.demand!, names = (ids: readonly CityId[]) => ids.map((id) => view.cities.find((c) => c.id === id)?.name ?? 'a city');
  const me = view.players.find((p) => p.id === view.me)!, title = missionText(me.faction, m.chapter, m.route)?.name;
  return `Mission “${title}”: give back ${orList(names(d.taken!))} for ${sumWords(d)}${d.claimed?.length ? `, but not ${orList(names(d.claimed))}: that would count for an older mission` : ''}.`;
}

/** How your army gets to a named city, and what War with its owner waits for. */
export function wayWords(view: PlayerView, t: MissionTarget): string {
  if (t.done || t.taken !== undefined) return '';
  if (!t.way) return 'No known way there now';
  const { water, through = [] } = t.way, team = view.players.find((p) => p.id === t.owner)?.team;
  const relation = team === undefined ? undefined : relationWith(view, team);
  const truce = relation && relation.state !== 'War' && relation.guarantee_until > view.turn ? `. Truce through turn ${relation.guarantee_until - 1}` : '';
  const over = through.map((p) => `${withThe(empireIfMet(view, p))}’s`);
  return `${water ? 'Across water' : 'By land'}${over.length ? `, through ${andList(over)} land` : ''}${truce}`;
}

/** The cities a mission not begun yet would name now. They follow the game until it begins. */
export const previewTargets = (node: MissionNode): MissionTarget[] => node.view?.cities?.find((c) => c.targets?.length)?.targets ?? [];

/** An empire by its people's name. */
export const empireOf = (view: Pick<PlayerView, 'players'>, p: PlayerId): string => view.players.find((x) => x.id === p)?.faction ?? 'a rival';

/** "Kiev, Oslo or Bern". */
export const orList = (names: readonly string[]): string => names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names[names.length - 1]}`;

/** What beginning now would ask for, whichever city hosts it: "Target: Sardis (Egypt) or Thebes (Egypt)." */
export const nameTargets = (view: PlayerView, targets: readonly MissionTarget[]): string =>
  `Target: ${orList(targets.map((t) => `${t.name} (${empireOf(view, t.owner)})`))}.`;

/** The same for a payment: "It will ask Rome for 100 Gold in a Peace." */
export const nameDemand = (view: PlayerView, d: MissionDemand): string => `It will ask ${withThe(empireIfMet(view, d.payer))} for ${sumWords(d)} in a Peace.`;

/** Missions that name a city: whose, and which. For the city's own panel. */
export function namedBy(view: PlayerView, city: CityId): { player: PlayerId; text: MissionText }[] {
  return (view.missions ?? []).filter((m) => m.status === 'active' && m.targets?.some((t) => t.city === city && !t.done)).flatMap((m) => {
    const text = missionText(view.players.find((p) => p.id === m.player)?.faction, m.chapter, m.route);
    return text ? [{ player: m.player, text }] : [];
  });
}

/** A city panel's lines: the mission it hosts, and each one that scores while it is held. `slot` is yours to open. */
export function cityMissionLines(view: PlayerView, city: CityId, orders: readonly Order[] = []): { text: string; slot: Slot | null }[] {
  const at = missionAt(view, city, orders), deeds = at?.view?.deeds;
  const watching = isUnseated(view);
  const host = watching && at?.view ? `Mission of ${withThe(empireOf(view, at.view.player))}`
    : at?.view?.player === view.me ? 'Mission' : 'A rival mission';
  return [
    ...namedBy(missionsLaid(view, orders), city).map((m) => ({ text: m.player === view.me ? `Target of your mission: ${m.text.name}` : `Target of a mission of ${withThe(empireOf(view, m.player))}: ${m.text.name}`, slot: m.player === view.me ? { chapter: m.text.chapter, route: m.text.route } : null })),
    ...(at ? [{ text: `${host}: ${at.text.name}${deeds?.length ? `, ${at.done} of ${deeds.length} done` : ''}`, slot: at.view?.player === view.me ? { chapter: at.chapter, route: at.route } : null }] : []),
    ...missionsHeldBy(view, city).map((m) => ({
      text: watching ? `Mission of ${withThe(empireOf(view, m.player))}: ${m.text.name}, ${m.text.vp} VP for holding this city`
        : `${m.text.name}: ${m.text.vp} VP while ${m.player === view.me ? 'you hold' : 'its empire holds'} this city`,
      slot: m.player === view.me ? { chapter: m.text.chapter, route: m.text.route } : null,
    })),
  ];
}

/** Everything it asks for is there: only the turn it scores is left to wait for. */
export const allDone = (deeds: readonly DeedProgress[] | undefined): boolean => !!deeds?.length && deeds.every((d) => d.done);
/** What the game refused and why, in full: the card and the sidebar say it beside Cancel. `it`: the mission's name, where nothing beside the line gives it. */
export function refusedLine(view: PlayerView, node: MissionNode, it?: string): string | null {
  if (!node.refused) return null;
  const { order, why } = node.refused, city = view.cities.find((c) => c.id === order.city)?.name ?? 'that city';
  return `${order.city === null ? `Can’t stop ${it ?? 'it'}` : node.was === 'active' ? `Can’t move ${it ?? 'it'} to ${city}` : `Can’t begin ${it ? `${it} ` : ''}in ${city}`}. ${refusalLine(upperFirst(why))}`;
}
/** That line for the notice over the map, which stands alone; null while the order is accepted or gone. */
export function refusedNotice(view: PlayerView, orders: readonly Order[], slot: Slot): string | null {
  const node = ownNodes(view, orders).find((n) => sameSlot(n, slot));
  return node ? refusedLine(view, node, `“${node.text.name}”`) : null;
}
/** Where a mission stands, in a few words, for its node and its rows. */
export function stateWords(node: MissionNode, mine: boolean): string {
  if (node.order?.city === null) return 'Stopped';
  if (node.refused && node.state !== 'active') return node.refused.order.city === null ? 'Can’t stop' : 'Can’t begin';
  switch (node.state) {
    case 'active': return node.view?.deeds?.length ? `${node.done} of ${node.view.deeds.length} done` : 'Under way';
    case 'scored': return 'Done';
    case 'lost': return 'Lost';
    case 'available': return 'Can begin';
    case 'locked': return 'Locked';
    case 'unknown': return mine ? '' : 'Not begun';
  }
}
/** The same for the tree and the card, which must agree: one of yours that is open but cannot begin says why, and one that waits for its world wonder says so. */
export function standWords(view: PlayerView, node: MissionNode, mine: boolean, orders: readonly Order[] = [], live = orders): string {
  if (mine && wonderToChoose(view, node, orders, live) === 'now') return 'Start the wonder';
  const why = mine && !node.order && !node.refused && (node.state === 'available' || node.state === 'lost') ? cannotBegin(view, node, orders) : null;
  if (!why) return stateWords(node, mine);
  const short = why === HANDS_FULL ? `${MAX_UNDER_WAY} missions already under way` : node.view?.blocker ? node.text.concession !== undefined ? 'Nobody to ask yet' : 'No city to take yet' : 'No city fits yet';
  return node.state === 'lost' ? `Lost · ${short}` : short;
}
/** Yours to act on now: under way, refused this turn, or some city of yours can begin it. The tree lights these and nothing else. */
export const isYourMove = (view: PlayerView, node: MissionNode, orders: readonly Order[] = []): boolean => node.state === 'active' || !!node.refused
  || (node.order?.city !== null && (node.state === 'available' || node.state === 'lost') && !cannotBegin(view, node, orders));
/** What is left of a mission under way: "Build a Bank, and 1 more". */
export function deedsLeft(node: MissionNode, mine: boolean): string | null {
  const words = mine ? node.words.mine : node.words.rival, left = words.filter((_, i) => node.view?.deeds?.[i] && !node.view.deeds[i]!.done);
  return left.length ? `${left[0]}${left.length > 1 ? `, and ${left.length - 1} more` : ''}` : null;
}
export const cityOf = (view: PlayerView, m: MissionView | undefined): string | null =>
  (m?.city !== undefined ? view.cities.find((c) => c.id === m.city)?.name : undefined) ?? m?.city_name ?? null;

/** Whose trees this seat can open: yours, then every empire you have met. */
export function treeOwners(view: PlayerView, unmet: (team: number) => boolean): PlayerId[] {
  return view.players.filter((p) => p.id === view.me || (p.alive && !unmet(p.team))).sort((a, b) => Number(b.id === view.me) - Number(a.id === view.me) || a.id - b.id).map((p) => p.id);
}
