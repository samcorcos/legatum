// The unit card's orders and status, worked out once for every surface that shows a unit (the desktop card, the
// old phone sheet and the phone tray), so they never disagree about what a unit can do.
import { coarsePointer } from './useCoarsePointer';
import { isBarbarian } from '../barbarians';
import { atWar, barbariansSpareMe, canEnter, queuedWarTeams, withQueuedWars } from '../diplomacy';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerView, UnitView } from '../types';
import { hexEq, tileIndex } from '../hex';
import { comingTurnMoves, moveBonusSource } from '../path';
import { cityFireIsLethal, unitCityFireText, upgradeSaves } from '../cityFire';
import { hasRangedShot } from '../rangedTargets';
import { canAutoExplore, attacksInMelee, UNIT_STATS, itemName } from '../data';
import { canUnitFortify, describeOrder, errorsWhere, orderUnit, pendingPromoteOrder, pendingRenameOrder, pendingUnitOrder, sleepOrderText } from '../orders';
import { healBlocker, healForecast } from '../commands';
import { playerInk } from '../theme';
import { placeName } from '../empires';
import { isExploring } from '../automation';
import { campaignOf } from '../campaigns';
import { campaignAction } from './Campaigns';
import { useConnectionOver, useUnitCardLeads } from './turnLead';
import { useAdvisor } from './advisorModel';
import { strengthBonus } from '../promotion';
import { attackableEnemies } from '../map/unitEra';
import { foundCityUnitBlocker, isFounderCandidate, isReadyFounder, settlementSite } from '../settlement';
import { coloniaFoundLabel, isColoniaFounder } from '../goalCities';
import { siegeBlocker, upgradeCheck } from './UnitImprovements';
import { pendingSpend } from './productionPurchases';
import { pendingRetire, retireEntry } from '../goalActions';
import { greatDeedOpen } from '../missions/model';

/** The unit card's one primary order. The phone's short sheet and the full card both ask this, so they never disagree. */
export type UnitLead = 'promote' | 'upgrade' | 'siege' | 'explore' | 'found' | 'move' | 'ranged' | null;
export function unitLead(o: { leads: boolean; scout: boolean; roleAction: boolean; canFound: boolean; coloniaHere: boolean;
  improvePrimary: 'upgrade' | 'siege' | null; movePrimary: boolean; canExplore: boolean; locked: boolean; promote?: boolean; preferShot?: boolean; moveLessonTile?: boolean }): UnitLead {
  // A Roman veteran on a Colonia site founds it whatever else the turn asks.
  if (o.coloniaHere) return 'found';
  // A promotion waiting to be chosen is free and is this unit's own: the phone's short sheet leads with it.
  // The full card shows the promotion choices themselves above its orders, so its primary stays the move.
  if (o.promote) return 'promote';
  if (!o.leads) return null;
  if (o.improvePrimary && !o.roleAction) return o.improvePrimary;
  if (o.scout) return o.canExplore && !o.locked && !o.moveLessonTile ? 'explore' : null;
  if (o.roleAction) return o.canFound ? 'found' : null;
  if (!o.movePrimary || o.locked) return null;
  return o.preferShot ? 'ranged' : 'move';
}

/** Whether this Roman veteran founds the Colonia Victrix where he stands (core `goals::known_colonia_site`, through the settle site), cached per view. */
const coloniaCache = new WeakMap<PlayerView, Map<number, boolean>>();
function coloniaSiteHere(view: PlayerView, unit: UnitView): boolean {
  if (!isColoniaFounder(view, unit.id)) return false;
  let byUnit = coloniaCache.get(view);
  if (!byUnit) coloniaCache.set(view, byUnit = new Map());
  if (!byUnit.has(unit.id)) byUnit.set(unit.id, !!settlementSite(view, unit, unit.pos, [])?.colonia);
  return byUnit.get(unit.id)!;
}

/** Everything a unit card needs to know about one unit this turn. `peek` is a phone's short form (it leads with a waiting promotion). */
export function useUnitCard(unit: UnitView, view: PlayerView, peek = false) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const leads = useUnitCardLeads();
  // The orders that lead whatever else the turn asks (a promotion, a Colonia, a doomed unit's last ones) keep their place but lose the fill.
  const quiet = useConnectionOver();
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const mode = useGame((s) => s.mode);
  const observerActive = useGame(isReadOnlyObserver);
  const mine = !observerActive && unit.owner === view.me;
  // The game is decided (or we are in Observer Mode): the map stays open to look around, but no unit awaits orders and none can be given.
  const over = view.finished || observerActive;
  // The map's strength chips need a key while they show (canvas marks have no hover).
  const strengthTargets = mine && !over && unit.military ? attackableEnemies(view, unit) : [];
  const strengthKey = strengthTargets.length > 0;
  const barbarianStrengthKey = barbariansSpareMe(view) && strengthTargets.some((u) => isBarbarian(u.owner));
  const onlyBarbarianStrength = barbarianStrengthKey && strengthTargets.every((u) => isBarbarian(u.owner));
  const unitTile = view.tiles[tileIndex(unit.pos, view.width, view.height)];
  const onWater = unitTile?.terrain === 'Coast';
  const ground = unitTile?.terrain;
  const canFortify = canUnitFortify(view, unit);
  const closed = mine && !canEnter(view, unit.kind, unitTile?.owner ?? null);
  const owner = view.players.find((p) => p.id === unit.owner);
  // A unit standing in a city: one click opens the city (the hex itself selects the units first).
  const cityHere = view.cities.find((c) => hexEq(c.pos, unit.pos));
  // Standing on a Yam Relay Station holder's land at Peace: the road is open now and closes if the Station changes hands.
  const roadOwner = mine ? unitTile?.owner ?? null : null;
  const onRoad = roadOwner !== null && view.players.find((p) => p.id === roadOwner)?.team !== view.team && !!view.courier_halls?.some((h) => h.holder === roadOwner) && !atWar(view, roadOwner);
  // The moves this unit has in the turn being planned (the view's moves_left is last turn's leftover).
  const moves = comingTurnMoves(view, unit);
  const moveBonus = moveBonusSource(view, unit);
  const level = unit.level ?? 0;
  // An idle unit's strength as the forecast counts it: the core's own loss, off the strength shown.
  const idleLoss = (unit.unsupplied || unit.unsupplied_steel) ? unit.unsupplied_loss ?? 0 : 0;
  const fullStrength = unit.strength + strengthBonus(unit.strength, level);
  const teammate = !mine && !observerActive && owner?.team === view.team;
  const exploring = isExploring(unit, orders);
  const campaignCity = mine ? campaignOf(unit, orders ?? []) : null;
  const campaignName = campaignCity === null ? null : view.cities.find((c) => c.id === campaignCity)?.name ?? 'an enemy city';
  const joinCampaign = mine && !over && unit.occupation_lock == null && campaignCity === null ? campaignAction(view, orders ?? [], unit) : null;
  const pending = pendingUnitOrder(orders, unit.id);
  const pendingPromote = pendingPromoteOrder(orders, unit.id);
  const pendingRename = pendingRenameOrder(orders, unit.id);
  const veteranName = pendingRename?.name ?? unit.name ?? null;
  const canRename = mine && !over && unit.military && level >= 3;
  // The Heal order that just ended at full health: the card and the Next decision button say so, not only the report.
  const healedLastTurn = useGame((st) => !!st.report?.events?.[st.seat]?.some((e) => e.type === 'UnitHealed' && e.unit === unit.id));
  // A garrison its city's occupation lock just released: it asks for orders like an idle unit until answered.
  const releasedFrom = useGame((st) => st.report?.released?.[st.seat]?.find((r) => r.unit === unit.id)?.city);
  const released = !pending && !!releasedFrom && unit.occupation_lock == null;
  const standing = pending ? (pending.type === 'SleepUnit' ? (pending.until_healed ? 'Heal' : 'Sleep') : null) : released && unit.standing_order === 'Sleep' ? null : unit.standing_order;
  const errs = errorsWhere(orders, errors, (o: Order) => orderUnit(o) === unit.id);
  const stats = UNIT_STATS[unit.kind];
  // A mounted unit that also shoots (the Keshig): it charges or shoots, one order a turn.
  const bow = unit.ranged > 0 && attacksInMelee(unit.kind);
  const madeBy = owner?.faction;
  const fromLabel = itemName({ kind: 'Unit', unit: unit.kind }, madeBy);
  const col = playerInk(unit.owner);
  // The Sparta's one-time unit action: a veteran (at RULES.spartaRetireLevel or higher) is offered retirement, valid only in a city with an Agoge.
  const veteran = mine && greatDeedOpen(view) ? retireEntry(view, unit.id) : undefined;
  const retiring = !!pendingRetire(orders, unit.id);
  const locked = mine && unit.occupation_lock != null;
  // Walled enemy cities shoot before anyone moves, whatever this unit is ordered to do. A lethal total
  // means no order can save it: the card leads with that red line alone and offers no orders (#1632).
  const cityFire = mine ? unitCityFireText(view, unit) : null;
  const doomed = !!cityFire && cityFireIsLethal(view, unit);
  // Except a last shot: ranged attacks land together with the city's fire, so a doomed unit with a target still gets it off.
  // A War declared this turn opens before the shots land (#2099): its targets count, so the Ranged Attack order is offered.
  const warView = withQueuedWars(view, queuedWarTeams(view, orders));
  const canShoot = hasRangedShot(warView, unit);
  // An empty camp in range can be shot, but walking in earns its Gold: the shot never leads the card for one.
  const preferShot = !bow && !pending && hasRangedShot(warView, unit, false);
  const lastShot = doomed && canShoot;
  const spend = pendingSpend(view, orders ?? [], errors ?? []);
  const upgradeOrder: Order = { type: 'UpgradeUnit', unit: unit.id };
  const siegeOrder: Order = { type: 'UpgradeSiege', unit: unit.id };
  const upgradeAt = orders?.findIndex((o) => o.type === 'UpgradeUnit' && o.unit === unit.id) ?? -1;
  const siegeAt = orders?.findIndex((o) => o.type === 'UpgradeSiege' && o.unit === unit.id) ?? -1;
  const upgradeBalance = spend.available(upgradeOrder, upgradeAt < 0 ? orders?.length ?? 0 : upgradeAt);
  const siegeBalance = spend.available(siegeOrder, siegeAt < 0 ? orders?.length ?? 0 : siegeAt);
  const gold = upgradeBalance.gold;
  const siegeGold = siegeBalance.gold;
  const upgrade = upgradeCheck(unit, view, gold, upgradeBalance.supply, upgradeBalance.machines);
  const liveUpgradeTarget = upgrade && (!upgrade.blocker || upgradeAt >= 0) && upgrade.cost !== null ? upgrade.to : null;
  // Or an upgrade: it lands before the shot, and the new kind's defense can survive it (core `unit_phases_before_cities`).
  // Independent of the shot: a ranged unit can have both, and then chooses (one order a turn).
  const upgradeSavesIt = doomed && upgradeSaves(view, unit, liveUpgradeTarget);
  const pendingText = pending ? describeOrder(pending, view, orders).replace(`${fromLabel}: `, '') : '';
  // Once an online connection is over no order can be sent, so the status asks for none.
  const status = mode === 'move' && mine && !over ? (coarsePointer() ? 'Choose a tile' : 'Choose a tile · Esc to cancel') : retiring ? 'Retiring with honour this turn'
    : pending
    ? pendingText.charAt(0).toUpperCase() + pendingText.slice(1)
    : exploring ? unit.hp < 100 ? 'Auto-exploring: healing first' : 'Auto-exploring' : campaignName ? `On campaign: ${campaignName}` : unit.goto
      ? `Moving to ${placeName(view, unit.goto, Infinity) ?? 'the marked tile'}`
      : released ? `${releasedFrom} is secure${quiet ? '' : ', needs orders'}`
      : standing === 'Sleep' || standing === 'Heal' ? sleepOrderText(unit, standing === 'Heal')
      : standing === 'AutoFire' ? 'Auto-fire: holding this city and shooting visible enemies in range'
      : mine && !over ? locked || (doomed && !lastShot && !upgradeSavesIt) ? '' : healedLastTurn ? `Healed to full${quiet ? '' : ', needs orders'}` : quiet ? '' : 'Needs orders' : '';
  // An order that won't resolve: its reason, as a sentence, under the unit's status.
  const broken = mine && errs.length > 0;
  const why = errs.map((m) => `${m.charAt(0).toUpperCase()}${m.slice(1)}${/[.!?]$/.test(m) ? '' : '.'}`).join(' ');
  // Its other order buttons are gone, so the line says why (#1632 item 14). A queued choice sets the line.
  const fireLine = !doomed ? cityFire
    : upgradeSavesIt && pending?.type === 'UpgradeUnit' ? `${cityFire} The upgrade saves it.`
    : lastShot && (!upgradeSavesIt || pending?.type === 'RangedAttack' || !upgrade || !!upgrade.blocker) ? `${cityFire} This unit's shot still lands.`
    : upgradeSavesIt && lastShot && upgrade && !upgrade.blocker ? `${cityFire} Upgrade to save it, or take a last shot.`
    : upgradeSavesIt ? `${cityFire} Only an upgrade saves it.`
    : `${cityFire} No order can save it.`;
  const siegeBlocked = siegeBlocker(unit, view, siegeGold, siegeBalance.supply);
  const roleAction = unit.kind === 'Scout' || unit.kind === 'Settler';
  const improvePrimary = doomed ? (upgradeSavesIt && upgrade && !upgrade.blocker ? 'upgrade' : null) : !roleAction && upgrade && !upgrade.blocker ? 'upgrade'
    : !roleAction && unit.siege_offer && !siegeBlocked ? 'siege' : null;
  // Occupation lock: a unit holding its captured city fortifies by itself, so the card offers only what the lock still allows (Heal, Upgrade, a shot).
  const movePrimary = !roleAction && !improvePrimary && !doomed;
  // From the player's knowledge only: an order that is certain to fail is not offered.
  const canFound = mine && isFounderCandidate(view, unit);
  const readyToFound = mine && isReadyFounder(view, unit);
  const foundBlocked = canFound ? foundCityUnitBlocker(view, unit, peek) : null;
  // Rome's Colonia Victrix: a level 3 melee veteran on a site that counts founds it, and the button says so.
  const coloniaHere = canFound && !foundBlocked && coloniaSiteHere(view, unit);
  const foundLabel = coloniaHere ? coloniaFoundLabel(view) : 'Found City';
  // Heal is offered to a damaged unit (or one already healing, to stop it); where nothing heals it says why, right under the row.
  const healBlocked = mine ? healBlocker(unit) : null;
  const healOffered = mine && !exploring && (unit.hp < 100 || standing === 'Heal');
  // Walled enemy cities shoot before anyone moves, whatever this unit is ordered to do; a lethal total replaces the heal forecasts.
  const healForecastText = healForecast(unit);
  const healReasonId = `heal-why-${unit.id}`;
  const moveLessonTile = useAdvisor((s) => !s.quiet && s.showing === `unit:${unit.id}` && s.tileTarget);
  const lead = unitLead({ leads: leads && !pending, scout: unit.kind === 'Scout', roleAction, canFound, coloniaHere, improvePrimary, movePrimary,
    preferShot, canExplore: canAutoExplore(unit.kind), locked, promote: peek && mine && !over && !!unit.promotion_choices && !pendingPromote, moveLessonTile });
  // Keep the choice of which action to show in the phone peek list separate from whether it gets the primary fill:
  // queued non-disband orders still show Move/Upgrade/Siege as quiet replacements, while DisbandUnit keeps its own row.
  const peekSlot = pending && pending.type !== 'DisbandUnit'
    ? unitLead({ leads, scout: unit.kind === 'Scout', roleAction, canFound, coloniaHere, improvePrimary, movePrimary,
      preferShot, canExplore: canAutoExplore(unit.kind), locked, promote: peek && mine && !over && !!unit.promotion_choices && !pendingPromote, moveLessonTile })
    : lead;
  const primaryImprovement = lead === 'upgrade' || lead === 'siege' ? lead : null;
  return { orders, leads, quiet, errors, mode, observerActive, mine, over, strengthTargets, strengthKey, barbarianStrengthKey, onlyBarbarianStrength, unitTile, onWater, ground, canFortify, closed, owner, cityHere, roadOwner, onRoad, moves, moveBonus, level, idleLoss, fullStrength, teammate, exploring, campaignCity, campaignName, joinCampaign, pending, pendingPromote, pendingRename, veteranName, canRename, healedLastTurn, releasedFrom, released, standing, errs, stats, bow, madeBy, fromLabel, col, veteran, retiring, locked, cityFire, doomed, canShoot, lastShot, upgradeSavesIt, pendingText, status, broken, why, spend, upgradeOrder, siegeOrder, upgradeAt, siegeAt, upgradeBalance, siegeBalance, gold, siegeGold, upgrade, fireLine, siegeBlocked, roleAction, improvePrimary, movePrimary, canFound, readyToFound, foundBlocked, coloniaHere, foundLabel, healBlocked, healOffered, healForecastText, healReasonId, moveLessonTile, lead, peekSlot, primaryImprovement };
}
