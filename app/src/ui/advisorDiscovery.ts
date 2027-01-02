/** One-time lessons for useful optional controls, independent of the AI's chosen orders. */
import { buyRule, canTrade, handOrder, hasMarket, howToGet, sellable } from '../market';
import { isExploring } from '../automation';
import { missionAt, orList } from '../missions/model';
import { mayJoinProvince, movesThisTurn, provinceFocuses } from '../provinces';
import { RECURSIVE_AI_PERCENT, canCrossMountains, improvementName, isGrow, isHorseMounted, isNoGoldPlayer, itemKey, itemName, siegeExplained, unitClass } from '../data';
import { defenderAt, siegeTier } from '../combat';
import { dealsOn, eligibleTeamRecipients, FOOD_DEAL_TURNS, roadTo } from '../deals';
import { proposeAction } from '../quickTrade';
import { empireOfPlayer, empireTitle, headNameIfMet } from '../empires';
import { itemCosts, waitingWorks, withThe } from '../resources';
import { coalitionLine, coalitionTarget, DECLARE_AND_JOIN, joinButtonLabel, pactAgainst } from '../rivalWin';
import { canImpose, imposeButtons, isOccupied, ours, settlementFront } from '../limitedWars';
import { payLimits, payPairs } from '../settlementPayment';
import { tombOnAfterOrders } from '../goalCities';
import { airRestingHeal, airState, airTurnsToHeal, reconBlocker } from '../airWing';
import { siegeBlocker, upgradeCheck, upgradePrice } from './UnitImprovements';
import { blockingKinds, chipStockpiles, waitingBuilds } from './SupplyChips';
import { SMALL_COST, amountOf, materialShortage, shortKind } from '../stockpile';
import { cityAdvised, cityNow, pendingSpend } from './productionPurchases';
import { incomingOffers, isThreat, unqueuedTeams } from '../diplomacy';
import { acceptedOrders, pendingAirOrder } from '../orders';
import { refusedAmong, refusedBuild } from './advisorHeld';
import { distance, hexEq, neighbors, tileIndex } from '../hex';
import { altKeyName } from '../platform/altKey';
import { reachTiles } from '../map/reach';
import type { Order, PlayerView, TeamId } from '../types';
import type { AdvisorContext, AdvisorStep, Practice, Suggestion } from './advisorModel';
import { cityFireView, cityFireIsLethal, upgradeSaves } from '../cityFire';

export const DISCOVERY_IDS = ['provinceFocus', 'joinProvince', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'tableView', 'printingPressMap', 'cities', 'diplomacy', 'deals', 'quickTrade', 'foodTrade', 'foodSharing', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'alpinePasses', 'breachWalls', 'harrying', 'coalition', 'waypoints', 'stockpiles', 'works', 'recursiveAiAgain', 'market', 'keepStock', 'marketNews', 'peacePayment'] as const;
/** How much of a resource or good lies unused before the advisor says it can be sold. */
const SPARE = 3 * SMALL_COST;
/** The percent a price moves in a turn before the advisor explains why. */
const NOTABLE_MOVE = 8;
export type DiscoveryId = typeof DISCOVERY_IDS[number];

/** Using a feature is evidence it is known, even if its lesson was never displayed. */
export function discoveriesUsed(orders: readonly Order[]): DiscoveryId[] {
  const used = new Set<DiscoveryId>();
  for (const order of orders) {
    if (order.type === 'SetProvinceFocus') used.add('provinceFocus');
    if (order.type === 'JoinProvince') used.add('joinProvince');
    if (order.type === 'SetAutomation' && order.automation === 'Explore') used.add('autoExplore');
    if (order.type === 'UpgradeSiege') used.add('siege');
    if (order.type === 'MarketSell' || order.type === 'SetSellAbove') used.add('market');
    if (order.type === 'SetStandingBuy') used.add('keepStock');
    if (order.type === 'SetResearch' && order.tech === 'RecursiveAi') used.add('recursiveAiAgain');
    if (order.type === 'SetProduction' && order.item.kind === 'Project' && !isGrow(order.item)) used.add('projects');
    if ((order.type === 'SetProduction' && isGrow(order.item))
      || (order.type === 'SetProductionQueue' && order.queue.some((item) => isGrow(item)))) used.add('egyptGrow');
    if (order.type === 'UpgradeUnit') used.add('modernize');
    if (order.type === 'AirStrike' || order.type === 'AirRecon' || order.type === 'Rebase') used.add('airOperations');
    if (order.type === 'SetAutoFire' && order.enabled) used.add('autoFire');
    if (order.type === 'SleepUnit' && order.until_healed) used.add('heal');
    if (order.type === 'Pillage') used.add('pillage');
    if (order.type === 'PromoteUnit') used.add('promotion');
    if (order.type === 'RenameUnit') used.add('renameVeteran');
    if (order.type === 'MoveUnitPath' && order.stop_on_block) used.add('waypoints');
    if (order.type === 'SetProductionQueue' && order.queue.length > 1) used.add('productionQueue');
    if ((order.type === 'SetProduction' && order.item.kind === 'Improvement')
      || (order.type === 'SetProductionQueue' && order.queue.some((item) => item.kind === 'Improvement'))) used.add('tileImprovements');
    if (order.type === 'DeclareWar' || order.type === 'ProposeTreaty' || order.type === 'ProposeSettlement' || order.type === 'RespondToProposal'
      || order.type === 'WithdrawProposal' || order.type === 'BreakTreaty' || order.type === 'GiveGold') used.add('diplomacy');
    if ((order.type === 'ProposeTreaty' && (order.kind === 'OpenBorders' || (order.gold ?? 0) !== 0 || (order.gold_per_turn ?? 0) !== 0 || (order.food_per_turn ?? 0) !== 0))
      || (order.type === 'BreakTreaty' && order.agreement === 'OpenBorders')) used.add('deals');
    if (order.type === 'ProposeTreaty' && order.food_per_turn) used.add('foodTrade');
    if (order.type === 'ProposeSettlement' && order.concession) used.add('peacePayment');
  }
  // Joining a coalition queues a declaration with an Alliance offer (the race strip's one confirm), or a pledge to the pact.
  if (orders.some((o) => o.type === 'Coalition' && o.join)) used.add('coalition');
  if (orders.some((o) => o.type === 'DeclareWar') && orders.some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance')) used.add('coalition');
  return [...used];
}

/** The first empire you could ask for a payment now: you hold a city of theirs, they have something to pay with, and your terms
 *  can be sent, as an offer, an answer to theirs or an imposed Peace. */
export function paymentFrom(v: PlayerView, orders: readonly Order[]): TeamId | undefined {
  if (!dealsOn(v)) return undefined;
  return v.diplomacy.met?.find((team) => {
    const front = team === v.team ? undefined : settlementFront(v, team), peace = proposeAction(v, team, 'Peace');
    const answered = (o: Order) => o.type === 'RespondToProposal' && v.diplomacy.proposals.some((p) => p.id === o.proposal && p.from === team);
    if (!front || (!front.impose && (!peace || !!peace.blocked_reason)) || !unqueuedTeams(v, [...orders], [team]).length || orders.some(answered)) return false;
    return payPairs(v, front, 'get', []).some((pair) => {
      const limits = payLimits(v, front, pair, [], []);
      return limits.gold > 0 || limits.goldRate > 0 || Object.values(limits.goods).some((g) => g.rate > 0 || g.once > 0);
    });
  });
}

export function discoverySuggestion(ctx: AdvisorContext, seen: readonly string[], skipped: readonly string[], practice: Practice): Suggestion | null {
  const v = ctx.view;
  if (ctx.discoveryTurn === v.turn || v.finished || ctx.techOpen || ctx.placingTile != null || (ctx.mode && ctx.mode !== 'normal')) return null;
  // A refused order stays queued until it is cancelled: nothing comes of it, but it still takes its place.
  const held = ctx.orders;
  ctx = { ...ctx, orders: acceptedOrders(held, ctx.errors), errors: [] };
  const refused = refusedAmong(held, ctx.orders);
  const used = discoveriesUsed(ctx.orders);
  /** This order is already given to the unit, accepted or refused: its button shows it as chosen. */
  const given = (unit: number, type: Order['type']) => held.some((o) => o.type === type && 'unit' in o && o.unit === unit);
  // A newly used feature ends optional teaching for this turn, before the React persistence effect runs.
  if (used.some((id) => !seen.includes(id))) return null;
  const known = new Set([...seen, ...skipped, ...used, ...(ctx.yieldsVisible ? ['mapYields'] : [])]);
  const available = (id: DiscoveryId) => !known.has(id);
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  const click = ctx.touch ? 'Tap' : 'Click';
  const control = (name: Extract<NonNullable<AdvisorStep['target']>, { kind: 'control' }>['name'], value?: string, part?: 'deal'): AdvisorStep['target'] => ({ kind: 'control', name, value, ...(part && { part }) });
  const lesson = (id: DiscoveryId, title: string, why: string, steps: AdvisorStep[], current: number): Suggestion =>
    ({ id, title, why, steps, current, acknowledge: true });
  const safe = (pos: { q: number; r: number }) => !v.units.some((u) => u.military && isThreat(v, u.owner) && distance(pos, u.pos) <= 6);
  const cities = v.cities.filter((c) => c.owner === v.me);
  const cityOrder = (id: number) => ctx.orders.some((o) => 'city' in o && o.city === id && (o.type === 'SetProduction' || o.type === 'SetProductionQueue'));
  // A payment can be asked only while the city is still occupied, so this comes before lessons that can wait.
  const payer = !ctx.selection && !ctx.placingBuild && available('peacePayment') ? paymentFrom(v, held) : undefined;
  if (payer !== undefined) {
    const name = withThe(empireTitle(v, payer));
    return lesson('peacePayment', `Ask ${name} to pay for a city`,
      `${canImpose(v, payer) ? 'When you impose Peace, you' : 'You'} can take Gold and a strategic resource for a city you give back. It brings far fewer conquest points than keeping the city.`,
      [{ instruction: `${click} ${name} in the leader ribbon, then Make a deal, and set the amounts under Payment.`, target: control('rivalRow', String(payer), 'deal') }], 0);
  }
  // The 3D map, once its player has made a first move. Only while it is on screen, so its buttons are too.
  if (!ctx.selection && !ctx.placingBuild && ctx.tableView && v.turn >= 2 && available('tableView')) return lesson('tableView', 'Turn and tilt the map',
    'You can look at the 3D map from above or from the side.',
    [{ instruction: ctx.touch ? 'Tap the buttons under the minimap to turn and tilt the map.' : `Hold ${altKeyName()} and drag the map, or use the buttons under the minimap.`, target: control('tableView') },
      { instruction: `To see the normal view again, ${click.toLowerCase()} Reset view.`, target: control('tableView') }], ctx.tableView === 'moved' ? 1 : 0);
  // Printing Press: once the first 5-tile reveal has landed, point the player to Empire (3D) or Whole map (2D) to read the wider map.
  if (!ctx.selection && !ctx.placingBuild && available('printingPressMap') && v.map_expansion) {
    const step: AdvisorStep = ctx.sections
      ? { instruction: 'Zoom out to read the newly revealed borders, city populations and tile improvements.', target: null }
      : ctx.empireAvailable
        ? { instruction: ctx.touch ? 'Tap Empire (or zoom out) to see the wider map.' : 'Click Empire (or zoom out) to see the wider map.', key: ctx.touch ? undefined : 'M', target: control('empireView') }
        : { instruction: ctx.touch ? 'Tap Whole map (or zoom out) to see the wider map.' : 'Click Whole map (or zoom out) to see the wider map.', key: ctx.touch ? undefined : 'M', target: control('wholeMap') };
    return lesson(
      'printingPressMap',
      'Printing Press expands your map',
      `Your map now reaches ${v.map_expansion.radius} tiles beyond your borders and grows by 1 tile every 5 turns. City populations and tile improvements of met empires stay current even in fog, while enemy units stay hidden.`,
      [step],
      0,
    );
  }
  // A runaway leader: the race panel's strip under its row offers to join the empires already fighting it.
  if (!ctx.selection && !ctx.placingBuild && available('coalition')) {
    const rival = coalitionTarget(v);
    // Only while the strip shows Declare War and join: no War on them queued yet, and some ally has no diplomacy order from
    // you. Only while that button reads so (`joinButtonLabel`): a member, one already pledged or blocked from joining sees
    // Declare War and offer an Alliance there instead, so this lesson waits.
    const joinLabel = !!rival && joinButtonLabel(v, rival.team, unqueuedTeams(v, held, rival.offers.map((o) => o.team)), held) === DECLARE_AND_JOIN;
    if (rival && joinLabel && rival.declare && 'action' in rival.declare && !held.some((o) => o.type === 'DeclareWar' && o.against === rival.team)
      && unqueuedTeams(v, held, rival.offers.map((o) => o.team)).length > 0) {
      const people = headNameIfMet(v, rival.team).replace(/^the /, 'The ');
      return lesson('coalition', `Join the coalition against ${headNameIfMet(v, rival.team)}`,
        `${pactAgainst(v, rival.team)?.conquest != null ? coalitionLine(v, rival) : `${people} are pulling ahead.`} Declare War and join: it declares War on them, offers an Alliance to others already fighting them, and joins the coalition.`,
        [{ instruction: ctx.touch ? `Open the Victory race, then tap ${DECLARE_AND_JOIN}.` : `Click ${DECLARE_AND_JOIN} under their row in the Victory race.`, target: control('coalition') }], 0);
    }
    // Nobody to ally with yet: Join the coalition is a pledge to the pact (rules 97), shown while you may still join.
    const pact = rival ? pactAgainst(v, rival.team) : null;
    if (rival && pact && !pact.members.includes(v.team) && !pact.join_blocked && pact.launched === undefined
      && !held.some((o) => o.type === 'Coalition' || (o.type === 'DeclareWar' && o.against === rival.team))
      && unqueuedTeams(v, held, rival.offers.map((o) => o.team)).length === 0) {
      const people = headNameIfMet(v, rival.team).replace(/^the /, 'The ');
      return lesson('coalition', `Join the coalition against ${headNameIfMet(v, rival.team)}`,
        `${pact.conquest != null ? coalitionLine(v, rival) : `${people} are pulling ahead.`} Joining is free. Members who can declare War do so together when the coalition’s nearby army points match theirs.`,
        [{ instruction: ctx.touch ? 'Open the Victory race, then tap Join the coalition.' : 'Click Join the coalition under their row in the Victory race.', target: control('coalition') }], 0);
    }
  }
  if (!ctx.placingBuild && available('promotion')) {
    const promotable = ctx.selection?.kind === 'unit'
      ? v.units.find((u) => u.owner === v.me && u.id === ctx.selection!.id && u.promotion_choices != null)
      : !ctx.selection
        ? v.units.find((u) => u.owner === v.me && u.promotion_choices != null && u.occupation_lock == null && !given(u.id, 'PromoteUnit'))
        : undefined;
    if (promotable?.promotion_choices && !given(promotable.id, 'PromoteUnit')) {
      const selectedPromotable = ctx.selection?.kind === 'unit' && ctx.selection.id === promotable.id;
      const unitLabel = itemName({ kind: 'Unit', unit: promotable.kind }, faction);
      return lesson(
        'promotion',
        `Promote your ${unitLabel}`,
        `Choose one of two veteran perks for your ${unitLabel}. Promoting is a free action${promotable.occupation_lock != null ? '' : ' — this unit still acts this turn'}.`,
        [
          { instruction: `${click} your ${unitLabel}.`, target: { kind: 'tile', hex: promotable.pos } },
          { instruction: `${click} a perk in the promotion picker.`, target: control('promote') },
        ],
        selectedPromotable ? 1 : 0,
      );
    }
  }
  // The third perk earns the name (the naming ceremony shows it), so the lesson is only for a level 3+ veteran with no name
  // yet (its third perk not taken) that is not being promoted this turn.
  if (!ctx.placingBuild && available('renameVeteran') && ctx.selection?.kind === 'unit') {
    const veteran = v.units.find((u) => u.owner === v.me && u.id === ctx.selection!.id && u.military && (u.level ?? 0) >= 3 && !u.name);
    if (veteran && !given(veteran.id, 'RenameUnit') && !given(veteran.id, 'PromoteUnit')) {
      const unitLabel = itemName({ kind: 'Unit', unit: veteran.kind }, faction);
      return lesson(
        'renameVeteran',
        `Name your veteran ${unitLabel}`,
        'Its third perk earns it a name from its battles. You can also name it yourself now, for free.',
        [{ instruction: `${click} Name unit.`, target: control('renameVeteran') }],
        0,
      );
    }
  }
  if (!ctx.placingBuild && available('pillage')) {
    const { selection } = ctx;
    const pillager = v.units.find((u) => u.owner === v.me && u.pillage != null
      && (!selection || (selection.kind === 'unit' && selection.id === u.id))
      && !ctx.orders.some((o) => 'unit' in o && o.unit === u.id) && !given(u.id, 'Pillage')
      && !cityFireIsLethal(cityFireView(v, ctx.orders), u));
    if (pillager?.pillage) {
      const p = pillager.pillage;
      const imp = improvementName(p.improvement, false);
      const food = p.food;
      const foodCity = food ? v.cities.find((c) => c.id === food.city)?.name ?? 'your nearest city' : '';
      const payout = p.gold
        ? `pays ${p.gold} Gold and stops`
        : food
          ? `pays ${food.food} Food in ${foodCity} and stops`
        : p.heal
          ? `restores up to ${p.heal} health and stops`
          : 'stops';
      const selectedPillager = ctx.selection?.kind === 'unit' && ctx.selection.id === pillager.id;
      return lesson('pillage', `Pillage the enemy ${imp}`,
        `Pillaging an enemy ${imp} ${payout} its tile bonus until repaired.`,
        [
          { instruction: `${click} your ${itemName({ kind: 'Unit', unit: pillager.kind }, faction)}.`, target: { kind: 'tile', hex: pillager.pos } },
          { instruction: `${click} Pillage.`, key: ctx.touch ? undefined : 'Shift+P', target: control('pillage') },
        ],
        selectedPillager ? 1 : 0);
    }
  }
  // The first province: its governor builds alone, and what it puts first is the player's to say.
  const province = !ctx.placingBuild && available('provinceFocus') ? v.provinces?.provinces[0] : undefined;
  const governed = province && cities.find((c) => province.cities.includes(c.id) && !movesThisTurn(held, 'RunByHand', c.id) && safe(c.pos) && (!ctx.selection || (ctx.selection.kind === 'city' && ctx.selection.id === c.id)));
  if (governed) return lesson('provinceFocus', `Guide ${province.name}`,
    `A governor develops this province for you. Choose what comes first: ${orList(provinceFocuses(faction).filter((f) => f !== 'Balanced'))}.`,
    [
      { instruction: `${click} ${governed.name}.`, target: { kind: 'tile', hex: governed.pos } },
      { instruction: `${click} what comes first.`, target: control('provinceFocus') },
    ],
    ctx.selection?.kind === 'city' && ctx.selection.id === governed.id ? 1 : 0);
  // Once a province exists: the cities the player has run since the start may join provinces too.
  const giving = !ctx.placingBuild && available('joinProvince') && cities.find((c) => mayJoinProvince(v, c.id) && c.detail?.resistance === 0 && c.occupation_lock == null && !isOccupied(c)
    && !movesThisTurn(held, 'JoinProvince', c.id) && safe(c.pos) && (!ctx.selection || (ctx.selection.kind === 'city' && ctx.selection.id === c.id)));
  if (giving) return lesson('joinProvince', 'Your own cities can join provinces',
    'A governor then chooses what the city builds. You can take the city back later.',
    [
      { instruction: `${click} ${giving.name}.`, target: { kind: 'tile', hex: giving.pos } },
      { instruction: `${click} the button that names its province, if you want a governor there.`, target: control('joinProvince') },
    ],
    ctx.selection?.kind === 'city' && ctx.selection.id === giving.id ? 1 : 0);
  // The first shortage: an idle city's next build waits for a material, or the open city can't start a build for want of one.
  // An open city with nothing in production still needs its build chosen first.
  const openCity = ctx.selection?.kind === 'city' ? cities.find((c) => c.id === ctx.selection!.id) : undefined;
  const choosing = !!openCity?.detail && !openCity.detail.producing && !cityOrder(openCity.id);
  if (!ctx.placingBuild && !choosing && available('stockpiles')) {
    const spend = pendingSpend(v, ctx.orders, ctx.errors ?? []);
    const short = [...waitingBuilds(v, spend), ...(openCity ? cityNow(v, openCity, spend).detail?.options ?? [] : [])].filter((o) => o.resource_blocker);
    const chip = chipStockpiles(v, spend.forecast(), blockingKinds(v, ctx.errors ?? [], spend)).find((s) => short.some((o) => shortKind(o.resource_blocker!) === s.kind));
    if (chip) {
      const amount = Math.min(...short.filter((o) => shortKind(o.resource_blocker!) === chip.kind).map((o) => amountOf(itemCosts(v, o.item), chip.kind)));
      const trade = canTrade(v, chip.kind);
      return lesson('stockpiles', `You need more ${chip.kind}`,
        `A build here costs ${amount} ${chip.kind}, once. Save up, ${howToGet(v, chip.kind) ? `or ${howToGet(v, chip.kind)}` : 'then build'}.`,
        [{ instruction: `${click} ${chip.kind} to see where it comes from${trade ? ', and to buy more' : ''}.`, target: control('stockpile', chip.kind) },
          ...(trade ? [{ instruction: `${click} Buy ${chip.kind}.`, target: control('marketBuy', chip.kind) }] : [])],
        trade && ctx.openChip === chip.kind ? 1 : 0);
    }
  }
  // The first works that stop for want of a material: they use some every turn, not only when they are built.
  if (!ctx.placingBuild && !ctx.selection && available('works') && v.stockpiles?.some((s) => s.works)) {
    const stock = pendingSpend(v, ctx.orders, ctx.errors ?? []).forecast();
    const stopped = stock.find((s) => s.works?.waits_for && waitingWorks(s, faction, stock)), kind = stopped?.works?.waits_for;
    if (kind) {
      const how = howToGet(v, kind), trade = canTrade(v, kind);
      return lesson('works', `You need ${kind} to make ${stopped.kind}`,
        `${waitingWorks(stopped, faction, stock)}. ${stopped.works!.standing - stopped.works!.running === 1 ? 'It starts' : 'They start'} again when there is enough.${how ? ` You can ${how}.` : ''}`,
        [{ instruction: `${click} ${kind} to see where it comes from${trade ? ', and to buy more' : ''}.`, target: control('stockpile', kind) },
          ...(trade ? [{ instruction: `${click} Buy ${kind}.`, target: control('marketBuy', kind) }] : [])],
        trade && ctx.openChip === kind ? 1 : 0);
    }
  }
  // A works is short of what you have bought before: a rule can do the buying.
  if (!ctx.placingBuild && !ctx.selection && available('keepStock') && v.stockpiles) {
    const short = pendingSpend(v, ctx.orders, ctx.errors ?? []).forecast().map((s) => s.works?.waits_for).find((kind) => kind && canTrade(v, kind)
      && v.market!.some((m) => m.kind === kind && !buyRule(m, acceptedOrders(ctx.orders, ctx.errors)) && m.news?.some((n) => n.trades.some(([who, amount]) => who === v.me && amount > 0))));
    if (short) return lesson('keepStock', `Keep ${short} in stock`,
      `You are short of ${short} again. The world market can buy it for you every turn, while the price is low enough.`,
      [{ instruction: `${click} ${short}.`, target: control('stockpile', short) },
        { instruction: `${click} Buy ${short}. Check Keep a stock, then set your stock and price limits.`, target: control('marketBuy', short) }],
      ctx.openChip === short ? 1 : 0);
  }
  // Another empire moved a price enough to notice: why prices change, and where to read it.
  if (!ctx.placingBuild && !ctx.selection && available('marketNews')) {
    const moved = (v.market ?? []).filter((m) => canTrade(v, m.kind)).flatMap((m) => {
      const n = m.news?.[0], most = n && [...n.trades].sort((a, b) => Math.abs(b[1]) - Math.abs(a[1]))[0];
      return n && most && most[0] !== v.me && most[0] !== null && n.turn === v.turn - 1 && Math.abs(n.to - n.from) * 100 >= n.from * NOTABLE_MOVE && most[1] > 0 === n.to > n.from
        ? [{ kind: m.kind, who: empireOfPlayer(v, most[0]), amount: most[1], rose: n.to > n.from }] : [];
    })[0];
    if (moved) return lesson('marketNews', `Why ${moved.kind} got ${moved.rose ? 'dearer' : 'cheaper'}`,
      `${moved.who} ${moved.amount > 0 ? 'bought' : 'sold'} ${Math.abs(moved.amount)} ${moved.kind}. Buying raises prices and selling lowers them.`,
      [ctx.sections ? { instruction: 'Open Trade in the panel, then News.', target: control('panelNews') }
        : { instruction: `Open Rivals in the leader ribbon, ${click.toLowerCase()} Diplomacy, then open Trade and News.`, target: control('diplomacy') }], 0);
  }
  // A pile nothing waits for, so the world market pays Gold for it.
  if (!ctx.placingBuild && !ctx.selection && available('market')) {
    // Nor what any city's build is short of: the stockpiles lesson may have just said to get more.
    const spend = pendingSpend(v, ctx.orders, ctx.errors ?? []);
    const waits = [...waitingBuilds(v, spend), ...cities.flatMap((c) => cityNow(v, c, spend).detail?.options ?? [])].flatMap((o) => (o.resource_blocker ? [shortKind(o.resource_blocker)] : []));
    // Nor what Recursive AI again takes.
    const chips = v.research.again?.gain ? v.research.again.microchips : 0;
    // Nor what a build on offer costs.
    const offered = cities.flatMap((c) => c.detail?.options ?? []).map((o) => itemCosts(v, o.item));
    const spare = (v.market ?? []).filter((m) => canTrade(v, m.kind) && !m.standing && !handOrder(held, m.kind) && m.sell_price >= 100 && !waits.includes(m.kind))
      .map((m) => ({ kind: m.kind, n: sellable(v, ctx.orders, ctx.errors ?? [], m) - Math.max(m.kind === 'Microchips' ? chips : 0, ...offered.map((costs) => amountOf(costs, m.kind))) }))
      .filter((s) => s.n >= SPARE).sort((a, b) => b.n - a.n)[0];
    if (spare) return lesson('market', `Sell extra ${spare.kind}`,
      `You have ${spare.n} ${spare.kind} you may not need. You can sell it for Gold at the world market.`,
      [{ instruction: `${click} ${spare.kind}.`, target: control('stockpile', spare.kind) },
        { instruction: `${click} Sell ${spare.kind}.`, target: control('marketSell', spare.kind) }],
      ctx.openChip === spare.kind ? 1 : 0);
  }
  // Every technology is known and there are chips to spare after this turn's orders: Science has one more use.
  const again = v.research.again;
  if (!ctx.placingBuild && !ctx.selection && available('recursiveAiAgain') && again && !again.under_way && again.gain > 0 && again.turns !== null
    && !materialShortage(pendingSpend(v, ctx.orders, ctx.errors ?? []).spare(), [{ kind: 'Microchips', amount: again.microchips }])) {
    return lesson('recursiveAiAgain', 'Research Recursive AI again',
      `Each time adds ${RECURSIVE_AI_PERCENT}% ${faction === 'Egypt' ? 'to the progress Food makes on builds' : 'Production in every city'}. It costs ${again.microchips} Microchips and all your Science until it is done.`,
      [{ instruction: `${click} Research at the top to compare it with your other choices.`, target: control('research') }], 0);
  }
  if (!ctx.placingBuild && faction === 'Egypt' && available('egyptGrow') && v.turn >= 4 && !tombOnAfterOrders(v, ctx.orders)) {
    const egyptCity = cities.find((c) => {
      const d = c.detail;
      if (!d || d.colony || c.population > 2 || d.resistance > 0 || c.occupation_lock != null || isOccupied(c)) return false;
      if (d.attacked_last_turn || d.heal_blocked || d.walls_blocked || !safe(c.pos)) return false;
      if (cityOrder(c.id) || isGrow(refusedBuild(refused, c.id))) return false;
      // A Grow project picked by hand would hold up the city's mission.
      if (missionAt(v, c.id, ctx.orders)) return false;
      if (!d.producing || isGrow(d.producing)) return false;
      if (d.turns_to_grow != null || d.yields.total.food - 2 * c.population > 0) return false;
      const growOpt = d.options.find((o) => isGrow(o.item) && !o.resource_blocker);
      if (!growOpt) return false;
      if (growOpt.yields && growOpt.yields.total.food - 2 * c.population <= 0) return false;
      return !ctx.selection || (ctx.selection.kind === 'city' && ctx.selection.id === c.id);
    });
    if (egyptCity) return lesson('egyptGrow', `Grow ${egyptCity.name}`,
      'An Egyptian city puts its surplus Food into what it builds. Switch it to Grow when you want more population and tiles.',
      [
        { instruction: `${click} ${egyptCity.name}.`, target: { kind: 'tile', hex: egyptCity.pos } },
        { instruction: `${click} Grow instead.`, target: control('egyptGrow') },
      ],
      ctx.selection?.kind === 'city' && ctx.selection.id === egyptCity.id ? 1 : 0);
  }
  const city = ctx.selection?.kind === 'city' ? cities.find((c) => c.id === ctx.selection!.id) : undefined;
  if (ctx.placingBuild) return null;
  if (city?.detail && !city.detail.colony && city.detail.resistance === 0 && city.occupation_lock == null && !isOccupied(city) && !cityOrder(city.id) && safe(city.pos)) {
    // What this turn's orders leave enough for, without the build a refused order already holds.
    const d = cityAdvised(v, city, pendingSpend(v, ctx.orders, ctx.errors ?? [])).detail!, chosen = refusedBuild(refused, city.id);
    const options = d.options.filter((o) => !chosen || itemKey(o.item) !== itemKey(chosen));
    const improvement = options.find((o) => o.item.kind === 'Improvement' && o.turns >= 0 && !o.resource_blocker);
    if (available('tileImprovements') && !d.producing && improvement) {
      const verb = improvement.improvement?.repair ? 'Repair' : 'Build';
      return lesson('tileImprovements', 'Improve your tiles',
        'Improving a tile adds +1 to its yields. A bonus resource gives more.',
        [{ instruction: `${click} ${verb} ${itemName(improvement.item, faction)}.`, target: control('build', itemKey(improvement.item)) }], 0);
    }
    const goldProject = options.find((o) => o.item.kind === 'Project' && o.item.project === 'Gold');
    const economicBuild = options.some((o) => (o.item.kind === 'Building' || o.item.kind === 'Wonder' || o.item.kind === 'Improvement') && !o.resource_blocker && o.turns >= 0);
    if (available('projects') && !d.producing && !economicBuild && goldProject) return lesson('projects', 'Keep an idle city earning',
      'Projects earn a yield every turn instead of finishing a building. They keep running until you choose something else.',
      [{ instruction: `${click} Run ${itemName(goldProject.item, faction)}.`, target: control('build', itemKey(goldProject.item)) }], 0);
    // Shift+click on a Gold, Science or Food project runs it rather than queueing it, so the lesson names a build or Grow.
    // Behind a refused build it would wait for nothing.
    const next = !chosen && options.find((o) => o.turns >= 0 && !o.resource_blocker && !(o.item.kind === 'Project' && !isGrow(o.item)) && itemKey(o.item) !== (d.producing ? itemKey(d.producing) : ''));
    if (available('productionQueue') && d.producing && d.producing.kind !== 'Project' && (d.production_queue?.length ?? 0) <= 1 && next) return lesson('productionQueue', 'Plan the next build',
      'Queue a build to start it automatically after the current one finishes.',
      [{ instruction: ctx.touch ? `Tap + Queue beside ${itemName(next.item, faction)}.` : ctx.touchQueue ? `Click + Queue beside ${itemName(next.item, faction)}.` : `Hold Shift and click Build on ${itemName(next.item, faction)} to add it to the queue.`, target: control('queueBuild', itemKey(next.item)) }], 0);
  }
  if (!ctx.selection && !ctx.touch && cities.length >= 3 && v.turn >= 20 && available('cities')) return lesson('cities', 'Manage your cities together',
    'Cities compares population, income and builds, and shows each province with what it puts first.',
    [{ instruction: 'Click Cities at the top.', key: 'C', target: control('cities') }], 0);
  if (!ctx.selection && ctx.canPing && v.turn >= 3 && available('teamPing')) return lesson('teamPing', 'Mark a place for your teammate',
    'Ping marks a tile for your human teammates until the turn ends.',
    // Once Ping is armed its button reads Cancel ping: the ring leaves it, and the step names the map tap.
    [{ instruction: `${click} Ping, then a tile on the map.`, key: ctx.touch ? undefined : 'P', target: control('ping') },
      { instruction: `${click} a tile on the map.`, target: null }], ctx.pingArmed ? 1 : 0);
  if (!ctx.selection && available('foodSharing')) {
    const sharing = cities.find((c) => c.detail?.shared_food && !c.detail.capital_supply && safe(c.pos));
    if (sharing) return lesson('foodSharing', 'Roads carry Food',
      'Cities linked by road automatically share half their surplus Food. Railways and Refrigeration boost deliveries.',
      [{ instruction: `${click} ${sharing.name} to check its Food.`, target: { kind: 'tile', hex: sharing.pos } }], 0);
  }
  const teamHasNoGold = (team: number) => v.players.some((p) => p.team === team && p.alive && isNoGoldPlayer(v, p.id));
  const metRival = v.diplomacy?.met?.find((team) =>
    team !== v.team && v.players.some((p) => p.team === team && p.alive));
  if (!ctx.selection && metRival != null && available('diplomacy')) {
    const rivalName = withThe(empireTitle(v, metRival));
    const noGold = isNoGoldPlayer(v) || teamHasNoGold(metRival);
    const why = dealsOn(v)
      ? (noGold || !roadTo(v, metRival)
          ? 'Open Diplomacy to check relations, offer Peace, Open Borders or an Alliance, or declare War.'
          : 'Open Diplomacy to check relations, offer Peace or an Alliance, trade Gold or Open Borders, or declare War.')
      : 'Open Diplomacy to check relations, offer Peace or an Alliance, or declare War.';
    const instruction = ctx.touch
      ? `Tap ${rivalName} in the leader ribbon to open Diplomacy.`
      : `Click ${rivalName} in the leader ribbon to open Diplomacy.`;
    return lesson('diplomacy', `Talk to ${rivalName}`, why, [{ instruction, target: control('rivalRow', String(metRival)) }], 0);
  }
  if (!ctx.selection && dealsOn(v) && !available('diplomacy') && (available('deals') || available('foodTrade'))) {
    const dealKindsFor = (team: number) => (['OpenBorders', 'Peace', 'Alliance'] as const)
      .filter((k) => { const a = proposeAction(v, team, k); return !!a && !a.blocked_reason; });
    // The engine omits empty Trade actions. Ask the deal table about the same offer it would open.
    // An empire whose own offer waits is answered first: a new offer would end theirs.
    // An order to them, refused or not, takes the place of a new one.
    const offering = new Set([...incomingOffers(v).map((p) => p.from), ...(v.diplomacy.met ?? []).filter((team) => !unqueuedTeams(v, held, [team]).length)]);
    const foodRival = available('foodTrade') && v.diplomacy.exportable_food?.length ? v.diplomacy.met?.find((team) => {
      const trade = proposeAction(v, team, 'Trade');
      return !offering.has(team) && trade && !trade.blocked_reason && eligibleTeamRecipients(v, team).some((p) =>
        v.diplomacy.exportable_food?.some(([id, amount]) => id === p.id && amount > 0));
    }) : undefined;
    const dealRival = foodRival ?? (available('deals') ? v.diplomacy.met?.find((team) =>
      team !== v.team && !offering.has(team) && v.players.some((p) => p.team === team && p.alive) && dealKindsFor(team).length > 0) : undefined);
    if (dealRival != null) {
      const rivalName = withThe(empireTitle(v, dealRival));
      const peaceOnly = dealKindsFor(dealRival).every((k) => k === 'Peace');
      const members = v.players.filter((p) => p.team === dealRival && p.alive);
      const canQuote = !!ctx.canSuggestDeal && members.length > 0 && members.every((p) => !p.is_human);
      const noGold = isNoGoldPlayer(v) || teamHasNoGold(dealRival);
      const instruction = ctx.touch
        ? `Tap ${rivalName} in the leader ribbon, then Make a deal.`
        : `Click ${rivalName} in the leader ribbon, then Make a deal.`;
      const steps = [{ instruction, target: control('rivalRow', String(dealRival), 'deal') }];
      if (foodRival != null) return lesson('foodTrade', `Trade Food with ${rivalName}`,
        `Take any treaty off the table, then add Food a turn under You give to offer surplus Food for ${FOOD_DEAL_TURNS} turns. Deliveries pause if the road is cut.`, steps, 0);
      const why = !roadTo(v, dealRival) && !peaceOnly
        ? 'You can offer a treaty without a road. Trade needs a road that avoids enemy territory.'
        : peaceOnly && canImpose(v, dealRival) ? `Choose which cities to keep, then select ${imposeButtons(v, dealRival)}.`
        : peaceOnly && settlementFront(v, dealRival) ? (settlementFront(v, dealRival)!.cities ?? []).some((c) => c.holder !== c.legal && ours(v, c.holder))
          ? 'Offer Peace and choose who keeps each city. You can ask for payment for one you give back.'
          : 'Offer Peace and choose who keeps each city. You can pay to get one back.'
        : noGold
        ? (peaceOnly ? 'Offer Peace in Diplomacy.' : 'Offer a treaty or trade materials in Diplomacy.')
        : canQuote
        ? (peaceOnly
            ? 'Offer Peace, with Gold if you like. If you can pay their price, What would it take? fills it in.'
            : 'Offer Open Borders or an Alliance, with Gold if you like. If you can pay their price, What would it take? fills it in.')
        : peaceOnly ? 'Offer Peace, with a single Gold payment if you like.' : 'Offer a treaty with Gold or Gold a turn on either side.';
      return lesson('deals', `Negotiate deals with ${rivalName}`, why, steps, 0);
    }
  }
  if (!ctx.selection && dealsOn(v) && !!ctx.canSuggestDeal && !available('diplomacy') && !available('deals') && available('quickTrade')) {
    const aiDealRivals = (v.diplomacy?.met ?? []).filter((team) => {
      if (team === v.team) return false;
      const members = v.players.filter((p) => p.team === team && p.alive);
      if (members.length === 0 || !members.every((p) => !p.is_human)) return false;
      return (v.diplomacy?.actions ?? []).some((a) => !a.blocked_reason && a.order.type === 'ProposeTreaty' && a.order.to === team
        && (a.order.kind === 'OpenBorders' || a.order.kind === 'Peace' || a.order.kind === 'Alliance'));
    });
    // Prices are compared in Trade. That needs a market, and a material to open there.
    if (aiDealRivals.length >= 2 && hasMarket(v) && v.market!.some((m) => !m.blocked)) return lesson('quickTrade', 'Compare prices in Trade', 'Choose a material to compare the market’s price with what each empire pays or asks.',
      [ctx.sections ? { instruction: 'Open Trade in the panel, then choose a material.', target: control('panelTrade') }
        : { instruction: `Open Rivals in the leader ribbon, ${click.toLowerCase()} Diplomacy, then open Trade and choose a material.`, target: control('diplomacy') }], 0);
  }
  // Its button is off the screen while a city is open, so it comes with nothing selected, after the lessons about rivals.
  if (!ctx.selection && v.turn >= 12 && !ctx.sections && available('mapYields') && cities.length && cities.every((c) => safe(c.pos))) return lesson('mapYields', 'See what each tile yields',
    'The Yields overlay shows Food, Production, Gold and Science directly on explored tiles.',
    [{ instruction: ctx.touch ? 'Turn on Yields above the minimap.' : 'Turn on Yields above the minimap, or press Y.', target: control('mapYields') }], 0);
  // A damaged aircraft with nothing to strike: teach Heal before Recon, since any order (Recon too) stops that turn's healing.
  if (ctx.selection?.kind === 'air' && available('airHeal')) {
    const plane = v.aircraft?.find((p) => p.id === ctx.selection!.id && p.owner === v.me);
    const base = plane && cities.find((c) => c.id === plane.city);
    const heal = plane ? airRestingHeal(plane, ctx.orders)?.total ?? 0 : 0;
    const turns = plane ? airTurnsToHeal(plane, ctx.orders) : null;
    const state = plane && base ? airState(v, base, plane, ctx.orders, ctx.local?.airHeld?.[v.me]) : null;
    if (plane && turns && heal > 0 && state && (state.kind === 'guard' || state.kind === 'idle') && !state.healing && state.targets === 0
      && !pendingAirOrder(held, plane.id)) {
      return lesson('airHeal', 'Rest a damaged aircraft',
        `It heals ${heal} health a turn while it rests in its hangar: full in ${turns} ${turns === 1 ? 'turn' : 'turns'}.`,
        [{ instruction: `${click} Heal to rest it until full.`, key: ctx.touch ? undefined : 'H', target: control('heal') }], 0);
    }
  }
  if (ctx.selection?.kind === 'air' && available('airOperations')) {
    const plane = v.aircraft?.find((p) => p.id === ctx.selection!.id && p.owner === v.me);
    const base = plane && cities.find((c) => c.id === plane.city);
    if (plane && base && !pendingAirOrder(held, plane.id) && !reconBlocker(v, base, plane, ctx.orders)) {
      return lesson('airOperations', 'Use your aircraft',
        'Aircraft can scout, strike or move between city hangars. Each aircraft gets one order per turn.',
        [{ instruction: `${click} Recon… to choose a tile to scout.`, key: ctx.touch ? undefined : 'A', target: control('airRecon') }], 0);
    }
  }
  const unit = ctx.selection?.kind === 'unit' ? v.units.find((u) => u.owner === v.me && u.id === ctx.selection!.id)
    : !ctx.selection ? v.units.find((u) => u.owner === v.me && u.kind === 'Scout' && !u.exit_path && !u.goto && !u.standing_order && !isExploring(u, ctx.orders)) : undefined;
  if (!unit || unit.exit_path) return null;
  const selected = ctx.selection?.kind === 'unit' && ctx.selection.id === unit.id;
  const openingScout = v.turn === 1 && unit.kind === 'Scout';
  const riversAvailable = selected && available('rivers');
  if (ctx.orders.some((o) => 'unit' in o && o.unit === unit.id)) {
    // The opening Scout gets its move instruction first. Only its accepted move opens the river lesson this turn.
    const moveQueued = openingScout && ctx.orders.some((o) =>
      (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === unit.id);
    return moveQueued && riversAvailable ? riversLesson(v, unit, ctx.touch) : null;
  }
  if (selected && !openingScout && available('alpinePasses') && !unit.occupation_lock && canCrossMountains(v)) {
    const peak = neighbors(unit.pos).find((h) => v.tiles[tileIndex(h, v.width, v.height)]?.terrain === 'Mountains');
    if (peak) return lesson('alpinePasses', 'Cross the Mountains',
      'Swiss units cross Mountains like Hills. Enemy armies can attack from the next tile, but only Swiss units can enter and capture a Settler there.',
      [{ instruction: ctx.touch ? 'Press and hold the Mountain to see the movement cost.' : 'Hover over the Mountain to see the movement cost.', target: { kind: 'tile', hex: peak } }], 0);
  }
  const unitSteps = (instruction: string, name: 'explore' | 'heal' | 'autoFire', key: string): AdvisorStep[] => [
    { instruction: `${click} your ${itemName({ kind: 'Unit', unit: unit.kind }, faction)}.`, target: { kind: 'tile', hex: unit.pos } },
    { instruction: `${click} ${instruction}.`, key: ctx.touch ? undefined : key, target: control(name) },
  ];
  // A unit walled-city fire destroys before anyone moves is offered no Upgrade or Siege (its card has none, #1632),
  // unless the upgrade itself saves it (it lands before the shot).
  if (selected && available('modernize') && !given(unit.id, 'UpgradeUnit')) {
    const balance = pendingSpend(v, ctx.orders, ctx.errors ?? []).available({ type: 'UpgradeUnit', unit: unit.id }, ctx.orders.length);
    const upgrade = upgradeCheck(unit, v, balance.gold, balance.stock);
    const liveTarget = upgrade && !upgrade.blocker && upgrade.cost != null ? upgrade.to : null;
    if (upgrade && !upgrade.blocker && upgrade.cost != null && (!cityFireIsLethal(cityFireView(v, ctx.orders), unit) || upgradeSaves(cityFireView(v, ctx.orders), unit, liveTarget))) {
      const priceText = upgradePrice(v, upgrade);
      return lesson('modernize', 'Upgrade your experienced units',
        `Upgrade this unit to ${itemName({ kind: 'Unit', unit: upgrade.to }, faction)} ${priceText}. It keeps its promotions.`,
        [{ instruction: `${click} Upgrade to ${itemName({ kind: 'Unit', unit: upgrade.to }, faction)}.`, key: ctx.touch ? undefined : 'U', target: control('upgrade') }], 0);
    }
  }
  if (selected && available('siege') && unit.siege_offer && !given(unit.id, 'UpgradeSiege') && !cityFireIsLethal(cityFireView(v, ctx.orders), unit)) {
    const balance = pendingSpend(v, ctx.orders, ctx.errors ?? []).available({ type: 'UpgradeSiege', unit: unit.id }, ctx.orders.length);
    if (!siegeBlocker(unit, v, balance.gold, balance.stock)) return lesson('siege', 'Equip Siege',
      siegeExplained(Math.max(1, siegeTier(v.research.known))),
      [{ instruction: `${click} Siege.`, target: control('siege') }], 0);
  }
  if (selected && available('harrying') && isHorseMounted(unit.kind) && unit.occupation_lock == null) {
    const reach = reachTiles(v, unit);
    const target = v.units.find((e) => {
      if (e.hp <= 0 || !isThreat(v, e.owner)) return false;
      // Skip melee-line targets (anti-mounted counter bonus) so Harrying never advises charging spearmen (#1542).
      if (unitClass(e.kind) === 'Melee') return false;
      const idx = tileIndex(e.pos, v.width, v.height);
      if (idx < 0 || !v.tiles[idx]?.visible || !reach.has(idx)) return false;
      // An order onto a city tile attacks the city, whatever its health (#4642).
      if (v.cities.some((c) => hexEq(c.pos, e.pos))) return false;
      // Check the escort itself so the civilian cannot bypass the Spearman exclusion.
      if (!e.military && defenderAt(v, e.pos).unit?.military) return false;
      const f = ctx.forecast?.(unit.id, e.pos, 'Melee');
      // When the forecast is available, only advise favourable or even trades (never a losing charge).
      if (f && f.expected_damage_to_defender < f.expected_damage_to_attacker) return false;
      return true;
    });
    if (target) {
      const targetName = itemName({ kind: 'Unit', unit: target.kind }, v.players.find((p) => p.id === target.owner)?.faction);
      return lesson(
        'harrying',
        'Harrying overtakes fleeing enemies',
        'Mounted charges pursue a reachable enemy past normal moves if it retreats this turn.',
        [{
          instruction: ctx.touch
            ? `Tap the ${targetName}, then tap it again to charge.`
            : `Right-click the ${targetName} to charge.`,
          target: { kind: 'tile', hex: target.pos },
        }],
        0,
      );
    }
  }
  if (selected && available('heal') && !given(unit.id, 'SleepUnit') && unit.hp < 100 && (unit.resting_heal?.total ?? 0) > 0 && unit.standing_order !== 'Heal' && !isExploring(unit, ctx.orders) && safe(unit.pos)
    // Walled-city fire that destroys the unit before anyone moves: resting saves nothing.
    && !cityFireIsLethal(cityFireView(v, ctx.orders), unit)) {
    return lesson('heal', 'Rest until healed', 'This unit asks for orders at full health, when closed borders stop healing, or when a new enemy arrives.', unitSteps('Heal', 'heal', 'H'), 1);
  }
  if (selected && available('autoFire') && !given(unit.id, 'SetAutoFire') && unit.ranged > 0 && unit.occupation_lock == null && unit.standing_order !== 'AutoFire'
    && cities.some((c) => hexEq(c.pos, unit.pos))) return lesson('autoFire', 'Let this unit guard its city',
    'Auto-fire holds this city and shoots enemies in range each turn. It never moves or declares War.', unitSteps('Auto-fire from city', 'autoFire', 'V'), 1);
  // Waypoints: a mouse player's military unit at the front, beside a friend, with an enemy in sight.
  if (selected && !ctx.touch && available('waypoints') && unit.military && unit.max_moves > 0 && unit.occupation_lock == null
    && v.units.some((f) => f.id !== unit.id && f.owner === v.me && f.military && distance(f.pos, unit.pos) === 1)
    && v.units.some((e) => e.military && isThreat(v, e.owner) && distance(e.pos, unit.pos) <= 4)) {
    return lesson('waypoints', 'Choose the exact route',
      'With stops, a unit keeps to your exact route. If something blocks it, it waits rather than going round.',
      [{ instruction: 'Hold Shift and right-click tiles to add stops. On a trackpad, hold Shift and click with two fingers.', target: null }], 0);
  }
  if (available('autoExplore') && !given(unit.id, 'SetAutomation') && !(practice.explore && practice.explore > 0) && v.turn >= 5 && unit.kind === 'Scout'
    && unit.hp >= 80 && unit.occupation_lock == null && !unit.goto && !unit.standing_order && !isExploring(unit, ctx.orders)
    && safe(unit.pos) && v.tiles.some((t) => !t.explored)) return lesson('autoExplore', 'Let your Scout explore',
    'Auto-explore finds reachable land and ruins while avoiding known threats. Give a manual order to take control.', unitSteps('Auto-explore', 'explore', 'E'), selected ? 1 : 0);
  return riversAvailable && !openingScout ? riversLesson(v, unit, ctx.touch) : null;
}

function riversLesson(v: PlayerView, unit: PlayerView['units'][number], touch: boolean): Suggestion | null {
  const isPassableRiverLand = (t: PlayerView['tiles'][number] | undefined) =>
    !!t && t.explored && (t.river ?? 0) !== 0 && t.terrain != null
    && t.terrain !== 'Ocean' && t.terrain !== 'Coast' && t.terrain !== 'Mountains' && !t.landmark;
  let riverHex: { q: number; r: number } | null = null;
  if (unit.kind === 'Settler') {
    let bestDist = Infinity;
    for (let dr = -5; dr <= 5; dr++) {
      for (let dq = -5; dq <= 5; dq++) {
        const h = { q: unit.pos.q + dq, r: unit.pos.r + dr };
        const d = distance(unit.pos, h);
        if (d > 5 || d >= bestDist) continue;
        const idx = tileIndex(h, v.width, v.height);
        if (idx >= 0 && isPassableRiverLand(v.tiles[idx])) {
          bestDist = d;
          riverHex = h;
        }
      }
    }
  } else if (unit.military) {
    const idx = tileIndex(unit.pos, v.width, v.height);
    if (idx >= 0 && isPassableRiverLand(v.tiles[idx])) {
      riverHex = unit.pos;
    }
  }
  if (!riverHex) return null;
  const inspect = unit.kind === 'Settler'
    ? (touch
        ? 'Tap the highlighted river tile to compare its settlement yields.'
        : 'Hover over the highlighted river tile to compare its settlement yields.')
    : (touch
        ? 'Press and hold the river tile to see its yields and crossing rules.'
        : 'Hover over the river tile to inspect its yields and crossing rules.');
  return {
    id: 'rivers',
    title: 'Use rivers to your advantage',
    why: 'River land gives +1 Food (+2 for a city). Crossing costs +1 move (roads on both sides remove it) and weakens melee attacks.',
    steps: [{ instruction: inspect, target: { kind: 'tile', hex: riverHex } }],
    current: 0,
    acknowledge: true,
  };
}
