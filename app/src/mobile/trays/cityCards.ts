// What the phone's city tray, build detail and city page say about a city's production, as data: the build cards in
// the order the tray shows them, what is being made now with the queue after it, and the short reasons a build or a
// purchase is blocked. No JSX and no store, so it is tested on its own (cityCards.test.ts). The rules follow the old
// city panel (ui/CityPanel.tsx), which the old phone layout still shows.
import { cityAfterMission } from '../../missions/model';
import { isAircraft } from '../../airText';
import { bearing } from '../../empires';
import { CLASS_NAME, isNoGoldPlayer, costInFactionYield, costYield, isWallsWork, hasUnlimitedAirRange, isGreatWork, isGrow, itemKey, itemName, itemSummary, MAX_WALL_UPGRADES, sameItem, siegeBonusOf, unitClass, unitStatsFor, WALL_UPGRADE_BONUS_PERCENT, wallsRepairing, wallsUpgradeName } from '../../data';
import { plannedGrowth } from '../../citiesOverview';
import { cityAfterTombOrder } from '../../tombForecast';
import { projectRate } from '../../cityProgress';
import { tombOnAfterOrders } from '../../goalCities';
import { tileIndex } from '../../hex';
import { improvementName, improvementShortTitle, improvementSites, improvementWhere, isTerrainImprovement } from '../../improvements';
import { effectiveProduction, productionQueue } from '../../orders';
import { formatSupplyNeeds, isIndustryMode, unitIndustrySupplyKinds } from '../../industry';
import { nileYields } from '../../resources';
import { foodEaten, isUnannexedOutpost, provinceForSeat, provinceWillScheduleBuild } from '../../provinces';
import { shortReason } from '../../whereToBuild';
import type { CityView, Faction, ImprovementKind, Order, OrderError, PlayerView, ProductionItem, ProductionOption, UnavailableOption, WonderLoss } from '../../types';
import { hallStands } from '../../ui/goalText';
import { industryForecast, isPermanentlyUnavailable, progressWord, siteOption, unavailableText, unitLines, upgradeChain } from '../../ui/productionChoices';
import { missionsOn, missionTag, missionThen, missionWork } from '../../missions/model';
import { liveResourceBlocker, pendingSupply } from '../../ui/productionPurchases';

export type CardKind = 'unit' | 'building' | 'improvement' | 'wonder' | 'project';
// Buildings, improvements and wonders before units (Civ's own order); within units, one card per upgrade line.
const KIND_ORDER: CardKind[] = ['building', 'improvement', 'wonder', 'unit', 'project'];
export const KIND_WORD: Record<CardKind, string> = { unit: 'Units', building: 'Buildings', improvement: 'Improvements', wonder: 'World wonders', project: 'Projects' };

export interface BuildCard {
  /** `itemKey` of the item the card stands for (a terrain improvement's nearest free tile). */
  key: string;
  item: ProductionItem;
  option: ProductionOption | null;
  unavailable: UnavailableOption | null;
  kind: CardKind;
  name: string;
  /** Where a tile-placed build goes ("2 tiles NE"), when the name does not say it. */
  where: string | null;
  /** The cost in the faction's build yield (Food for Egypt); null for a project. */
  cost: number | null;
  costUnit: 'Production' | 'Food';
  turns: number | null;
  /** It can start, but would never finish at today's yields (not the Royal Tomb, which says so itself). */
  noOutput?: boolean;
  /** A project's per-turn result instead of a cost, in words ("+3 Gold a turn", "Grows in 4 turns"). */
  rate: string | null;
  /** The same result as an icon and a number, for a card ("+3" with the Gold icon, "4" with the growth mark). */
  fig: { icon: 'food' | 'production' | 'gold' | 'science' | 'grow'; value: string } | null;
  /** A second line the name leaves out ("+10% Alpine Redoubt health" for a Swiss Walls upgrade). */
  note: string | null;
  /** Progress an earlier switch kept for it (banked), counted toward its cost; 0 for none or for what is being made. */
  kept: number;
  /** How many tiles can take a terrain improvement (its card stands for the nearest). */
  tiles: number;
  /** An older unit of an upgrade line: the key of the line's lead. Only the city page lists it, folded under that lead. */
  olderOf: string | null;
  /** A newer unit short of supply, shown right after its line's lead ("Needs Iron"): the lead's key. */
  betterOf: string | null;
  /** Not available yet, but it can wait in the queue behind what it needs, which is queued (an upgrade's building). */
  queueable: boolean;
  /** ready: can start now; active: what the city makes now; blocked: researched but short of something (it can queue);
   * notyet: cannot be chosen here yet. */
  state: 'ready' | 'active' | 'blocked' | 'notyet';
  /** Why it cannot start, in two to four words. */
  why: string | null;
  /** Walls work under attack: it can start and collect Production, but can't finish until the attack ends. */
  underAttack?: boolean;
  /** The advisor's pick for an idle city: shown first and ringed. */
  pick: boolean;
  /** How many times the queue holds it. */
  queued: number;
  /** A build the queue may not hold twice is already in it. */
  duplicate: boolean;
  /** Every tile left for a terrain improvement (nearest first), every Walls upgrade left, or Walls with every upgrade: Queue all N. */
  all: ProductionItem[];
  /** The Queue all link's words when they are not "Queue all N" ("Queue Walls + 5 upgrades"). */
  allLabel: string | null;
  /** An upgrade whose building is missing here: what "+ Queue after <building>" adds (that building, then the upgrade). */
  chain: ProductionItem[];
  /** The building an upgrade follows, by name, for "+ Queue after Granary". */
  after: string | null;
  /** A world wonder or the Yam Relay Station not placed yet: Build, Queue and Buy first ask for its tile on the map. */
  unplaced: boolean;
}

export interface CityCtx { view: PlayerView; city: CityView; orders: readonly Order[]; errors?: readonly OrderError[] }

/** "Upgrade Alpine Redoubt (+10%)" as a name and a second line: "Upgrade Alpine Redoubt", "+10% Alpine Redoubt health"
 * (the bar under the faction's own name, as on every surface that labels it). */
export function splitWallsName(label: string): { name: string; note: string | null } {
  const m = /^(.*) \((max )?\+(\d+)%\)$/.exec(label);
  return m ? { name: m[1]!, note: m[2] ? null : `+${WALL_UPGRADE_BONUS_PERCENT}% ${m[1]!.replace(/^Upgrade /, '')} health` } : { name: label, note: null };
}

/** A project's rate as words ("+3 Gold a turn") and as a card's icon and number. */
export function rateParts(rate: string): { text: string; fig: BuildCard['fig'] } {
  const grows = /^Grows in (\d+) turns?$/.exec(rate);
  if (grows) return { text: rate, fig: { icon: 'grow', value: grows[1]! } };
  const per = /^([+−-]?\d+) (Gold|Science|Food|Production)\/turn$/.exec(rate);
  if (per) return { text: `${per[1]} ${per[2]} a turn`, fig: { icon: per[2]!.toLowerCase() as 'gold', value: per[1]! } };
  return { text: rate.replace(/\/turn\b/g, ' a turn'), fig: null };
}

const kindOf = (item: ProductionItem): CardKind => item.kind === 'Unit' ? 'unit' : item.kind === 'Building' ? 'building' : item.kind === 'Improvement' ? 'improvement' : item.kind === 'Wonder' ? 'wonder' : 'project';
const factionOf = (view: PlayerView, owner: number): Faction | undefined => view.players.find((p) => p.id === owner)?.faction;
const words = (text: string) => text.trim().split(/\s+/).length;
const isUpgradeWalls = (item: ProductionItem) => item.kind === 'Building' && item.building === 'UpgradeWalls';
const resourceAt = (view: PlayerView, item: Extract<ProductionItem, { kind: 'Improvement' }>) => view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource;

/** Why a build cannot be chosen, in two to four words ("Needs 2 population", "Hangar full"), from the core's sentence. */
export function shortWhy(reason: string, short?: string): string {
  const pop = /population (\d+)/.exec(reason);
  if (pop) return `Needs ${pop[1]} population`;
  if (/hangar is full/i.test(reason)) return 'Hangar full';
  if (/No room for the new unit/i.test(reason)) return 'No room nearby';
  if (/maximum fortification/i.test(reason)) return 'Walls at full strength';
  if (/^Already built/i.test(reason) || hallStands(reason)) return 'Already built';
  if (/under attack/i.test(reason)) return 'Under attack';
  if (/resist/i.test(reason)) return 'City resisting';
  if (/world wonder is already being built|already being built/i.test(reason)) return 'Already being built';
  if (/coast/i.test(reason)) return 'Needs a coast';
  const requires = /^Requires (.+?)\.?$/.exec(reason)?.[1];
  if (requires && words(requires) <= 3) return `Needs ${requires}`;
  const first = /^Build (.+?) first\.?$/i.exec(short ?? reason)?.[1] ?? /^Build (.+?) here first\.?$/i.exec(short ?? reason)?.[1];
  if (first && words(first) <= 2) return `Needs ${first}`;
  const plain = (short ?? reason).replace(/\.$/, '');
  return words(plain) <= 4 ? plain : 'Not available here';
}

/** Why a purchase is refused, in two to four words, from `purchasePreviews`' sentence. */
export function shortBuyWhy(reason: string, cost: number | null, gold: number): string {
  if (/^Not enough Gold|^Costs \d+ Gold\. You have/.test(reason) && cost !== null) return `Need ${cost - gold} more Gold`;
  if (/^One purchase per city/.test(reason)) return 'Already bought this turn';
  if (/cannot be bought|can't be bought/i.test(reason)) return "Can't be bought";
  return shortWhy(reason);
}

/** The name a queue row or the Now row gives an item: an improvement or a placed wonder names its direction. */
export function itemLabel(view: PlayerView, city: CityView, item: ProductionItem, nthWalls = 1): string {
  const faction = factionOf(view, city.owner);
  if (item.kind === 'Improvement') return improvementShortTitle(item, city.pos, resourceAt(view, item));
  if (item.kind === 'Wonder') return `${itemName(item, faction)} ${bearing(city.pos, item.tile)}`;
  if (isUpgradeWalls(item)) {
    const repair = wallsRepairing(city, view.players.find((p) => p.id === city.owner)?.era ?? 1);
    return splitWallsName(wallsUpgradeName((city.walls_upgrades ?? 0) + nthWalls - 1, itemName({ kind: 'Building', building: 'Walls' }, faction), repair && nthWalls === 1)).name;
  }
  return itemName(item, faction);
}

/** The build cards in the tray's order: the advisor's pick, what is being made, what can start, what waits for supply,
 * then what is not available yet. Built and never-available items are left out (the city page has the rest). */
export function buildCards(ctx: CityCtx, pick: string | null): BuildCard[] {
  const { view, orders, errors } = ctx, city = cityAfterMission(view, ctx.city, orders);
  const d = city.detail;
  if (!d) return [];
  const faction = factionOf(view, city.owner);
  const unit = costYield(faction ?? 'India');
  const queue = productionQueue([...orders], city.id, d.producing, d.production_queue);
  const producing = effectiveProduction([...orders], city.id, d.producing);
  const repairing = wallsRepairing(city, view.players.find((p) => p.id === city.owner)?.era ?? 1);
  const wallsLeft = repairing ? 1 : Math.max(0, MAX_WALL_UPGRADES - (city.walls_upgrades ?? 0));
  const bought = orders.filter((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  const placedSite = (o: ProductionOption) => queue.some((item) => sameItem(item, o.item)) || bought.some((b) => sameItem(b.item, o.item));

  const supplyPending = pendingSupply(view, orders, errors ?? []);
  const liveOptions = d.options.map((o) => {
    const blocker = liveResourceBlocker(view, city, o, supplyPending);
    return blocker === (o.resource_blocker ?? null) ? o : { ...o, resource_blocker: blocker };
  });

  // A tile-placed build is one card per building, as on the desktop panel (`siteOption`).
  const sites = new Map<string, ProductionOption | undefined>();
  for (const { item } of liveOptions) if (item.kind === 'Wonder' && !sites.has(item.building))
    sites.set(item.building, siteOption(liveOptions.filter((o) => o.item.kind === 'Wonder' && o.item.building === item.building), placedSite, d.producing));
  // Terrain improvements are one card per kind, on the nearest free tile, with every free tile behind Queue all.
  const terrain = new Map<ImprovementKind, ProductionOption[]>();
  for (const o of liveOptions) if (o.item.kind === 'Improvement' && isTerrainImprovement(o) && !terrain.has(o.item.improvement))
    terrain.set(o.item.improvement, improvementSites(city, orders, o.item.improvement));

  // Units by upgrade line (legatum-ui): the best one that can start leads; a newer one short of supply follows it; the
  // older ones only fold under it on the city page.
  const lineRole = new Map<string, { olderOf: string | null; betterOf: string | null }>();
  for (const line of unitLines(liveOptions, faction ?? 'India')) {
    const lead = itemKey(line.main.item);
    if (line.better) lineRole.set(itemKey(line.better.item), { olderOf: null, betterOf: lead });
    for (const o of line.older) lineRole.set(itemKey(o.item), { olderOf: lead, betterOf: null });
  }
  const cityName = city.name;
  const tomb = city.owner === view.me && tombOnAfterOrders(view, orders);
  const cards: BuildCard[] = [];
  const positions = (item: ProductionItem) => queue.filter((q) => sameItem(q, item)).length;
  for (const o of liveOptions) {
    if (o.item.kind === 'Wonder' && sites.get(o.item.building) !== o) continue;
    const terrainList = o.item.kind === 'Improvement' && o.improvement && !o.improvement.resource && !o.improvement.repair ? terrain.get(o.item.improvement) : null;
    if (o.item.kind === 'Improvement' && o.improvement && !o.improvement.resource && !o.improvement.repair && terrainList?.[0] !== o) continue;
    const active = sameItem(o.item, producing);
    const blocked = !!o.resource_blocker && !active;
    const wallsUnderAttack = !!d.walls_blocked && isWallsWork(o.item);
    // A build that can't start has no turns to give: its reason stands in their place.
    const stopped = !active && (blocked || wallsUnderAttack);
    const imp = o.item.kind === 'Improvement' ? o.item : null;
    const repair = !!o.improvement?.repair;
    const n = positions(o.item);
    const walls = isUpgradeWalls(o.item) ? splitWallsName(wallsUpgradeName((city.walls_upgrades ?? 0) + n, itemName({ kind: 'Building', building: 'Walls' }, faction), repairing && n === 0)) : null;
    const name = imp ? `${repair ? 'Repair ' : ''}${improvementName(imp.improvement, o.improvement?.resource ?? resourceAt(view, imp))}`
      : walls ? walls.name : itemName(o.item, faction);
    const rate = o.item.kind === 'Project' ? rateParts(projectRate(o.item.project, o.yields, faction, city.population, d)) : null;
    const role = lineRole.get(itemKey(o.item));
    // Unbuilt Walls queue with every upgrade left (the old panel's "Queue Walls + N upgrades").
    const wallsUpgrades = o.item.kind === 'Building' && o.item.building === 'Walls' && n === 0 && !repairing
      && (d.unavailable ?? []).some((u) => isUpgradeWalls(u.item) && u.prerequisite_building === 'Walls')
      ? Math.max(0, wallsLeft - queue.filter(isUpgradeWalls).length) : 0;
    const all = view.finished || repair || blocked || o.item.kind === 'Wonder' ? []
      : terrainList ? terrainList.map((x) => x.item)
      : isUpgradeWalls(o.item) && wallsLeft - n > 1 ? Array.from({ length: wallsLeft - n }, () => o.item)
      : wallsUpgrades > 0 ? [o.item, ...Array.from({ length: wallsUpgrades }, (): ProductionItem => ({ kind: 'Building', building: 'UpgradeWalls' }))] : [];
    cards.push({
      key: itemKey(o.item), item: o.item, option: o, unavailable: null, kind: kindOf(o.item), name,
      where: imp ? `${bearing(city.pos, imp.tile)} of ${cityName}` : o.item.kind === 'Wonder' && placedSite(o) ? bearing(city.pos, o.item.tile) : null,
      cost: o.item.kind === 'Project' ? null : costInFactionYield(faction ?? 'India', o.cost), costUnit: unit,
      turns: o.item.kind === 'Project' || o.turns <= 0 || stopped || wallsUnderAttack ? null : o.turns,
      noOutput: o.item.kind !== 'Project' && o.turns <= 0 && !stopped && !wallsUnderAttack && !tomb,
      rate: rate?.text ?? null, fig: rate?.fig ?? null, note: walls?.note ?? null, tiles: terrainList?.length ?? (imp ? 1 : 0),
      kept: !active && o.production_banked > 0 ? costInFactionYield(faction ?? 'India', o.production_stored) : 0,
      olderOf: role?.olderOf ?? null, betterOf: role?.betterOf ?? null, queueable: false,
      state: active ? 'active' : stopped ? 'blocked' : 'ready',
      why: wallsUnderAttack ? 'Under attack' : blocked ? shortReason(o.resource_blocker!, o.supply_need) : null,
      underAttack: wallsUnderAttack && !blocked,
      pick: false, queued: n,
      duplicate: !terrainList && (o.item.kind === 'Building' || o.item.kind === 'Improvement' || o.item.kind === 'Wonder') && n >= (isUpgradeWalls(o.item) ? wallsLeft : 1),
      all: all.length > 1 ? all : [],
      allLabel: wallsUpgrades > 0 && all.length > 1 ? `Queue ${name} + ${all.length - 1} upgrade${all.length === 2 ? '' : 's'}` : isUpgradeWalls(o.item) && all.length > 1 ? `Queue ${all.length} upgrades` : null,
      chain: [], after: null,
      unplaced: o.item.kind === 'Wonder' && !placedSite(o),
    });
  }
  const industry = isIndustryMode(view);
  for (const u of d.unavailable ?? []) {
    if (isPermanentlyUnavailable(u, faction, industry) || u.reason.startsWith('Already built') || hallStands(u.reason)) continue;
    const label = isUpgradeWalls(u.item) ? itemLabel(view, city, u.item) : itemName(u.item, faction);
    const text = unavailableText(u, city.name, city.population, null, label);
    // An upgrade whose building is already queued can wait behind it; one whose building can be built here queues
    // behind that building too (the desktop panel's "+ Queue after").
    const before = u.prerequisite_building ? queue.find((q) => q.kind === 'Building' && q.building === u.prerequisite_building) : undefined;
    const chain = u.prerequisite_building ? upgradeChain(d.options, d.unavailable ?? [], faction, d.buildings, queue, u.item, wallsLeft, industry) : null;
    const n = positions(u.item);
    cards.push({
      key: itemKey(u.item), item: u.item, option: null, unavailable: u, kind: kindOf(u.item), name: label, where: null,
      cost: u.item.kind === 'Project' ? null : costInFactionYield(faction ?? 'India', u.cost), costUnit: unit, turns: null, rate: null, fig: null, note: null, tiles: 0,
      kept: u.production_banked > 0 ? costInFactionYield(faction ?? 'India', u.production_banked) : 0,
      olderOf: null, betterOf: null, queueable: (!!before && n === 0) || !!chain?.missing.length,
      state: 'notyet', why: before ? `After ${itemName(before, faction)}` : shortWhy(u.reason, text.short), pick: false, queued: n, duplicate: n > 0 && !chain?.missing.length,
      all: [], allLabel: null, chain: chain?.missing.length ? chain.missing : [], after: chain ? itemLabel(view, city, chain.parent) : null, unplaced: false,
    });
  }
  const rank = (c: BuildCard) => (c.pick ? 0 : c.state === 'active' ? 1 : c.state === 'ready' ? 2 : c.state === 'blocked' ? 3 : 4) * 10 + KIND_ORDER.indexOf(c.kind);
  // The plan names one tile; the tray shows a terrain improvement or a wonder by kind, so its card stands for that tile.
  const exact = !!pick && cards.some((c) => c.key === pick && c.state !== 'notyet');
  const same = (c: BuildCard) => !!pick && (exact ? c.key === pick
    : pick.startsWith('i:') ? c.item.kind === 'Improvement' && pick.split(':')[1] === c.item.improvement && !c.option?.improvement?.resource && !c.option?.improvement?.repair
    : pick.startsWith('w:') && c.item.kind === 'Wonder' && pick.split(':')[1] === c.item.building);
  const marked = cards.map((c) => same(c) && c.state !== 'notyet' ? { ...c, pick: true } : c);
  // Sorting is stable: within a rank, cards keep the engine's own order. A line's newer unit short of supply sits
  // right after its lead.
  const sorted = marked.map((c, i) => [c, i] as const).sort(([a, i], [b, j]) => rank(a) - rank(b) || i - j).map(([c]) => c);
  const better = sorted.filter((c) => c.betterOf && !c.pick && sorted.some((x) => x.key === c.betterOf));
  const out: BuildCard[] = [];
  for (const c of sorted) {
    if (better.includes(c)) continue;
    out.push(c, ...better.filter((b) => b.betterOf === c.key));
  }
  return out;
}

/** One line of the production queue after what is being made now. */
export interface QueueRow { index: number; item: ProductionItem; key: string; name: string; note: string }

export interface CityNow {
  /** What the city makes now, or the waiting head of its queue; null when it makes nothing. */
  item: ProductionItem | null;
  name: string;
  stored: number;
  cost: number | null;
  /** "3 turns", "Stalled", "Waiting: needs Iron", "+3 Gold a turn": the one figure the Now row shows. */
  status: string;
  /** What follows it, for the Now row's second line: "then Forge", "then Forge and 2 more". */
  next: string | null;
  /** The head waits (for supply, or a lost wonder race): it is not being built this turn. */
  waiting: boolean;
  /** A rival completed the wonder this city was building, and you have not chosen what it builds next, even with a queue
   * waiting behind it. As the desktop panel's `raceLost`, except that it is null while Egypt works on the Royal Tomb. */
  raceLost: WonderLoss | null;
  /** The choice was changed this turn and starts at Ready. */
  changed: boolean;
  /** Choosing a build is the city's decision now. */
  choose: boolean;
  /** Governing Provincial Seat name when the province will pick this idle city's build at turn end. */
  provinceSeatName: string | null;
  /** The whole queue, the head included, as the orders hold it. */
  queue: ProductionItem[];
  rows: QueueRow[];
  /** Walls work under attack: it can't finish, so its bar is grey. */
  underAttack: boolean;
  /** What the build in progress brings the Walls to ("To +10% health"), when the queue holds more upgrades. The city page
   * shows it in place of "90 of 240", which the bar beside it already says: both would not fit on one line. */
  level: string;
  /** Egypt's Royal Tomb work: none of its cities builds; the queue waits. */
  tomb: boolean;
  /** Progress kept for builds that are neither being made nor queued (the old panel's Banked line), and why one waits. */
  banked: { item: ProductionItem; name: string; progress: number; cost: number | null; why: string | null }[];
  /** What this work has to do with the city's mission ("for Nine Ways", "then Nine Ways"). */
  mission: string | null;
  /** The mission's next item, which comes before every queued row. */
  then: { name: string; next: ProductionItem } | null;
  /** A build changed this turn: what the old one keeps ("Forge keeps 30"). */
  setAside: { name: string; progress: number } | null;
}

/** What is being made, how far along, and the queue after it (the old panel's Now producing and Next in queue). */
export function cityNow(ctx: CityCtx, automated = false): CityNow {
  const { view, orders } = ctx, city = cityAfterTombOrder(view, cityAfterMission(view, ctx.city, orders), orders);
  const d = city.detail!;
  const faction = factionOf(view, city.owner);
  const list = [...orders];
  const queue = productionQueue(list, city.id, d.producing, d.production_queue);
  // The build, and the Royal Tomb's Build or Pause, as ordered this turn.
  const { producing, changed, option, planned: yields, turns } = plannedGrowth(view, city, orders);
  const waiting = !producing && queue.length > 0;
  const item = producing ?? queue[0] ?? null;
  const tomb = city.owner === view.me && tombOnAfterOrders(view, orders);
  const ordered = orders.some((o) => (o.type === 'SetProductionQueue' || o.type === 'SetProduction') && o.city === city.id);
  const raceLost = !producing && !ordered && !tomb ? d.wonder_lost ?? null : null;
  const walls = !!d.walls_blocked && isWallsWork(producing);
  const status = !item ? '' : tomb ? 'Waits for the Royal Tomb' : walls ? 'Under attack' : waiting ? `Waiting: ${waitReason(city, item)}`
    : item.kind === 'Project' ? rateParts(projectRate(item.project, yields, faction, city.population, d)).text
    : !changed && d.production_stall ? 'Stalled'
    : turns && turns > 0 ? `${turns} turn${turns === 1 ? '' : 's'}` : 'No output';
  const stored = changed ? option?.production_stored ?? 0 : d.production_stored;
  const cost = item?.kind === 'Project' ? null : changed ? option?.cost ?? null : d.production_cost ?? option?.cost ?? d.options.find((o) => sameItem(o.item, item))?.cost ?? null;
  let walled = 0;
  // Several Walls upgrades in one queue share a name, so each says what it brings the Walls to.
  const manyWalls = queue.filter(isUpgradeWalls).length > 1;
  // "To", because the build page's "+10% health" is what one upgrade adds and this is the total after it.
  const level = (nth: number) => manyWalls ? `To +${Math.min(MAX_WALL_UPGRADES, (city.walls_upgrades ?? 0) + nth) * WALL_UPGRADE_BONUS_PERCENT}% health` : '';
  // Banked progress is said once, on an item's first queued copy.
  const rows0 = new Set<string>();
  const tag = city.owner === view.me && !tomb ? missionTag(view, city.id, orders, item, true) : null, mission = tag && `${tag.charAt(0).toLowerCase()}${tag.slice(1)}`;
  // A queued item is done after everything before it: the turns add up (at today's yields). A mission's own work comes
  // before the whole queue and has no known length, so then each row gives only its own time.
  let done = waiting || walls || tag ? null : item?.kind === 'Project' ? null : turns && turns > 0 ? turns : null;
  // With several upgrades queued, "Under attack" is said once: an upgrade after the first Walls work keeps only its level.
  let attackSaid = walls && !tomb;
  const rows: QueueRow[] = queue.flatMap((q, i) => {
    if (isUpgradeWalls(q)) walled++;
    if (i === 0) return [];
    const o = d.options.find((x) => sameItem(x.item, q));
    const u = !o ? (d.unavailable ?? []).find((x) => sameItem(x.item, q)) : undefined;
    // Walls can't finish under attack, so nothing from them on has a turn to give.
    const underAttack = !!d.walls_blocked && isWallsWork(q);
    done = done !== null && o && o.turns > 0 && !o.resource_blocker && !underAttack && q.kind !== 'Project' ? done + o.turns : null;
    const unavailPrereq = u ? (u.prerequisite_building ?? (/^Needs a working Factory\b/.test(u.reason) ? 'Factory' : null)) : null;
    const unavailNote = !u ? ''
      : unavailPrereq && queue.slice(0, i).some((prev) => prev.kind === 'Building' && prev.building === unavailPrereq)
        ? `After ${itemName({ kind: 'Building', building: unavailPrereq }, faction)}`
        : shortWhy(u.reason);
    const when = o?.resource_blocker ? shortReason(o.resource_blocker, o.supply_need)
      : underAttack ? (attackSaid && isUpgradeWalls(q) && manyWalls ? '' : 'Under attack')
      : u ? unavailNote
      : isGrow(q) ? (i < queue.length - 1 ? 'Grow once' : 'Keeps growing')
      : done !== null ? `Done in ${done} turns` : o && o.turns > 0 ? `${o.turns} turn${o.turns === 1 ? '' : 's'} once started` : '';
    if (when === 'Under attack') attackSaid = true;
    const bank = (d.production_banked ?? []).find((b) => sameItem(b.item, q));
    const bankCost = o?.cost ?? u?.cost;
    const kept = bank && bankCost !== undefined && !rows0.has(itemKey(q)) ? `${costInFactionYield(faction ?? 'India', bank.progress)} of ${costInFactionYield(faction ?? 'India', bankCost)} kept` : '';
    rows0.add(itemKey(q));
    const note = [isUpgradeWalls(q) ? level(walled) : '', kept, when].filter(Boolean).join(' · ');
    return [{ index: i, item: q, key: `${i}-${itemKey(q)}`, name: itemLabel(view, city, q, isUpgradeWalls(q) ? walled : 1), note }];
  });
  const occupied = city.occupation_lock != null;
  const unannexed = isUnannexedOutpost(city);
  const provinceManaged = provinceWillScheduleBuild(view, city, orders);
  const seatId = provinceManaged ? (d.province_of ?? null) : null;
  const provinceSeatName = seatId != null
    ? (view.cities.find((c) => c.id === seatId)?.name ?? provinceForSeat(view, seatId)?.name ?? 'Province')
    : null;
  const first = rows[0];
  const next = first ? `then ${first.name}${rows.length > 1 ? ` and ${rows.length - 1} more` : ''}` : null;
  const inQueue = (i: ProductionItem) => queue.some((q) => sameItem(q, i));
  const banked = (d.production_banked ?? []).filter((b) => b.progress > 0 && !inQueue(b.item) && !sameItem(b.item, item)).map((b) => {
    const u = (d.unavailable ?? []).find((x) => sameItem(x.item, b.item));
    const listed = d.options.find((o) => sameItem(o.item, b.item))?.cost ?? u?.cost ?? null;
    return { item: b.item, name: itemLabel(view, city, b.item), progress: costInFactionYield(faction ?? 'India', b.progress),
      cost: listed === null ? null : costInFactionYield(faction ?? 'India', listed), why: u ? shortWhy(u.reason) : null };
  });
  const old = d.producing;
  const setAside = changed && old && old.kind !== 'Project' && d.production_stored > 0 && !sameItem(old, item)
    ? { name: itemLabel(view, city, old), progress: costInFactionYield(faction ?? 'India', d.production_stored) } : null;
  return {
    item, name: item ? itemLabel(view, city, item) : '', next, stored, cost: cost === null ? null : costInFactionYield(faction ?? 'India', cost), status, waiting, raceLost, changed,
    choose: city.owner === view.me && !item && !mission && !automated && !occupied && !unannexed && !provinceManaged,
    provinceSeatName, queue, rows, tomb, underAttack: walls && !tomb, level: queue[0] && isUpgradeWalls(queue[0]) ? level(1) : '', banked, setAside, mission, then: tag ? missionThen(view, city.id, orders, item) : null,
  };
}

/**
 * The Now row's second line after its status: what follows, by name, only when the strip doesn't already show it.
 * Every queued build on a Queued strip card: nothing more. The very next build has no card: "then Forge (and 2 more)".
 * Otherwise, or when that won't fit whole (`fits` false), a count: "2 more queued". A build name is never cut off.
 */
export function nowNext(now: Pick<CityNow, 'rows' | 'next'>, onStrip: (item: ProductionItem) => boolean, fits = true): string | null {
  if (!now.rows.length || now.rows.every((r) => onStrip(r.item))) return null;
  return fits && now.next && !onStrip(now.rows[0]!.item) ? now.next : `${now.rows.length} more queued`;
}

/** Why the head of the queue has not started, in a few words, from what the view says the core checks: supply, the
 * Walls rule under attack, a missing building or population, no room for the unit; an item the city can start waits for the turn to end. */
export function waitReason(city: CityView, item: ProductionItem): string {
  const d = city.detail!;
  const o = d.options.find((x) => sameItem(x.item, item));
  if (o?.resource_blocker) { const w = shortReason(o.resource_blocker, o.supply_need); return w.charAt(0).toLowerCase() + w.slice(1); }
  if (d.walls_blocked && isWallsWork(item)) return 'under attack';
  const u = (d.unavailable ?? []).find((x) => sameItem(x.item, item));
  if (u) { const w = shortWhy(u.reason); return w.charAt(0).toLowerCase() + w.slice(1); }
  if (!o) return "can't be built here";
  if (o.no_room) return item.kind === 'Unit' && isAircraft(item.unit) ? 'hangar full' : 'needs room nearby';
  return 'starts at turn end';
}

/** The queue after the Now row's ×: the next queued item that can start moves up (a Settler needs population 2, an item
 * short of supply waits), else the queue keeps its order and the city goes idle until one can. */
export function queueAfterStop(city: CityView, queue: ProductionItem[]): ProductionItem[] {
  const d = city.detail;
  const rest = queue.slice(1);
  const startable = (item: ProductionItem) => {
    const o = d?.options.find((x) => sameItem(x.item, item));
    return !!o && !(item.kind === 'Unit' && item.unit === 'Settler' && city.population < 2) && !o.resource_blocker;
  };
  const first = rest.findIndex(startable);
  return first > 0 ? [rest[first]!, ...rest.filter((_, k) => k !== first)] : rest;
}

/** Whether a world wonder card is for the great works (only one empire completes it, and it cannot be bought). */
export const greatWork = (item: ProductionItem) => item.kind === 'Wonder' && isGreatWork(item.building);

const ordinal = (n: number) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? 'th' : n % 10 === 1 ? 'st' : n % 10 === 2 ? 'nd' : n % 10 === 3 ? 'rd' : 'th'}`;

/** A build detail's facts: the class in words, icon-and-number tiles (each with its one-line rule) and one line of effect. */
export interface DetailTile { key: string; icon: string; yieldIcon?: 'food' | 'production' | 'gold' | 'science'; value: string; word: string; tip: string; bad?: boolean }
export function detailFacts(card: BuildCard, view: PlayerView, city: CityView, orders: readonly Order[] = []): { classLine: string; tiles: DetailTile[]; effect: string } {
  const faction = factionOf(view, city.owner);
  const item = card.item;
  const tiles: DetailTile[] = [];
  const o = card.option;
  if (card.fig) tiles.push({ key: 'rate', icon: card.fig.icon === 'grow' ? 'grow' : card.fig.icon, yieldIcon: card.fig.icon === 'grow' ? undefined : card.fig.icon, value: card.fig.value, word: card.fig.icon === 'grow' ? 'turns to grow' : 'a turn', tip: `${card.name}: ${card.rate}.` });
  else if (card.rate) tiles.push({ key: 'rate', icon: 'turns', value: card.rate, word: '', tip: `${card.name}: ${card.rate}.` });
  if (card.cost !== null) {
    const stored = o && o.production_stored > 0 ? ` ${costInFactionYield(faction ?? 'India', o.production_stored)} ${progressWord(card.state === 'active', sameItem(o.item, city.detail?.producing) ? o.production_stored : o.production_banked)}.` : '';
    tiles.push({ key: 'cost', icon: 'cost', yieldIcon: card.costUnit === 'Food' ? 'food' : 'production', value: String(card.cost), word: card.costUnit, tip: `Costs ${card.cost} ${card.costUnit}.${stored}` });
  }
  if (card.turns !== null) tiles.push({ key: 'turns', icon: 'turns', value: String(card.turns), word: card.turns === 1 ? 'turn' : 'turns', tip: `Done in ${card.turns} turn${card.turns === 1 ? '' : 's'} if started now, at today's yields.` });
  if (o?.upkeep) tiles.push(o.upkeep.free
    ? { key: 'upkeep', icon: 'gold', yieldIcon: 'gold', value: 'Free', word: 'upkeep', tip: `No upkeep: ${o.upkeep.free_slots_left === 1 ? '1 more free unit' : `${o.upkeep.free_slots_left} more free units`} before units cost Gold.` }
    : { key: 'upkeep', icon: 'gold', yieldIcon: 'gold', value: `−${o.upkeep.rate}`, word: 'a turn', bad: true, tip: `Costs ${o.upkeep.rate} Gold a turn. Your income would then be ${o.upkeep.gold_per_turn_after > 0 ? '+' : ''}${o.upkeep.gold_per_turn_after} Gold a turn.` });
  // A Settler's city costs upkeep once founded (the old panel's Settler line, ui/cityUpkeepForecast.ts).
  const cityUpkeep = view.added_city_upkeep ?? 0;
  if (item.kind === 'Unit' && item.unit === 'Settler' && cityUpkeep > 0 && !isNoGoldPlayer(view)) {
    const nth = view.cities.filter((c) => c.owner === view.me).length + 1;
    tiles.push({ key: 'city-upkeep', icon: 'city', yieldIcon: 'gold', value: `−${cityUpkeep}`, word: 'city upkeep', bad: true, tip: `Your ${ordinal(nth)} city would cost ${cityUpkeep} Gold a turn in upkeep.` });
  }
  let classLine = KIND_WORD[card.kind].replace(/s$/, '');
  if (item.kind === 'Unit') {
    const stats = unitStatsFor(faction ?? 'India', item.unit);
    const cls = unitClass(item.unit);
    classLine = cls ? CLASS_NAME[cls] : stats.military ? 'Military unit' : 'Civilian';
    const supplyNeeds = isIndustryMode(view)
      ? formatSupplyNeeds(unitIndustrySupplyKinds(item.unit))
      : (o?.supply_need ? `Uses 1 ${o.supply_need}` : null);
    if (supplyNeeds) classLine = `${classLine} · ${supplyNeeds}`;
    if (stats.military && stats.strength > 0) tiles.push({ key: 'strength', icon: 'fortify', value: String(stats.strength), word: 'strength', tip: `Strength ${stats.strength} ${cls === 'Air' ? 'against other aircraft' : 'in attack and defence'}.` });
    if (stats.ranged > 0) tiles.push({ key: 'ranged', icon: 'unit-archer', value: String(stats.ranged), word: hasUnlimitedAirRange(item.unit) ? 'map range' : `range ${stats.range}`,
      tip: `Ranged strength ${stats.ranged}${hasUnlimitedAirRange(item.unit) ? '. Strikes anywhere on the map' : `, up to ${stats.range} tile${stats.range === 1 ? '' : 's'} away`}.` });
    // An aircraft flies from its hangar and never moves on the map: its reach is its range.
    if (cls !== 'Air') tiles.push({ key: 'moves', icon: 'mark-move', value: String(stats.moves), word: 'moves', tip: `${stats.moves} moves a turn.` });
  } else if (item.kind === 'Improvement') {
    classLine = `Tile improvement · ${improvementWhere(item, city.pos).replace(/ /g, ' ')}`;
    // The Nile's Food counted, as the tile's own text does (`tileAimText.ts`).
    const gain = o?.improvement && nileYields(faction, o.improvement.gain);
    for (const k of ['food', 'production', 'gold', 'science'] as const) if (gain?.[k]) tiles.push({ key: k, icon: k, yieldIcon: k, value: `+${gain[k]}`, word: k.charAt(0).toUpperCase() + k.slice(1), tip: `+${gain[k]} ${k.charAt(0).toUpperCase() + k.slice(1)} on this tile when built.` });
  } else if (item.kind === 'Wonder') {
    classLine = isGreatWork(item.building) ? missionsOn(view) ? 'World wonder · for your mission' : 'World wonder · one in the world' : 'Built on a tile';
  } else if (item.kind === 'Project') classLine = sameItem(missionWork(view, city.id, orders)?.next, item) ? 'Project · stops by itself' : 'Project · runs until you change it';
  const wallsName = itemName({ kind: 'Building', building: 'Walls' }, faction);
  const industry = isIndustryMode(view);
  const effect = isUpgradeWalls(item) ? (wallsRepairing(city, view.players.find((p) => p.id === city.owner)?.era ?? 1) ? `Repairs the ${wallsName} to ${city.walls_max_hp}` : `+${WALL_UPGRADE_BONUS_PERCENT}% ${wallsName} health, up to +${MAX_WALL_UPGRADES * WALL_UPGRADE_BONUS_PERCENT}%`)
    : itemSummary(item, faction, industry, missionsOn(view), view.research?.known) + (item.kind === 'Unit' && unitClass(item.unit) === 'Air' && siegeBonusOf(item.unit) > 0 ? `. +${siegeBonusOf(item.unit)} against city health` : '');
  return { classLine, tiles: tiles.slice(0, 5), effect: (o && industryForecast(o, city.id, view.industry)) ?? effect };
}

/** The head's figures: Food left after eating, Production (Egypt: what its Food builds), Gold (not for the Inca), Science,
 * then growth. Each with the words its slip opens on; the yield slips add the city's breakdown. */
export interface CityStat { key: 'food' | 'production' | 'gold' | 'science' | 'grow'; value: string; tip: string; bad?: boolean }
export function cityStats(view: PlayerView, city: CityView, orders: readonly Order[]): CityStat[] {
  const faction = factionOf(view, city.owner);
  if (isUnannexedOutpost(city)) {
    const why = `${city.name} yields nothing until Annexed.`;
    return [
      { key: 'food', value: '0', tip: why },
      { key: 'production', value: '0', tip: why },
      ...(faction === 'Inca' ? [] : [{ key: 'gold' as const, value: '0', tip: why }]),
      { key: 'science', value: '0', tip: why },
      { key: 'grow', value: '—', tip: why },
    ];
  }
  const { producing, planned: y, surplus, growth, taken } = plannedGrowth(view, city, orders);
  const egypt = faction === 'Egypt';
  const builds = egypt && !!producing && !isGrow(producing) ? Math.max(0, y.total.production) : 0;
  const stats: CityStat[] = [
    { key: 'food', value: `${surplus > 0 ? '+' : ''}${surplus}`, bad: surplus < 0, tip: city.detail!.resistance > 0 ? `${city.name} makes no Food while it resists.` : `Food ${y.total.food}, ${foodEaten(city)} eaten: ${surplus < 0 ? `${-surplus} short` : `${surplus} left over`}.` },
    egypt ? { key: 'production', value: String(builds), tip: `Egypt has no Production. Surplus Food builds what ${city.name} is working on.` }
      : { key: 'production', value: String(y.total.production), tip: `Production ${y.total.production} a turn.` },
    ...(faction === 'Inca' ? [] : [{ key: 'gold' as const, value: String(y.total.gold), tip: `Gold ${y.total.gold} a turn.` }]),
    { key: 'science', value: String(y.total.science), tip: `Science ${y.total.science} a turn.` },
  ];
  const grow = growth?.state === 'growing' && growth.turns !== null ? { value: String(growth.turns), tip: `${city.name} grows to ${city.population + 1} in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}.` }
    : growth?.state === 'starving' && growth.turns !== null ? { value: `−1`, bad: true, tip: `${city.name} is starving: it loses 1 population in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}.` }
    : { value: '—', tip: growth?.state === 'resisting' ? `${city.name} does not grow while it resists.` : taken?.why ?? `${city.name} is not growing.` };
  stats.push({ key: 'grow', ...grow });
  return stats;
}
