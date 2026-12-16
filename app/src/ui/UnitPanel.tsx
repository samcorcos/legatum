import { recordLine } from '../battleRecord';
import { RecordTally } from './TallyMarks';
import { coarsePointer } from './useCoarsePointer';
import { isBarbarian, ownerName } from '../barbarians';
import { atWar, barbariansSpareMe, canEnter } from '../diplomacy';
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import { feel } from '../feel';
import type { Faction, Order, PlayerView, UnitKind, UnitView } from '../types';
import { UNSUPPLIED_STRENGTH_PERCENT } from '../resources';
import { improvementName } from '../improvements';
import { hexEq, tileIndex } from '../hex';
import { comingTurnMoves, ignoresRoughTerrain, moveBonusSource } from '../path';
import { cityFireIsLethal, unitCityFireText, upgradeSaves } from '../cityFire';
import { hasRangedShot } from '../rangedTargets';
import { MovePips, movesSentence } from './MovePips';
import { siegeTier } from '../combat';
import { ARTILLERY_HEADLINE, builtInSiege, canAutoExplore, firesIndirect, CLASS_NAME, CLASS_NOTE, attacksInMelee, eraName, HARRYING_HEADLINE, isHorseMounted, minCityGap, RULES, SIEGE_USES_IRON, UNIT_STATS, ignoresWounds, itemName, unitClass, unitEraTier, wallLevelLabel } from '../data';
import { occupationLead, occupationNote } from './forecastWarnings';
import { canUnitFortify, describeOrder, errorsWhere, orderUnit, pendingPromoteOrder, pendingRenameOrder, pendingUnitOrder, sleepOrderText } from '../orders';
import {
  toggleAutoExploreSelected,
  toggleMoveSelected,
  cancelSelected,
  disbandSelected,
  foundCitySelected,
  pillageSelected,
  promoteUnit,
  renameUnit,
  sleepSelected,
  healSelected,
  healBlocker,
  healForecast,
  skipSelected,
  toggleRangedMode,
  toggleAutoFireSelected,
  upgradeSelected,
  siegeSelected,
} from '../commands';
import { healthColor, playerInk } from '../theme';
import { Bar, BreakdownTable, Icon, Tip } from './index';
import { usePhoneLayout } from './usePhoneLayout';
import { Action, UnitBadge } from './UnitAction';
import { placeName } from '../empires';
import { isExploring } from '../automation';
import { campaignOf } from '../campaigns';
import { CampaignCard, campaignAction } from './Campaigns';
import { PlayerBadge } from './PlayerBadge';
import { useScrollHint } from './useScrollHint';
import { useUnitCardLeads } from './turnLead';
import { useAdvisor } from './advisorModel';
import { MAX_LEVEL, MAX_UNIT_NAME_CHARS, STRENGTH_PERCENT, perkName, perkSummary, strengthBonus } from '../promotion';
import { Star } from '../brand/ornaments';
import { attackableEnemies, unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';
import { coloniaSiteKnown, foundCityUnitBlocker, isFounderCandidate, isReadyFounder, settlementSite } from '../settlement';
import { COLONIA_FOUND_LABEL, COLONIA_REACH, COLONIA_SITE_LEAD, isColoniaFounder } from '../goalCities';
import { UnitImprovements, upgradeCheck } from './UnitImprovements';
import { cityUpkeepForecast } from './cityUpkeepForecast';
import { pendingSpend, goldOnHand } from './productionPurchases';
export { upgradeCheck, upgradeStepBreakdown } from './UnitImprovements';
import { RingMedallion } from './ringMedallion';
import './unitPanel.css';
import { Amounts } from './Amounts';
import { FACTION_GOAL, factionGoalVp } from '../data';
import { clearRetire, pendingRetire, retireEntry } from '../goalActions';
import { isTopRank } from '../rankInsignia';
import { RankMark } from './RankMark';

/** The Disband tooltip: the Gold a turn the engine says this unit's upkeep frees. */
export function disbandTip(saves: number | undefined): string {
  if (saves === undefined) return 'Remove this unit permanently.';
  return saves > 0 ? `Remove this unit permanently. Saves ${saves} Gold a turn.` : 'Remove this unit permanently. It costs no upkeep.';
}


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

export function UnitPanel({ unit, view, peek = false }: { unit: UnitView; view: PlayerView; peek?: boolean }) {
  // A phone's full card gives the unit a proper portrait beside its name.
  const phone = usePhoneLayout();
  const { scroll, overflow } = useScrollHint();
  useLayoutEffect(() => { if (scroll.current) scroll.current.scrollTop = 0; }, [unit.id, scroll]);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const leads = useUnitCardLeads();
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
  const idleLoss = unit.unsupplied ? unit.unsupplied_loss ?? 0 : 0;
  const fullStrength = unit.strength + strengthBonus(unit.strength, level);
  const teammate = !mine && owner?.team === view.team;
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
  const veteran = mine ? retireEntry(view, unit.id) : undefined;
  const retiring = !!pendingRetire(orders, unit.id);
  const locked = mine && unit.occupation_lock != null;
  // Walled enemy cities shoot before anyone moves, whatever this unit is ordered to do. A lethal total
  // means no order can save it: the card leads with that red line alone and offers no orders (#1632).
  const cityFire = mine ? unitCityFireText(view, unit) : null;
  const doomed = !!cityFire && cityFireIsLethal(view, unit);
  // Except a last shot: ranged attacks land together with the city's fire, so a doomed unit with a target still gets it off.
  const canShoot = hasRangedShot(view, unit);
  const lastShot = doomed && canShoot;
  // Or an upgrade: it lands before the shot, and the new kind's defense can survive it (core `unit_phases_before_cities`).
  // Independent of the shot: a ranged unit can have both, and then chooses (one order a turn).
  const upgradeSavesIt = doomed && upgradeSaves(view, unit);
  const pendingText = pending ? describeOrder(pending, view).replace(`${fromLabel}: `, '') : '';
  const status = mode === 'move' && mine && !over ? (coarsePointer() ? 'Choose a tile' : 'Choose a tile · Esc to cancel') : retiring ? 'Retiring with honour this turn'
    : pending
    ? pendingText.charAt(0).toUpperCase() + pendingText.slice(1)
    : exploring ? unit.hp < 100 ? 'Auto-exploring: healing first' : 'Auto-exploring' : campaignName ? `On campaign: ${campaignName}` : unit.goto
      ? `Moving to ${placeName(view, unit.goto, Infinity) ?? 'the marked tile'}`
      : released ? `${releasedFrom} is secure, needs orders`
      : standing === 'Sleep' || standing === 'Heal' ? sleepOrderText(unit, standing === 'Heal')
      : standing === 'AutoFire' ? 'Auto-fire: holding this city and shooting visible enemies in range'
      : mine && !over ? locked || (doomed && !lastShot && !upgradeSavesIt) ? '' : healedLastTurn ? 'Healed to full, needs orders' : 'Needs orders' : '';
  // An order that won't resolve: its reason, as a sentence, under the unit's status.
  const broken = mine && errs.length > 0;
  const why = errs.map((m) => `${m.charAt(0).toUpperCase()}${m.slice(1)}${/[.!?]$/.test(m) ? '' : '.'}`).join(' ');
  const spend = pendingSpend(view, orders ?? [], errors ?? []);
  const upgradeOrder: Order = { type: 'UpgradeUnit', unit: unit.id };
  const siegeOrder: Order = { type: 'UpgradeSiege', unit: unit.id };
  const upgradeAt = orders?.findIndex((o) => o.type === 'UpgradeUnit' && o.unit === unit.id) ?? -1;
  const siegeAt = orders?.findIndex((o) => o.type === 'UpgradeSiege' && o.unit === unit.id) ?? -1;
  const upgradeBalance = spend.available(upgradeOrder, upgradeAt < 0 ? orders?.length ?? 0 : upgradeAt);
  const siegeBalance = spend.available(siegeOrder, siegeAt < 0 ? orders?.length ?? 0 : siegeAt);
  const gold = upgradeBalance.gold;
  const siegeGold = siegeBalance.gold;
  const upgrade = upgradeCheck(unit, view, gold, upgradeBalance.supply);
  // Its other order buttons are gone, so the line says why (#1632 item 14). A queued choice sets the line.
  const fireLine = !doomed ? cityFire
    : upgradeSavesIt && pending?.type === 'UpgradeUnit' ? `${cityFire} The upgrade saves it.`
    : lastShot && (!upgradeSavesIt || pending?.type === 'RangedAttack' || !upgrade || !!upgrade.blocker) ? `${cityFire} This unit's shot still lands.`
    : upgradeSavesIt && lastShot && upgrade && !upgrade.blocker ? `${cityFire} Upgrade to save it, or take a last shot.`
    : upgradeSavesIt ? `${cityFire} Only an upgrade saves it.`
    : `${cityFire} No order can save it.`;
  const siegeBlocked = unit.siege_offer?.blocker ?? (unit.siege_offer && unit.siege_offer.price.total > 0 && siegeGold < unit.siege_offer.price.total ? `Needs ${unit.siege_offer.price.total} Gold (${goldOnHand(siegeGold, view)})`
    : unit.siege_offer && SIEGE_USES_IRON && (siegeBalance.supply.get('Iron') ?? 0) >= (view.supply?.find((s) => s.resource === 'Iron')?.spare ?? 0) ? 'No Iron to spare after your queued orders.' : null);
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
  const foundLabel = coloniaHere ? COLONIA_FOUND_LABEL : 'Found City';
  // Heal is offered to a damaged unit (or one already healing, to stop it); where nothing heals it says why, right under the row.
  const healBlocked = mine ? healBlocker(unit) : null;
  const healOffered = mine && !exploring && (unit.hp < 100 || standing === 'Heal');
  // Walled enemy cities shoot before anyone moves, whatever this unit is ordered to do; a lethal total replaces the heal forecasts.
  const healForecastText = healForecast(unit);
  const healReasonId = `heal-why-${unit.id}`;
  const moveLessonTile = useAdvisor((s) => !s.quiet && s.showing === `unit:${unit.id}` && s.tileTarget);
  const lead = unitLead({ leads: leads && !pending, scout: unit.kind === 'Scout', roleAction, canFound, coloniaHere, improvePrimary, movePrimary,
    preferShot: canShoot && !bow && !pending, canExplore: canAutoExplore(unit.kind), locked, promote: peek && mine && !over && !!unit.promotion_choices && !pendingPromote, moveLessonTile });
  // Keep the choice of which action to show in the phone peek list separate from whether it gets the primary fill:
  // queued non-disband orders still show Move/Upgrade/Siege as quiet replacements, while DisbandUnit keeps its own row.
  const peekSlot = pending && pending.type !== 'DisbandUnit'
    ? unitLead({ leads, scout: unit.kind === 'Scout', roleAction, canFound, coloniaHere, improvePrimary, movePrimary,
      preferShot: canShoot && !bow && !pending, canExplore: canAutoExplore(unit.kind), locked, promote: peek && mine && !over && !!unit.promotion_choices && !pendingPromote, moveLessonTile })
    : lead;
  const primaryImprovement = lead === 'upgrade' || lead === 'siege' ? lead : null;
  const improvements = <UnitImprovements unit={unit} view={view} check={upgrade} primary={primaryImprovement}
    pending={pending?.type} gold={gold} siegeGold={siegeGold} siegeBlocker={siegeBlocked} noSiege={doomed} />;

  // A Scout leads with it; any other land military unit has it beside Move, never as the primary.
  // A garrison held by the occupation lock is offered no movement orders, and exploring is one (its card leads with the lock).
  const exploreAction = canAutoExplore(unit.kind) && !locked && (
    <Action label={exploring ? 'Stop auto-explore' : 'Auto-explore'} hotkey="E" primary={lead === 'explore'} active={exploring}
      onClick={toggleAutoExploreSelected}
      tip="Explore on its own. The unit steps back from known armies, rests when hurt and asks for orders when nothing is left to explore." />
  );
  const moveAction = movePrimary && !locked && (
    <Action label={mode === 'move' ? 'Cancel targeting' : unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move'}
      primary={lead === 'move'} onClick={toggleMoveSelected} active={mode === 'move'} hotkey={mode === 'move' ? 'Esc' : undefined}
      tip="Choose a tile on the map. Your route and combat forecast appear before you click. Esc cancels targeting. You can also right-click a destination, or drag from the unit to plot a path." />
  );

  // The phone sheet reserves this row outside its scrolling details. Keep the same
  // command entry points (validation, advance and feedback) as the full panel.
  // Aiming collapses the sheet to one line: what to tap, and how to stop. No other order competes with the map tap.
  if (peek && mine && mode !== 'normal') return <div className="phone-primary-actions" aria-label={`${fromLabel} actions`}>
    <p className="hint warn phone-targeting" data-testid="phone-targeting">
      {mode === 'ranged' ? 'Tap a target within range.' : 'Tap a tile on the map.'}
      <button className="link" onClick={mode === 'ranged' ? toggleRangedMode : toggleMoveSelected}>Cancel targeting</button></p>
  </div>;
  if (peek) {
    if (!mine) return <div className="phone-primary-actions" aria-label={`${fromLabel} actions`}><p className="hint">{teammate ? `Commanded by ${owner?.name}` : stats.blurb}</p></div>;
    // A doomed unit keeps this short sheet with its upgrade or last shot queued too: no other order is offered.
    // One primary: an upgrade that saves it over a last shot; once either is queued, neither (the turn bar's Next leads).
    const upgradeLeads = upgradeSavesIt && !!upgrade && !upgrade.blocker && !pending;
    const shotLeads = lastShot && !upgradeLeads && !pending;
    if (doomed && (!pending || (upgradeSavesIt && pending.type === 'UpgradeUnit') || (lastShot && pending.type === 'RangedAttack'))) return <div className="phone-primary-actions" aria-label={`${fromLabel} actions`}>
      <p className="hint warn" role="alert" data-testid="phone-city-fire">{fireLine}</p>
      {upgradeSavesIt && upgrade && <button className={`btn${upgradeLeads ? ' primary' : ''}`} data-primary-action={upgradeLeads || undefined} disabled={view.finished || (!!upgrade.blocker && pending?.type !== 'UpgradeUnit')} aria-pressed={pending?.type === 'UpgradeUnit'} onClick={upgradeSelected}>Upgrade to {itemName({ kind: 'Unit', unit: upgrade.to }, madeBy)}</button>}
      {lastShot && <button className={`btn${shotLeads ? ' primary' : ''}`} data-primary-action={shotLeads || undefined} disabled={view.finished} aria-pressed={mode === 'ranged' || pending?.type === 'RangedAttack'} onClick={toggleRangedMode}>Ranged Attack</button>}
    </div>;
    // The same orders the full card offers first, its one primary (unitLead) leading the row.
    const moveLabel = unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move';
    const buttons: { key: string; el: (primary: boolean) => ReactNode }[] = [
      ...(lead === 'promote' ? [{ key: 'promote', el: (p: boolean) => <button key="promote" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished}
        onClick={() => useGame.getState().set({ promotionModalOpen: true, mode: 'normal' })}>Promote</button> }] : []),
      ...(peekSlot === 'move' || peekSlot === 'ranged' ? [{ key: 'move', el: (p: boolean) => <button key="move" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} onClick={toggleMoveSelected}>{moveLabel}</button> }] : []),
      ...(canShoot && !doomed && !pending ? [{ key: 'ranged', el: (p: boolean) => <button key="ranged" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} aria-pressed={mode === 'ranged'} onClick={toggleRangedMode}>Ranged Attack</button> }] : []),
      ...(peekSlot === 'upgrade' && upgrade ? [{ key: 'upgrade', el: (p: boolean) => <button key="upgrade" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} aria-pressed={pending?.type === 'UpgradeUnit'} onClick={upgradeSelected}>Upgrade to {itemName({ kind: 'Unit', unit: upgrade.to }, madeBy)}</button> }] : []),
      ...(peekSlot === 'siege' ? [{ key: 'siege', el: (p: boolean) => <button key="siege" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} aria-pressed={pending?.type === 'UpgradeSiege'} onClick={siegeSelected}>Siege</button> }] : []),
      ...(unit.kind === 'Scout' && canAutoExplore(unit.kind) && !locked ? [{ key: 'explore', el: (p: boolean) => <button key="explore" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} aria-pressed={exploring}
        onClick={toggleAutoExploreSelected}>{exploring ? 'Stop auto-explore' : 'Auto-explore'}</button> }] : []),
      { key: canFound ? 'found' : 'rest', el: (p: boolean) => <button key="rest" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished || !!foundBlocked}
        aria-describedby={foundBlocked ? 'phone-found-blocked' : undefined}
        aria-pressed={canFound ? pending?.type === 'FoundCity' : standing === 'Sleep'}
        onClick={canFound ? foundCitySelected : sleepSelected}>
        {canFound ? foundLabel : canFortify ? 'Fortify' : 'Sleep'}
        {/* The peek row has no room for a sentence: the short reason, in the button; the full one is in the sheet. */}
        {foundBlocked && <small className="phone-action-why" id="phone-found-blocked">{foundBlocked.replace(/\.$/, '')}</small>}
      </button> },
      ...(unit.kind !== 'Scout' && canAutoExplore(unit.kind) && !locked ? [{ key: 'explore', el: (p: boolean) => <button key="explore" className={`btn${p ? ' primary' : ''}`} data-primary-action={p || undefined} disabled={view.finished} aria-pressed={exploring}
        onClick={toggleAutoExploreSelected}>{exploring ? 'Stop auto-explore' : 'Auto-explore'}</button> }] : []),
      { key: 'skip', el: () => <button key="skip" className="btn" disabled={view.finished} aria-pressed={pending?.type === 'SkipUnit'} onClick={skipSelected}>Skip this turn</button> },
    ];
    const first = buttons.findIndex((b) => b.key === (lead ?? peekSlot));
    const ordered = first > 0 ? [buttons[first]!, ...buttons.filter((_, i) => i !== first)] : buttons;
    const bankruptcy = view.economy.bankruptcy;
    const disbanding = pending?.type === 'DisbandUnit';
    const anyDisbandQueued = (orders ?? []).some((o) => o.type === 'DisbandUnit' && view.units.some((u) => u.id === o.unit && u.owner === view.me));
    const bankruptcyTarget = !over && !locked && !!bankruptcy && bankruptcy.gold.total < 0 && bankruptcy.disband?.unit === unit.id && (!anyDisbandQueued || disbanding);
    return <div className={`phone-primary-actions${unit.kind === 'Scout' ? ' phone-scout-actions' : ''}`} aria-label={`${fromLabel} actions`} data-count={ordered.length} data-lead={lead ?? undefined}>
      {(bankruptcyTarget || disbanding) && !over && !locked && (
        <p className="hint warn" role="alert" data-testid="phone-bankruptcy">
          <Amounts text={disbanding ? 'Disbands at turn end.' : `Next turn −${Math.abs(bankruptcy!.gold.total)} Gold: this unit will be disbanded.`} />
        </p>
      )}
      {(bankruptcyTarget || disbanding) && !over && !locked && (
        <div className="phone-disband-row">
          <button type="button" className="btn danger" disabled={view.finished} aria-pressed={disbanding} onClick={() => disbandSelected(false)}>Disband</button>
          {disbanding && <button type="button" className="btn" disabled={view.finished} onClick={cancelSelected}>Cancel order</button>}
        </div>
      )}
      {pending && !over && !disbanding && (
        <p className="hint phone-order-status" data-testid="phone-order-status">
          <span>{status}</span>
          <button type="button" className="link" disabled={view.finished} onClick={cancelSelected}>Cancel order</button>
        </p>
      )}
      {ordered.map((b) => b.el(b.key === lead))}
      {readyToFound && cityUpkeepForecast(view) && <small className="phone-action-why prod-upkeep paid"><Amounts text={cityUpkeepForecast(view)!} /></small>}
    </div>;
  }

  const rangedAction = (primary: boolean) => (
    <Action label="Ranged Attack" primary={primary} disabled={closed || onWater} reason={closed ? "Leave closed foreign territory before attacking" : onWater ? "Embarked units cannot make ranged attacks" : undefined} hotkey="R" active={mode === 'ranged' || pending?.type === 'RangedAttack'} onClick={toggleRangedMode} tip={bow ? `Shoot a target ${unit.range === 1 ? 'next to' : `within ${unit.range} tiles of`} this ${fromLabel}, from where it stands: no return fire, and it never moves. A shot cannot take a city. Right-click the target instead to charge it. One order a turn.` : `Pick a target within ${unit.range} tiles. Only if the unit doesn't move this turn.`} />);
  return (
    <div className="panel unit-panel refined-unit-panel paper-grain" style={{ ['--pc' as string]: col }}>
      <div className="up-head">
        <UnitBadge unit={unit} faction={madeBy} size={phone ? 64 : undefined} />
        <div className="up-title">
          <div className="up-kind" title={fromLabel}>{fromLabel}</div>
          {(veteranName || canRename) && (
            <VeteranNameRow unitId={unit.id} name={veteranName} canRename={canRename} />
          )}
          <div className="up-owner">
            <PlayerBadge id={unit.owner} /> {ownerName(view, unit.owner)}
            {teammate && <span className="muted"> · teammate</span>}
            {unitClass(unit.kind as UnitKind) && <> · <Tip content={<ClassTip kind={unit.kind as UnitKind} bow={bow} />} className="up-class">{CLASS_NAME[unitClass(unit.kind as UnitKind)!]}</Tip></>}
            {unit.military && <> · <Tip content={`${eraName(unitEra(unit.kind as UnitKind))} era. Every military unit shows this numeral on its base, so you can tell newer units from older ones on the map.`} className="up-era"><EraTab era={unitEra(unit.kind as UnitKind)} /></Tip></>}
          </div>
          {cityHere && <p className="up-city" data-testid="unit-open-city">In {cityHere.name}<span aria-hidden="true"> · </span><button className="link" onClick={() => { useGame.getState().select({ kind: 'city', id: cityHere.id }); feel.select(); }}>Open city</button></p>}
          {unit.military && <PromotionLine unit={unit} faction={owner?.faction} />}
          {(unit.promotions?.length ?? 0) > 0 && (
            <div className="up-perks" data-testid="unit-veteran-perks">
              {unit.promotions!.map((perk) => (
                <Tip key={perk} as="span" className="up-perk-pill" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>
                  <Star size={9} /> {perkName(perk)}
                </Tip>
              ))}
            </div>
          )}
          {mine && unit.military && recordLine(unit.record) && (
            <p className="up-record" data-testid="unit-battle-record">
              <Tip as="span" content="A unit's third promotion earns a name from this record."><RecordTally record={unit.record} /></Tip>
            </p>
          )}
          {mine && isColoniaFounder(view, unit.id) && <p className="up-colonia" data-testid="unit-colonia"><Icon name="goal-colonia" size={14} /> Can found your Colonia Victrix{coloniaHere ? ' here' : ''} (+{factionGoalVp('Rome')} VP){coloniaHere ? '' : coloniaSiteKnown(view) === false ? `. No site known yet: it must be within ${COLONIA_REACH} tiles of a rival's land.` : ': gilt rings on the Settle lens mark the sites'}</p>}
        </div>
        {status && <div className={`up-status ${broken ? 'bad' : pending ? 'pending' : exploring || campaignName || unit.goto || standing ? 'standing' : ''}`}><Amounts text={status} />{broken && ' · won’t resolve'}</div>}
        {locked && <p className="up-status-why up-lock" data-testid="occupation-lock"><Icon name="mark-lock" size={14} className="ui-mark" /> {occupationLead(view, unit)}</p>}
        {locked && <p className="up-status-why up-lock-note" data-testid="occupation-lock-note">{occupationNote(view, unit)}</p>}
        {broken && <p className="up-status-why" data-testid="unit-order-error">{why}</p>}
        {cityFire && <p className="up-status-why up-city-fire" role={doomed ? 'alert' : undefined} data-testid="unit-city-fire"><Icon name="ui-alert" size={12} className="ui-mark" /> {fireLine}</p>}
        {unit.unsupplied && <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> Idle: you are short of {unit.unsupplied}. It fights {UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.</p>}
        {onRoad && <p className="up-status-why road" data-testid="open-road-note"><Icon name="building-yamrelaystation" size={14} /> The open road: {ownerName(view, roadOwner!)}’s Yam Relay Station lets every empire cross their land at Peace. If the Hall changes hands this land closes behind you.</p>}
        {unit.military && unit.fortify > 0 && <Tip className="up-resting" content="Resting military units gain +3 defence per full turn without moving or fighting, up to +6. Movement or combat clears it.">Resting defence +{unit.fortify}</Tip>}
      </div>
      <div className="unit-panel-body" ref={scroll} tabIndex={overflow ? 0 : undefined} role="region" aria-label="Unit details and actions">
      <div className="up-stats">
        <Tip content={ignoresWounds(owner?.faction, unit.kind) ? 'Health. Sparta infantry ignore wound strength penalties.' : 'Health. Strength drops by 1 per 10 health lost.'} className="up-stat">
          <span className="lbl">Health</span>
          <Bar value={unit.hp} max={100} color={healthColor(unit.hp / 100)} className="hp-bar" />
          <b>{unit.hp}</b>
        </Tip>
        <Tip content={`${movesSentence(moves, unit.max_moves, moveBonus)} ${ignoresRoughTerrain(view, unit) ? 'Hills and Forest cost 1 move (river crossings still add 1)' : 'Forest and hills cost 2'}; a unit can always take one step at full moves.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="mark-move" tone="neutral" size={22} />Moves</span>
          <MovePips moves={moves} max={unit.max_moves} bonus={moveBonus} />
        </Tip>
        {unit.military && (
          <>
            <Tip content={`Melee strength (attack and defence): ${unit.strength} for the unit${level ? `, promotion level ${level} +${strengthBonus(unit.strength, level)}` : ''}.${idleLoss ? ` No ${unit.unsupplied} supply: it fights ${UNSUPPLIED_STRENGTH_PERCENT}% weaker (−${idleLoss}) until supply returns.` : ''}`} className="up-stat">
              <span className="lbl"><RingMedallion icon="unit-spearman" tone="neutral" size={22} />Strength</span>
              <b className={idleLoss ? 'bad' : undefined} data-testid={idleLoss ? 'unit-strength-idle' : undefined}>{idleLoss ? fullStrength - idleLoss : fullStrength}</b>
            </Tip>
            {idleLoss > 0 && <div className="up-strength-was muted" data-testid="unit-strength-was">was {fullStrength}: no {unit.unsupplied}</div>}
          </>
        )}
        {mine && unit.sight != null && (
          <Tip content={`How far this unit sees: ${unit.sight} tiles. Hills give +1 sight and see over Forest and Hills. Mountains still block.`} className="up-stat">
            <span className="lbl"><RingMedallion icon="effect-insight" tone="neutral" size={22} />Sight</span>
            <b>{unit.sight}</b>
          </Tip>
        )}
        {unit.ranged > 0 && (
          <Tip content={`Ranged strength, range ${unit.range}. Base ${unit.ranged}${level ? `, promotion level ${level} +${strengthBonus(unit.ranged, level)}` : ''}. The target of a ranged attack can't hit back.`} className="up-stat">
            <span className="lbl"><RingMedallion icon="unit-archer" tone="neutral" size={22} />Ranged</span>
            <b>
              {unit.ranged + strengthBonus(unit.ranged, level)} <span className="muted">r{unit.range}</span>
            </b>
          </Tip>
        )}
        {strengthKey && <Tip className="up-strength-key" content={`Units this unit can attack this turn carry a chip on the map. A rising triangle shows how much stronger they are in that fight, a falling one how much weaker. ${barbarianStrengthKey ? "Barbarian chips use neutral ink because they don't attack the Celts. " : ''}It counts class, promotion and wounds, but not terrain or fortifying (the attack forecast has those).`}>
          <span data-testid="strength-key">Map: <b className={onlyBarbarianStrength ? undefined : 'bad'}>▲</b> stronger · <b className={onlyBarbarianStrength ? undefined : 'good'}>▼</b> weaker{barbarianStrengthKey && ' · barbarians don\'t attack you'}</span>
        </Tip>}
      </div>
      {/* A campaign member takes its orders from the campaign: its card leads with the army, not with orders to give.
          Leave campaign hands it back; a veteran's promotion is a free choice and stays. */}
      {mine && !over && campaignCity !== null && <>
        {unit.promotion_choices && <div className="actions"><VeteranPromotionPicker unit={unit} pending={pendingPromote} /></div>}
        <CampaignCard view={view} unit={unit} />
      </>}
      {mine && !over && campaignCity === null && (
        <div className="actions">
          {primaryImprovement && improvements}
          {unit.promotion_choices && <VeteranPromotionPicker unit={unit} pending={pendingPromote} />}
          {/* A doomed unit (city fire destroys it before anyone moves) is offered no orders: none could save it. */}
          {!doomed && <>
          {unit.kind === 'Scout' && exploreAction}
          {canFound && (
            <Action label={foundLabel} hotkey="B" primary={lead === 'found'} active={pending?.type === 'FoundCity'} onClick={foundCitySelected}
              disabled={!!foundBlocked} reason={foundBlocked ?? undefined}
              tip={coloniaHere ? `${COLONIA_SITE_LEAD} This veteran is used up.` : unit.kind === 'Settler' ? `Found a city here, on land you or nobody owns. Cities need ${minCityGap(owner?.faction ?? 'Athens')} tiles between them.` : `Found a city here and consume this level-${unit.level} veteran. Fighting happens first: if this unit is wounded or killed, the city does not appear, and a surviving unit stays. A Legionary starts the city at population 2.`} />
          )}
          {readyToFound && cityUpkeepForecast(view) && <div className="prod-upkeep paid" data-testid="found-city-upkeep"><Amounts text={cityUpkeepForecast(view)!} /></div>}
          {unit.pillage && (() => {
            const p = unit.pillage;
            const imp = improvementName(p.improvement, undefined);
            const healGain = p.heal ? Math.min(p.heal, Math.max(0, 100 - unit.hp)) : 0;
            const food = p.food;
            const foodCity = food ? view.cities.find((c) => c.id === food.city)?.name ?? 'your nearest city' : '';
            const label = p.gold ? `Pillage ${imp} · +${p.gold} Gold` : food ? `Pillage ${imp} · +${food.food} Food` : healGain > 0 ? `Pillage ${imp} · +${healGain} health` : `Pillage ${imp}`;
            const tip = p.gold
              ? `Spend this turn pillaging the ${imp}: gain ${p.gold} Gold and stop its tile bonus.`
              : food
                ? `Spend this turn pillaging the ${imp}: gain ${food.food} Food in ${foodCity} and stop its tile bonus.`
              : healGain > 0
                ? `Spend this turn pillaging the ${imp}: restore ${healGain} health and stop its tile bonus.`
                : `Spend this turn pillaging the ${imp}: stop its tile bonus until repaired.`;
            return (
              <Action label={label} hotkey="⇧P" active={pending?.type === 'Pillage'} onClick={pillageSelected}
                tip={tip} />
            );
          })()}
          {lead === 'ranged' && rangedAction(true)}
          <div className="unit-movement-actions">{moveAction}{unit.kind !== 'Scout' && exploreAction}</div>
          {joinCampaign && <Action label={joinCampaign.label} icon="mark-campaign" onClick={joinCampaign.run} tip={joinCampaign.tip} />}
          {!locked && unit.ranged > 0 && lead !== 'ranged' && rangedAction(false)}
          {!locked && unit.ranged > 0 && view.cities.some((c) => c.owner === view.me && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r) && (
            <Action label={standing === 'AutoFire' ? 'Stop auto-fire' : 'Auto-fire from city'} icon="mark-autofire" hotkey="V"
              active={standing === 'AutoFire' || pending?.type === 'SetAutoFire' && pending.enabled}
              onClick={toggleAutoFireSelected}
              tip={`Hold this city and shoot the best enemy in range each turn.${barbariansSpareMe(view) ? ' It never shoots barbarians, because they don\'t attack you.' : ''} It never moves, declares War or spends Gold. Move the unit or turn this off to take control; a shot you order sets this turn’s target.`} />
          )}
          {/* Idle orders follow the unit's immediate actions and come before any secondary improvements. */}
          <div className="unit-orders">
            <div className={`act-pair${healOffered ? ' has-heal' : ''}`}>
              {!locked && <Action label={canFortify ? 'Fortify' : 'Sleep'} icon={canFortify ? 'fortify' : 'mark-sleep'} hotkey="F" active={standing === 'Sleep'} onClick={sleepSelected}
                tip={`Stay here${canFortify ? ', healing and fortifying' : ', healing and resting'}, until you give another order or an enemy military unit newly comes into sight within this unit's movement range. Enemies already that close when you choose this order do not wake it again.${onWater ? ' No fortification bonus on Coast.' : ''}${closed ? ' No fortification or healing in closed foreign territory.' : ''}${unit.ranged > 0 ? ' A unit that is waiting does not fire.' : ''}`} />}
              {healOffered && <Action label="Heal" icon="mark-heal" hotkey="H" active={standing === 'Heal'} onClick={healSelected} disabled={!!healBlocked && standing !== 'Heal'} describedBy={healBlocked ? healReasonId : undefined}
                tip={<>
                  <p>Rests until at full health, then asks for orders again. {healForecastText ?? 'It heals nothing where it stands.'}</p>
                  <p>{canFortify ? 'It fortifies as it rests and wakes' : 'It wakes'} early if an enemy military unit newly comes into sight within its movement range. Any new order replaces it.</p>
                </>} />}
              {!locked && <Action label="Skip this turn" icon="mark-skip" hotkey="Space" active={pending?.type === 'SkipUnit'} onClick={skipSelected} tip="Do nothing this turn. Cancels Fortify, Sleep or Heal, or a destination, and the unit asks for orders again next turn." />}
            </div>
            {healOffered && healBlocked && standing !== 'Heal' && <p className="act-reason" id={healReasonId} data-testid="heal-blocked">{healBlocked}</p>}
          </div>
          </>}
          {/* ...except its last shot, which lands together with the city's fire: it leads unless an upgrade saves the unit. */}
          {lastShot && rangedAction(!primaryImprovement)}
          {/* Siege can't save a doomed unit, and Upgrade only when the upgraded unit survives the shot (#1632 item 20). */}
          {!primaryImprovement && (!doomed || upgradeSavesIt) && improvements}
          {veteran && <RetireAction unit={unit} view={view} retiring={retiring} blocker={veteran.blocker} />}
          <div className="unit-dismiss">
            {!locked && <Action label="Disband" onClick={disbandSelected} danger active={pending?.type === 'DisbandUnit'} tip={disbandTip(unit.disband_saves)} quiet />}
            {pending && <Action label="Cancel order" hotkey="⌫" onClick={cancelSelected} quiet tip="Take back the order you gave this unit." />}
          </div>
        </div>
      )}
      {/* Contextual notes stay in the scrolling side panel. */}
      <div className="up-hints">
        {onWater && <div className="hint" data-testid="embarked-note">Embarked on Coast: no terrain defence or fortification bonus.</div>}
        {isHorseMounted(unit.kind as UnitKind) && <div className="hint" data-testid="harrying-note">{HARRYING_HEADLINE}</div>}
        {(unit.siege || builtInSiege(unit.kind as UnitKind)) && <div className="hint" data-testid="siege-note">{siegeNote(view, unit)}</div>}
        {firesIndirect(unit.kind) && <div className="hint">{ARTILLERY_HEADLINE}</div>}
        {closed && <p className="hint warn">Closed foreign territory: no attacks, healing or fortification. Every move must bring this unit closer to an exit.</p>}
        {mine && !exploring && !closed && !doomed && unit.resting_heal && unit.hp < 100 && <Tip as="div" className="hint" content={<BreakdownTable b={unit.resting_heal} title="Resting healing" unit="health" />}>Rest here: heal up to {Math.min(unit.resting_heal.total, 100 - unit.hp)} health this turn if you neither move nor fight.</Tip>}
        {mode === 'ranged' && <div className="hint warn">Choose a target within range <span className="mouse-only">· Esc to cancel</span><button className="link touch-only" onClick={toggleRangedMode}>Cancel targeting</button></div>}
        {teammate && (
          <div className="hint">
            Commanded by {owner?.name}.{' '}
          </div>
        )}
        {!mine && !teammate && <div className="hint">{stats.blurb}</div>}
      </div>

      </div>
      {overflow && <div className="unit-scroll-hint">Scroll for more unit actions and details ↕</div>}
    </div>
  );
}

/** Honour the Fallen: retire this veteran (at the retire level or higher). Offered only on a veteran; valid only in an own city with an Agoge, which the map marks while he is selected. */
function RetireAction({ unit, view, retiring, blocker }: { unit: UnitView; view: PlayerView; retiring: boolean; blocker: string | null }) {
  const set = useGame((s) => s.set);
  const jumpTo = useGame((s) => s.jumpTo);
  const editOrders = useGame((s) => s.editOrders);
  const r = view.actions!.retire!;
  const goal = FACTION_GOAL.Sparta, vp = factionGoalVp('Sparta');
  const agoge = view.cities.find((c) => r.shrines.includes(c.id));
  const reason = blocker && (agoge
    ? <>{blocker.split(':')[0]}. The map marks the cities where he can retire. <button className="link" onClick={() => jumpTo(agoge.pos)}>Show on map</button></>
    : 'Build an Agoge first: veterans retire in a city that has one.');
  return <Action label={goal.unitAction ?? 'Retire this veteran'} active={retiring} disabled={!!blocker && !retiring} reason={retiring ? undefined : reason ?? undefined}
    onClick={() => (retiring ? editOrders((o) => clearRetire(o, unit.id)) : set({ goalDialog: 'RetireVeteran', goalDialogUnit: unit.id }))}
    summary={retiring ? 'Leaves the army for good when the turn ends. Choose it again to cancel.' : blocker ? undefined : `${r.retired + 1} of ${r.target} toward ${goal.name} (+${vp} VP when the last is retired).`}
    tip={<>
      <p>{goal.name}: retire {r.target} veterans (promotion level {r.level} or higher) in a city with an Agoge. Each leaves your army for good; the {vp} VP is kept once the last is retired.</p>
      <p>{r.retired} of {r.target} retired so far.</p>
    </>} />;
}

/** Level-3+ veteran name display and minimal inline rename control (strictly plain text). */
export function VeteranNameRow({ unitId, name, canRename }: { unitId: number; name: string | null; canRename: boolean }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name ?? '');
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setEditing(false);
    setDraft(name ?? '');
  }, [unitId]);

  useEffect(() => {
    if (editing && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [editing]);

  const startEdit = () => {
    setDraft(name ?? '');
    setEditing(true);
  };

  const normalizeDraft = (raw: string) => raw.trim().replace(/\s+/g, ' ');
  const scalarCount = (s: string) => Array.from(s).length;

  const commit = () => {
    const cleaned = normalizeDraft(draft);
    if (cleaned && scalarCount(cleaned) <= MAX_UNIT_NAME_CHARS) renameUnit(unitId, cleaned);
    setEditing(false);
  };

  if (editing && canRename) {
    return (
      <form
        className="up-rename-form"
        data-testid="unit-rename-form"
        onSubmit={(e) => { e.preventDefault(); commit(); }}
      >
        <input
          ref={inputRef}
          type="text"
          className="up-rename-input"
          data-testid="unit-rename-input"
          aria-label="Veteran unit name"
          value={draft}
          onChange={(e) => {
            const next = e.target.value;
            if (next.length < draft.length || scalarCount(normalizeDraft(next)) <= MAX_UNIT_NAME_CHARS) {
              setDraft(next);
            }
          }}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === 'Escape') {
              e.preventDefault();
              setEditing(false);
              setDraft(name ?? '');
            }
          }}
        />
        <button type="submit" className="up-rename-save" data-testid="unit-rename-save">Save</button>
      </form>
    );
  }

  return (
    <div className="up-veteran-name">
      {name && <span className="up-veteran-label" data-testid="unit-veteran-name" title={name}>{name}</span>}
      {canRename && (
        <button
          type="button"
          className="up-rename-btn"
          data-testid="unit-rename-btn"
          aria-label={name ? 'Rename veteran' : 'Name veteran'}
          title={name ? 'Rename veteran' : 'Name veteran'}
          onClick={startEdit}
        >
          <span aria-hidden="true">✎</span>{!name && ' Name unit'}
        </button>
      )}
    </div>
  );
}

/** Inline binary A/B veteran specialization picker shown when a combat unit or an aircraft has an unpicked tier ready. */
export function VeteranPromotionPicker({ unit, pending, air = false }: { unit: Pick<UnitView, 'id' | 'promotions' | 'promotion_choices'>; pending?: Order; air?: boolean }) {
  const choices = unit.promotion_choices;
  if (!choices) return null;
  const tier = (unit.promotions?.length ?? 0) + 1;
  // A phone has no ⓘ beside each choice (one tap target per row): the tooltip's rule is one line under them.
  const phone = usePhoneLayout();
  return (
    <section className="unit-promote" aria-label={air ? 'Air promotion' : 'Veteran promotion'} data-testid="veteran-promotion-picker">
      <div className="promote-head">
        <span><Star size={10} /> {air ? 'Air promotion' : 'Promotion'} · Tier {tier}</span>
      </div>
      <div className="promote-choices">
        {choices.map((perk) => {
          const active = pending?.type === 'PromoteUnit' && pending.perk === perk;
          return (
            <Tip key={perk} className="promote-choice-wrap" content={<>
              <p><b>{perkName(perk)}:</b> {perkSummary(perk)}.</p>
              <p>{air ? 'Free action: this aircraft still flies this turn.' : 'Free action: this unit still acts this turn.'} It keeps the promotion when it upgrades.</p>
            </>}>
              <button type="button" className={`promote-choice${active ? ' active' : ''}`} aria-pressed={active} data-testid={`promote-choice-${perk}`} onClick={() => promoteUnit(unit.id, perk)}>
                <span className="promote-choice-name">{perkName(perk)}</span>
                <small className="promote-choice-effect">{perkSummary(perk)}</small>
              </button>
            </Tip>
          );
        })}
      </div>
      {phone && <p className="promote-note">{air ? 'Free action: this aircraft still flies this turn.' : 'Free action: this unit still acts this turn.'}</p>}
    </section>
  );
}

/** Level, XP and what the next level needs. Levels are public; XP is the owner's. */
export function PromotionLine({ unit, faction, inline = false }: { unit: Pick<UnitView, 'level' | 'xp' | 'xp_next'>; faction?: Faction; /** The same words beside the unit's name, without the badge, for a card with no height to spare (the aircraft card). */ inline?: boolean }) {
  const level = unit.level ?? 0;
  const own = unit.xp != null;
  if (!level && !own) return null;
  const next = unit.xp_next ?? null;
  const elite = level === 6 || next !== null && level === 5;
  const p = RULES.promotion;
  const rule = `Surviving a fight earns experience. Each level adds ${STRENGTH_PERCENT}% strength, up to level ${elite ? p.spartaMaxLevel : MAX_LEVEL}.`;
  const progress = !own ? null : next !== null ? `${next - unit.xp!} more experience to reach level ${level + 1}.` : `${unit.xp} experience. Maximum level.`;
  const topRank = isTopRank(faction, level);
  const name = topRank && faction === 'Sparta' ? 'Spartan Veteran' : topRank ? 'Veteran' : level ? `Level ${level} · +${level * STRENGTH_PERCENT}%` : 'Not promoted';
  const detail = topRank ? `Level ${level} · +${level * STRENGTH_PERCENT}%` : own ? next !== null ? `${unit.xp}/${next} Experience` : `${unit.xp} Experience · max level` : '';
  // The card draws progress to the next level as a hairline bar under the rank (the numbers are in the hover).
  const xpBar = !inline && !topRank && own && next !== null && next > 0
    ? <span className="up-xp" role="progressbar" aria-label={`Experience toward level ${level + 1}`} aria-valuemin={0} aria-valuemax={next} aria-valuenow={Math.min(unit.xp!, next)}><i style={{ width: `${Math.min(100, (unit.xp! / next) * 100)}%` }} /></span>
    : null;
  const tip = <><p>{level ? `Promotion level ${level}: +${level * STRENGTH_PERCENT}% strength.` : 'Not promoted yet.'} {xpBar ? `Experience ${unit.xp} of ${next}: ${next! - unit.xp!} more to reach level ${level + 1}.` : progress}</p><p>{rule}</p></>;
  if (inline) return <Tip as="span" className="up-rank-inline" content={tip}>{name}{detail && ` · ${detail}`}</Tip>;
  return (
    <Tip className={`up-rank${topRank ? ' elite' : ''}`} content={tip}>
      <RankMark level={level} faction={faction} />
      <span className="up-rank-text">
        <span>{name}</span>
        {xpBar ?? <span className="muted">{detail}</span>}
      </span>
    </Tip>
  );
}

/** The class triangle in plain words, with the unit's own role first (pillar 5: the bonus is a number, shown in every forecast). */
function ClassTip({ kind, bow = false }: { kind: UnitKind; bow?: boolean }) {
  const class_ = unitClass(kind)!;
  // The triangle ends at the World War era (core `combat::TRIANGLE_END_ERA_TIER`): a Tank, Infantry or Combat Drone has no class bonus, so its tip says only that.
  if (unitEraTier(kind) >= RULES.triangleEndsAtEraTier) return <p><b>{CLASS_NAME[class_]}.</b> No class bonuses from the World War era: it differs by strength, cost and moves.</p>;
  return <>
    <p><b>{CLASS_NAME[class_]}.</b> {CLASS_NOTE[class_]}</p>
    {isHorseMounted(kind) && <p><b>Harrying:</b> charges overtake fleeing enemies. <b>Outrider:</b> horses escape melee attackers that started farther away.</p>}
    {bow && <p>When it shoots it fights as a ranged unit: neither the melee line nor a mounted target gets a bonus against its arrows. When it charges it fights as mounted.</p>}
    <p>The triangle: the melee line beats mounted, ranged beats the melee line, mounted beats ranged in a charge. Siege supports.</p>
  </>;
}

const SIEGE_REACH = ['', 'I', 'II', 'III'];

/** What Siege does for this unit today: its owner's technology sets how high it reaches (core `data::siege_tier`); a rival's is private. The rule itself is `SIEGE_RULE`. An Industrial or later unit has it built in (core `data::built_in_siege`). */
function siegeNote(view: PlayerView, unit: UnitView): string {
  if (builtInSiege(unit.kind as UnitKind)) return `Siege built in: full damage to Walls up to level ${wallLevelLabel(unitEraTier(unit.kind as UnitKind))}.`;
  const tier = unit.owner === view.me ? siegeTier(view.research.known) : 0;
  return `Siege: full damage to Walls up to level ${SIEGE_REACH[Math.max(1, tier)]}.`;
}
