// Provinces (core `provinces`): which cities you run by hand, what each province's governor puts first, and the
// orders that change either. The view is the whole truth: a client never picks for a governor. No JSX.
import { itemName, sameItem } from './data';
import { empireNameOf, knownPlayers } from './empires';
import { isOccupied } from './limitedWars';
import { missionRefusal, productionQueue, setProductionQueue } from './orders';
import { possessiveName } from './plural';
import { withThe } from './resources';
import type { CityId, CityView, Faction, Hex, Order, PlayerView, ProductionItem, Province, ProvinceFocus, ProvinceJoins } from './types';
import { loadedWasmModule } from './wasmClient';

/** What the governor picks is built this much faster, in percent (core `GOVERNOR_BOOST_PERCENT`). */
export const GOVERNOR_BOOST_PERCENT = 10;
/** The most cities you run yourself (core `HAND_RUN_CITIES`). */
const HAND_RUN_CITIES = 5;
export const PROVINCE_FOCUSES: readonly ProvinceFocus[] = ['Balanced', 'Food', 'Industry', 'Gold', 'Science'];
/** What a people's governors can put first: the Inca use no Gold, and Egypt builds with surplus Food instead of Production. */
export const provinceFocuses = (faction: Faction | undefined): readonly ProvinceFocus[] =>
  PROVINCE_FOCUSES.filter((f) => !(faction === 'Inca' && f === 'Gold') && !(faction === 'Egypt' && f === 'Industry'));
/** The rule behind the choices, once for them all. */
export const FOCUS_RULE = 'The governor puts this first, but still builds the rest.';

export const provinceOf = (view: Pick<PlayerView, 'provinces'>, city: CityId): Province | undefined =>
  view.provinces?.provinces.find((p) => p.cities.includes(city));

/** A governor or a colony picks this city's builds, so an empty one never asks you for a choice. */
export const runsItself = (view: Pick<PlayerView, 'me'>, city: Pick<CityView, 'owner' | 'detail'>): boolean =>
  city.owner === view.me && (!!city.detail?.colony || city.detail?.province !== undefined);

/** Food the city's people eat a turn. An occupied city and a city in resistance neither eat nor grow (core `rules::cities`). */
export const foodEaten = (city: Pick<CityView, 'population' | 'detail' | 'occupied_from'>): number =>
  isOccupied(city) || (city.detail?.resistance ?? 0) > 0 ? 0 : 2 * city.population;

/** The province's focus once this turn's orders apply. */
export const effectiveFocus = (p: Province, orders: readonly Order[]): ProvinceFocus =>
  orders.findLast((o): o is Extract<Order, { type: 'SetProvinceFocus' }> => o.type === 'SetProvinceFocus' && o.province === p.id)?.focus ?? p.focus;

/** Taking a province's only city ends the province, and the city leaves its governor, so an order about either goes first. */
export function beforeRunByHand(orders: readonly Order[], order: Order): Order[] {
  const at = orders.findIndex((o) => o.type === 'RunByHand');
  return at < 0 ? [...orders, order] : [...orders.slice(0, at), order, ...orders.slice(at)];
}

export function withProvinceFocus(orders: readonly Order[], p: Province, focus: ProvinceFocus): Order[] {
  const rest = orders.filter((o) => !(o.type === 'SetProvinceFocus' && o.province === p.id));
  return focus === p.focus ? rest : beforeRunByHand(rest, { type: 'SetProvinceFocus', province: p.id, focus });
}

/** This turn's order moves this city between your hands and a governor's. */
export const movesThisTurn = (orders: readonly Order[], type: 'JoinProvince' | 'RunByHand', city: CityId): boolean =>
  orders.some((o) => o.type === type && o.city === city);
export const withoutMove = (orders: readonly Order[], type: 'JoinProvince' | 'RunByHand', city: CityId): Order[] =>
  orders.filter((o) => !(o.type === type && o.city === city));

/** You may give this city to a province: from your Industrial era, one of those you run. */
export const mayJoinProvince = (view: Pick<PlayerView, 'provinces'>, city: CityId): boolean =>
  !!view.provinces?.free_choice && view.provinces.hand_run.includes(city);

/** You may run this province city yourself: a place is free, or a city you give away this turn frees one, and before your Industrial era the city borders one you run. */
export function mayRunByHand(view: Pick<PlayerView, 'provinces'>, orders: readonly Order[], city: CityId): boolean {
  const own = view.provinces;
  if (!own || !(own.free_choice || own.replacements.includes(city))) return false;
  const taken = orders.filter((o) => o.type === 'RunByHand' && o.city !== null).length, given = orders.filter((o) => o.type === 'JoinProvince').length;
  return own.hand_run.length + taken - given < HAND_RUN_CITIES;
}

/**
 * The orders once you keep a city you were giving to a province. If its place went to another city this turn, that
 * order goes too: the engine takes these orders in turn and would refuse it (core `provinces::check_order`).
 */
export function withoutJoin(view: Pick<PlayerView, 'provinces'>, orders: readonly Order[], city: CityId): Order[] {
  let run = view.provinces?.hand_run.length ?? 0;
  return withoutMove(orders, 'JoinProvince', city).filter((o) => {
    if (o.type === 'JoinProvince') run -= 1;
    if (o.type !== 'RunByHand' || o.city === null) return true;
    if (run >= HAND_RUN_CITIES) return false;
    run += 1;
    return true;
  });
}

/** This turn's answer to the offer of a city to run by hand: a city, null for no, undefined while unanswered. */
export const runByHandAnswer = (orders: readonly Order[]): CityId | null | undefined =>
  orders.findLast((o): o is Extract<Order, { type: 'RunByHand' }> => o.type === 'RunByHand')?.city;

export const withoutRunByHand = (orders: readonly Order[]): Order[] => orders.filter((o) => o.type !== 'RunByHand');
export const withRunByHand = (orders: readonly Order[], city: CityId | null): Order[] => [...withoutRunByHand(orders), { type: 'RunByHand', city }];

/**
 * A queue the player edited, without the governor's own pick once something else comes first. Sent back as an order the
 * pick would become the player's: it would lose its boost, and a project would never end. The governor returns to it.
 */
export function playerQueue(city: Pick<CityView, 'detail'>, before: readonly ProductionItem[], after: readonly ProductionItem[]): ProductionItem[] {
  const pick = city.detail?.governed ? city.detail.producing : null;
  if (!pick || !sameItem(before[0] ?? null, pick) || sameItem(after[0] ?? null, pick)) return [...after];
  const at = after.findIndex((item) => sameItem(item, pick));
  return after.filter((_, i) => i !== at);
}

/** The governor's pick is under way with nothing after it: stopping it would only have the governor pick it again. */
export const onlyGovernor = (city: Pick<CityView, 'detail'>, queue: readonly ProductionItem[]): boolean =>
  !!city.detail?.governed && queue.length === 1 && sameItem(queue[0]!, city.detail.producing);

const WALLS: ProductionItem = { kind: 'Building', building: 'Walls' };

/** Beside a build the governor chose. Egypt builds with surplus Food, and its Grow project grows with it. */
export const governedNote = (faction: Faction | undefined, item: ProductionItem | null): string => {
  const grows = item?.kind === 'Project' && item.project === 'Grow';
  return `The governor chose this: +${GOVERNOR_BOOST_PERCENT}% ${grows ? 'surplus Food' : faction === 'Egypt' ? 'build progress' : 'Production'}.`;
};
/** Why the governor chose Walls here: the non-allied empire whose land is within 4 tiles, or null. */
export function governedWallsReason(
  view: Pick<PlayerView, 'players'> & Partial<Pick<PlayerView, 'team' | 'diplomacy' | 'finished'>>,
  city: Pick<CityView, 'owner' | 'detail'>,
): string | null {
  const neighbourId = city.detail?.governor_walls_neighbour;
  if (!city.detail?.governed || neighbourId === undefined) return null;
  const neighbour = view.players.find((p) => p.id === neighbourId);
  if (!neighbour) return null;
  const ownerFaction = view.players.find((p) => p.id === city.owner)?.faction;
  const fort = itemName(WALLS, ownerFaction);
  const name = empireNameOf([neighbour], knownPlayers(view));
  return `${fort}: ${possessiveName(withThe(name))} land is within 4 tiles.`;
}
/** Over the build list of a province's city. */
export const OWN_PICK_NOTE = 'Your choice builds at normal speed. Then the governor carries on.';

/**
 * A city that changes hands this turn. A mission that wants what the governor is building takes the build over, and so do
 * you when you run the city yourself: it goes on without the boost (core `missions::auto::take_up`). A city you run leaves
 * its province, and a project only its governor wanted ends (core `provinces::apply_order`).
 */
export function cityAfterTakeover(view: PlayerView, city: CityView, orders: readonly Order[]): CityView {
  if (!city.detail || city.owner !== view.me) return city;
  const mine = movesThisTurn(orders, 'RunByHand', city.id);
  const d = mine ? { ...city.detail, province: undefined, governor_next: undefined, governor_walls_neighbour: undefined } : city.detail;
  if (!d.governed || !d.normal_speed) return mine ? { ...city, detail: d } : city;
  const wanted = orders.some((o) => o.type === 'PursueMission' && o.city === city.id && missionRefusal(o) === undefined && sameItem(d.producing,
    view.missions?.find((m) => m.player === view.me && m.chapter === o.chapter && m.route === o.route)?.cities?.find((c) => c.city === city.id)?.next));
  if (!mine && !wanted) return city;
  const ends = !wanted && d.producing?.kind === 'Project';
  const yields = ends ? d.idle_yields ?? d.normal_speed.yields : d.normal_speed.yields;
  const surplus = yields.total.food - foodEaten(city), still = d.resistance > 0 || !!city.razing;
  return { ...city, detail: {
    ...d, governed: false, yields, producing: ends ? null : d.producing,
    turns_to_complete: ends || d.turns_to_complete === null ? null : d.normal_speed.turns,
    turns_to_grow: still ? null : d.food_stored + surplus >= d.growth_threshold ? 1 : surplus > 0 ? Math.ceil((d.growth_threshold - d.food_stored) / surplus) : null,
    turns_to_starve: !still && surplus < 0 && city.population > 1 ? Math.floor(d.food_stored / -surplus) + 1 : null,
  } };
}

/** What the governor builds after the current item, by name; null once an order this turn changes it. */
export function governorNext(view: PlayerView, city: CityView, orders: readonly Order[], queue: readonly ProductionItem[]): string | null {
  const d = city.detail, province = provinceOf(view, city.id);
  if (!d?.governor_next || !province || queue.length > 1 || !sameItem(queue[0] ?? null, d.producing) || effectiveFocus(province, orders) !== province.focus) return null;
  return itemName(d.governor_next, view.players.find((p) => p.id === city.owner)?.faction);
}

export const FORGE: ProductionItem = { kind: 'Building', building: 'Forge' };
const cityQueue = (city: CityView, orders: readonly Order[]) => productionQueue([...orders], city.id, city.detail!.producing, city.detail!.production_queue);

/** This turn's answer to a governor who asks for a Forge: null while unanswered. */
export function forgeAnswer(city: CityView, orders: readonly Order[]): 'build' | 'no' | null {
  if (cityQueue(city, orders).some((item) => sameItem(item, FORGE)) || orders.some((o) => o.type === 'BuyItem' && o.city === city.id && sameItem(o.item, FORGE))) return 'build';
  return orders.some((o) => o.type === 'DeclineForge' && o.city === city.id) ? 'no' : null;
}

/** Yes to a Forge: straight after a build the player chose, else first. A project never finishes, so it resumes after the Forge. */
export function withForge(orders: readonly Order[], city: CityView): Order[] {
  const d = city.detail!, queue = cityQueue(city, orders);
  const own = queue.length > 0 && queue[0]!.kind !== 'Project' && !(d.governed && sameItem(queue[0]!, d.producing));
  const next = playerQueue(city, queue, own ? [queue[0]!, FORGE, ...queue.slice(1)] : [FORGE, ...queue]);
  return setProductionQueue([...orders], city.id, next, [...(d.producing ? [d.producing] : []), ...(d.production_queue ?? [])]);
}

const joins = new WeakMap<PlayerView, { json: string; at: Map<string, ProvinceJoins | null> }>();
/** Where a city founded at `hex` would go; null overseas. */
export function provinceJoins(view: PlayerView, hex: Hex): ProvinceJoins | null {
  const wasm = loadedWasmModule();
  if (!wasm?.province_joins) return null;
  const known = joins.get(view) ?? { json: JSON.stringify(view), at: new Map<string, ProvinceJoins | null>() };
  joins.set(view, known);
  const key = `${hex.q},${hex.r}`;
  if (!known.at.has(key)) known.at.set(key, JSON.parse(wasm.province_joins(known.json, hex.q, hex.r)) as ProvinceJoins | null);
  return known.at.get(key)!;
}

/** The Settler's preview line: who will run a city founded there. */
export function joinsText(j: ProvinceJoins): string {
  if (j === 'HandRun') return 'You will run this city yourself.';
  if ('Province' in j) return `Joins ${j.Province.name}. Its governor will choose what to build.`;
  return j.NewProvince.name ? `Starts a new province, ${j.NewProvince.name}. Its governor will choose what to build.`
    : 'Starts a new province. Its governor will choose what to build.';
}

/** The button that gives a city you run to a province; no name when it isn't known yet. */
export const joinLabel = (j: ProvinceJoins | null): string =>
  !j || j === 'HandRun' ? 'Join a province' : 'Province' in j ? `Join ${j.Province.name}` : j.NewProvince.name ? `Start a new province, ${j.NewProvince.name}` : 'Start a new province';

/** That line for a tile; undefined overseas. */
export function joinsNote(view: PlayerView, hex: Hex): string | undefined {
  const j = provinceJoins(view, hex);
  return j ? joinsText(j) : undefined;
}
