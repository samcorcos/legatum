import { useCityAlarms } from './useCityAlarms';
import { cityHistory, historyOf } from '../historyLookup';
import { useGuide } from './guideState';
import { HistoryLink } from './WonderHistory';
import { cityMissionLines, handPickNote, missionSummary, missionTag, missionThen, MISSION_ICON, projectHolds, savingWarning, wonderAskedIn } from '../missions/model';
import { RefusedMission } from '../missions/SidebarMissions';
import { openMissions } from '../missions/state';
import { AskCity } from './ask/AskCity';
import { bearing, empireOfPlayer, hideUnmetLandmarks, UNKNOWN_EMPIRE, unmetPlayer, withDeclaredWars } from '../empires';
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { cityNow, pendingSpend, purchasePreviews, tilePurchasePreview } from './productionPurchases';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { BuildingGain, BuildingKind, CityView, Faction, Order, PlayerView, ProductionItem, ProductionOption, Resource, ImprovementKind, UnavailableOption } from '../types';
import { pieceAgainst, pieceComparison } from '../pieceCompare';
import { PieceVsLine } from './PieceVs';
import { projectedPopulationForRaze, razeReward } from '../razeLosses';
import { RazeConfirm, RazeForecast } from './RazeConfirm';
import { useFocusBack } from '../useFocusBack';
import { queuedRaze as queuedRazeOrder, withRaze, withoutRaze } from '../razeOrders';
import { BUILDING_STATS, builtItemName, isConscript, pluralUnit, buildingUse, TERRAIN_NAME, FIRST_GROWTH, GROWTH_BASE, GROWTH_PER_POP, costInFactionYield, costYield, isGrow, waitsUnderAttack, GREAT_WORKS, isGreatWork, isDeedBuild, isNoGoldPlayer, isProductionBuilding, TECH_NAME, CAPTURE_RESISTANCE_TURNS, industryBuildingLine, itemCardText, itemDescription, itemSummary, rowSummary, itemKey, itemName as baseItemName, unitIconName, IMPROVEMENT_INFO, sameItem, buildingFamily, RULES, HORSE_MOUNTED, MAX_WALL_UPGRADES, upgradeWallsCost, wallsUpgradeName, wallLevelLabel, theName } from '../data';
import { goldLedger } from '../market';
import { effectiveProduction, errorsWhere, isProductionOrder, refusalLine, refusalOf, orderCity, productionQueue, queueAfterBuild, setProductionQueue, toggleBuy } from '../orders';
import { distance, hexEq, tileIndex } from '../hex';
import { WONDER_INFO, WONDER_PERCENT, cityWonders, wonderArt, wonderBonusSentence, wonderYieldWord } from '../wonders';
import { improvementName, improvementShortTitle, improvementTitle, improvementWhere, isDormant } from '../improvements';
import { healthColor, inkOn, playerInk, YIELD_COLORS } from '../theme';
import { ItemArt } from './ItemArt';
import { CityStrengthTip } from './CityStrengthTip';
import { cityStrengthParts } from '../combat';
import { BreakdownTable, Tip, YieldIcon, YieldSourceTable } from './index';
import { YieldsAfter } from './bits';
import { thousands } from '../score';
import { CityYieldHover } from './CityYieldHover';
import { Kbd, TILE_PRIORITY_INFO, YIELD_KEYS, YIELD_LABEL, signed } from './bits';
import { CityMeter } from './CityMeter';
import { CITY_HEAL_RULE, CITY_STRIKE_RULE, wallsBarRule, wallsBarLine, WALLS_UNDER_ATTACK_NOTE, cityFireStatus, cityHealStatus, upkeepText } from '../format';
import { BOMBARD_RULE, cityExposedLine } from '../bombard';
import { Icon, ToneIcon } from './bits';
import { PlayerBadge } from './PlayerBadge';
import { cityProductionWarning, FORECAST_ASSUMPTIONS, startsItself, waitingBuild, waitingTag } from './forecastWarnings';
import { pendingDecisions } from '../turnFlow';
import { closeTips } from './Tip';
import { openForgeAsk } from '../governorAsk';
import { answerForge, leadingAsk, useForgeAsk } from '../governorAnswer';
import { CapitalNote, CapitalStarGlyph, KickerDot } from './CapitalStar';
import { capitalLine, capitalMark, replacementKickerLine, unseated } from '../capitalMark';
import { HALL_CARD_TEXT, hallStands } from './goalText';
import { yamRelayHint } from '../wonderLocks';
import { bountyUnit, captureBounty } from '../foreignCity';
import { foodTakenBy, GOAL_CITY_ICON, goalCitiesAt, goalCityLine, tombCityNote, tombOnAfterOrders } from '../goalCities';
import { plannedGrowth } from '../citiesOverview';
import { andList } from '../rivalWin';
import { costText, shortKind } from '../stockpile';
import { shortReason } from '../whereToBuild';
import { cityAfterOrders, yieldsAfterTombOrder } from '../tombForecast';
import { cityReach, supplyText } from '../capitalSupply';
import { buildingText, corruptionRule, corruptionText, shortRecipe } from '../buildingGain';
import { foodHelp, foodHelpShort } from './foodHelp';
import { ClassLabel, classSentence, classWord } from './ClassLabel';
import './CityPanel.css';
import { fertilizerFarms, industryForecast, isPermanentlyUnavailable, missingForQueue, heldProgress, nestBuildingUpgrades, progressText, queueEditBlocker, siteOption, unavailableText, unitLines, withUnavailable, type BuildingLineNode } from './productionChoices';
import { placeSitesFor } from '../map/tilePickers';
import { feel } from '../feel';
import { answerDecision } from '../notice';
import { upperFirst } from '../plural';
import { RESOURCE_INFO, isStrategic, itemCosts, unitSupplyLine, nileYields, depositSupply, supplyPerMine, supplyRuleText, waitingWorks, withThe } from '../resources';
import { CostChip } from './CostChip';
import { Amount, Amounts, Quantity } from './Amounts';
import { ResourceReason, openResourceChip } from './ResourceReason';
import type { AmountUnit } from './amountParts';
import { ForeignCityActions } from './ForeignCityActions';
import { CityBuy } from './CityBuy';
import { capitalFallLine } from '../buyCity';
import { cityInfiniteProjectStall, infiniteProjectHoldsMission, queueAfterMovingProjectToEnd } from '../orderConflicts';
import { isHired } from '../hire';
import { CityHire } from './HirePanel';
import { RowDetails } from './RowDetails';
import { CityBorders } from './CityBorders';
import { airHeadline, airState } from '../airWing';
import { ProgressBar } from './ProgressBar';
import { claimSummary, givesUpText, nileBuildFood, tombFood, projectRate as projectRateText, terrainYieldChange, territoryCounts, yieldsText } from '../cityProgress';
import { firstProductionWarning, revealBelowStickyHead, revealIdleProductionPicker } from './cityPanelScroll';
import { WhereToBuild, WhereToBuildLine } from './WhereToBuild';
import { TILE_RELEASE_RULE } from './cityTerritoryText';
import { useCoarsePointer } from './useCoarsePointer';
import { ammoniaPlant, cityCorridors, cityHasWorkingFactory, cityHasWorkingForge, corridorCityName, factoryNote, industryBuildingRecipe, isIndustryMode } from '../industry';
import { CityRunner, FocusPicker } from './ProvinceControls';
import { nextInCities, openPanel } from '../map/empirePanelShown';
import { isOccupied, occupiedLine, settleButton } from '../limitedWars';
import { FORGE, foodEaten, governedNote, governedWallsReason, governorNext, mayJoinProvince, movesThisTurn, onlyGovernor, OWN_PICK_NOTE, playerQueue, provinceOf, runsItself } from '../provinces';

const lowerFirst = (text: string) => text.charAt(0).toLowerCase() + text.slice(1);

/** How Build and + Queue work, and what happens to progress when you switch (one rule, one wording). */
const BUILD_RULE = 'Build replaces the current item. Shift+click Build to queue it, or tap + Queue.';
/** Why a + Queue button is greyed out once the queue holds its 50 items. */
const QUEUE_FULL = 'The queue is full (50 items)';
const wallsRefusal = (name: string) => `${name} can't be bought.`;

/**
 * Why reaching this population unlocks the item (legatum-ui: never let a change happen
 * unannounced, no hidden math). The Settler is the one item that costs population directly;
 * anything else gated by population (upgrade buildings) just needs a city of that size.
 */
const unlockReason = (item: ProductionItem, name: string, population: number): string =>
  item.kind === 'Unit' && item.unit === 'Settler'
    ? `Settlers cost 1 population, so a city must reach size ${population} before it can build one.`
    : item.kind === 'Unit'
      ? population > 2
        ? `Two ${pluralUnit(name)} come together and cost 2 population (Mass Conscription), so a city must reach size ${population} before it can train them.`
        : `${name} costs 1 population (Mass Conscription), so a city must reach size ${population} before it can train one.`
      : `${name} needs a city of population ${population} or more to build.`;


const NO_ORDERS: Order[] = [];
/** `ItemArt` sizes: a build row's picture draws at 52 px, a held-back newer unit's at 40. */
const ROW_ART = 42;
const BETTER_ART = 31;

export function CityPanel({ city: standing, view }: { city: CityView; view: PlayerView }) {
  const alarmed = useCityAlarms().some((a) => a.cityId === standing.id);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS;
  const city = useMemo(() => cityAfterOrders(view, standing, orders), [view, standing, orders]);
  const [razeConfirmCity, setRazeConfirmCity] = useState<number | null>(null);
  const razeConfirm = razeConfirmCity === city.id;
  const razeButton = useFocusBack();
  useEffect(() => {
    setRazeConfirmCity((prev) => (prev === city.id ? prev : null));
  }, [city.id]);
  const wonderWhere = (tile: CityView['pos']) => improvementWhere({ tile }, city.pos);
  /** An improvement names its tile ("Mine — Iron, 2 tiles NE"); every other item keeps its own name. */
  const itemName = (item: ProductionItem, faction?: Faction): string => item.kind === 'Improvement'
    ? improvementTitle(item, city.pos, view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource)
    : item.kind === 'Wonder'
      ? `${baseItemName(item, faction)} · ${wonderWhere(item.tile)}`
    : baseItemName(item, faction);
  /** A tile-placed item's place in brackets, "Farm, Wheat (1 tile W)": inside a sentence, or where dots part one item from the next. */
  const placedName = (item: ProductionItem): string => item.kind === 'Wonder' ? `${baseItemName(item, faction)} (${wonderWhere(item.tile)})`
    : item.kind === 'Improvement' ? `${improvementName(item.improvement, view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource)} (${improvementWhere(item, city.pos)})`
    : baseItemName(item, faction);
  const isWall = (item?: ProductionItem | null) => item?.kind === 'Building' && item.building === 'Walls';
  const reinforcing = (item?: ProductionItem | null) => city.walls && isWall(item);
  const isUpgradeWalls = (item: ProductionItem): boolean => item.kind === 'Building' && item.building === 'UpgradeWalls';
  /** How many Upgrade Walls the queue may hold: every stack left to +50% (core validates the same). */
  const wallsUpgradesLeft = Math.max(0, MAX_WALL_UPGRADES - (city.walls_upgrades ?? 0));
  /** The name of the `nth` (1-based) Upgrade Walls in the plan: each queued copy adds the next +10%. */
  const nthWallsUpgradeName = (nth: number): string => wallsUpgradeName((city.walls_upgrades ?? 0) + nth - 1, itemName({ kind: 'Building', building: 'Walls' }, view.players.find((p) => p.id === city.owner)?.faction));
  const industryMode = isIndustryMode(view);
  const nextWalls = [...city.detail?.options ?? [], ...city.detail?.unavailable ?? []].find((o) => isUpgradeWalls(o.item))?.gain?.walls;
  /** ". Your Forge is waiting for Coal" after what the city's works do, while any of that kind wait. */
  const worksWait = (good: 'Steel' | 'Machines'): string | null => {
    const stock = spend.forecast(), waiting = waitingWorks(stock.find((s) => s.kind === good), view.players.find((p) => p.id === view.me)?.faction, stock);
    return waiting && `. ${waiting}`;
  };
  const summaryOf = (item: ProductionItem, faction?: Faction): string => reinforcing(item) ? 'Restore wall health after combat' : !isUpgradeWalls(item) ? itemSummary(item, faction, industryMode, view.research?.known)
    : `+${nextWalls?.added ?? '10%'} ${baseItemName({ kind: 'Building', building: 'Walls' }, faction)} health (stacks up to ${nextWalls?.most ?? '+50%'})`;
  // The owner's own Walls name in every sentence; the repair timing lives in the Guide (#2183).
  const descriptionOf = (item: ProductionItem, faction?: Faction): string => reinforcing(item) ? 'Use this turn’s output to repair damage after combat. Repairs stop when the bar is full.' : !isUpgradeWalls(item) ? itemDescription(item, faction, industryMode)
    : `Adds ${nextWalls?.added ?? '10%'} ${baseItemName({ kind: 'Building', building: 'Walls' }, faction)} health, up to ${nextWalls?.most ?? '50%'}, and repairs the ${baseItemName({ kind: 'Building', building: 'Walls' }, faction)} immediately.`;
  /** The production meter's label is one line, so an improvement or a placed site uses the short form ("Quarry, Stone NE", "Yam Relay Station W"). */
  const meterName = (item: ProductionItem): string => item.kind === 'Improvement'
    ? improvementShortTitle(item, city.pos, view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource)
    : item.kind === 'Wonder' ? `${baseItemName(item, owner?.faction)} ${bearing(city.pos, item.tile)}`
    : item.kind === 'Building' && item.building === 'UpgradeWalls' ? nthWallsUpgradeName(1)
    : reinforcing(item) ? `Reinforce ${itemName(item, owner?.faction)}` : itemName(item, owner?.faction);
  const improve = useGame((s) => s.improve);
  const place = useGame((s) => s.place);
  const applyPlacePick = useRef<() => void>(() => {});
  useEffect(() => applyPlacePick.current(), [place?.pick]);
  const setImproveHover = (hover: CityView['pos'] | null, fertilizer?: boolean) => {
    const s = useGame.getState();
    if (s.improve.hover?.q !== hover?.q || s.improve.hover?.r !== hover?.r || s.improve.fertilizer !== fertilizer)
      s.set({ improve: { ...s.improve, hover, fertilizer } });
  };
  useEffect(() => () => { const s = useGame.getState(); if (s.improve.hover || s.improve.pick) s.set({ improve: { hover: null, pick: null } }); }, []);
  /** Why the card just clicked can't be built. A queue confirmation never inserts a line: it shows on the Queue button itself. */
  const [notice, setNotice] = useState<{ city: number; key: string; text: string; tone: 'good' | 'bad' } | null>(null);
  /** Why a blocked queue move or remove was refused, shown in place inside the queue section. */
  const [queueNotice, setQueueNotice] = useState<{ city: number; queueSig: string; text: string } | null>(null);
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const client = useGame((s) => s.client);
  const editOrders = useGame((s) => s.editOrders);
  // Hovering the territory bar highlights the tile its next growth claims.
  const territory = useGame((s) => s.territory);
  const setTerritory = (patch: Partial<typeof territory>) => { const s = useGame.getState(); s.set({ territory: { ...s.territory, ...patch } }); };
  const setTerritoryOpen = (open: boolean) => setTerritory({ open, claimHover: territory.claimHover });
  const setClaimHover = (claimHover: boolean) => setTerritory({ claimHover });
  useEffect(() => () => { const s = useGame.getState(); if (s.territory.open || s.territory.claimHover) s.set({ territory: { open: false, claimHover: false } }); }, []);
  const owner = view.players.find((p) => p.id === city.owner);
  /** The faction whose own names its buildings wear; unknown for an empire you have not met (`unmetTeam`). */
  const shownFaction = unmetPlayer(view, city.owner) ? undefined : owner?.faction;
  const based = (view.aircraft ?? []).filter((a) => a.city === city.id);
  const airHeld = useGame((s) => s.airHeld[view.me]);
  const selection = useGame((s) => s.selection);
  const acceptedOrders = orders.filter((_, i) => !errors.some((e) => e.index === i));
  const hangarCap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
  const fire = city.visible ? cityFireStatus(view, city) : null;
  const heal = city.visible ? cityHealStatus(city) : null;
  // Rules 141: at 0 health with nobody inside, every hit kills population.
  const observerActive = useGame(isReadOnlyObserver);
  const godView = useGame(isGodView), watching = useGame(isReadOnlyObserver);
  // Apply contact limits before removing the watched seat’s identity.
  // A queued War shows the city's unique landmarks, but not who owns it.
  const landmarks = hideUnmetLandmarks(view, withDeclaredWars(view, orders, errors));
  const reader = observerActive ? unseated(landmarks) : landmarks;
  const exposed = cityExposedLine(reader, city);
  const noGold = isNoGoldPlayer(view);
  // Your own city's bounty is what a captor would take: noise until it is worth defending over.
  const bounty = captureBounty(view, city), bountyPays = bountyUnit(view, city);
  const col = playerInk(city.owner);
  const d = city.detail;
  const ledger = useMemo(() => (d ? goldLedger(view, orders, errors) : { total: 0, sales: 0, purchases: 0 }), [d, view, orders, errors]);
  // This turn's trades may not repeat, so a forecast for later leaves them out and says so.
  const beforeTrades = ledger.sales > 0 || ledger.purchases > 0 ? ' before market trades' : '';
  const purchases = useMemo(() => purchasePreviews(client, city, view, orders, errors), [client, city, view, orders, errors]);
  // Build and purchase refusals appear beside the orders. Other refusals stay at the foot.
  const productionErrs = errorsWhere(orders, errors, (o: Order) => isProductionOrder(o, city.id));
  const errs = errorsWhere(orders, errors, (o: Order) => orderCity(o) === city.id && !isProductionOrder(o, city.id) && o.type !== 'PursueMission' && o !== purchases.buying);
  const panel = useRef<HTMLDivElement>(null);
  // The governor's question stands on the build list, in the Forge's own row, and takes Return while nothing more urgent does.
  const asking = !observerActive && !!openForgeAsk(view, orders, errors, { kind: 'city', id: city.id });
  const askLeads = asking && !!leadingAsk(useGame.getState());
  useForgeAsk(asking ? city.id : null, view.me);
  const placementReturnScroll = useRef<{ city: number; top: number } | null>(null);
  useLayoutEffect(() => {
    if (place || placementReturnScroll.current === null || !panel.current) return;
    const saved = placementReturnScroll.current;
    placementReturnScroll.current = null;
    if (saved.city === city.id) {
      panel.current.scrollTop = saved.top;
    }
  }, [place, city.id]);
  /** The Queue button just pressed says "Queued #2" for a moment, in place (no layout change). */
  const [flash, setFlash] = useState<{ city: number; key: string; label: string; name?: string } | null>(null);
  // Shift+click Build queues with a mouse; a device with a touch screen (even beside a trackpad) keeps a + Queue button per card.
  const touch = useCoarsePointer(true);
  // Words follow the main pointer: a finger taps, a mouse clicks.
  const tap = useCoarsePointer();
  const flashTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(flashTimer.current), []);
  // Queueing grows the queue list above the build cards. Whatever the pointer was on keeps its place: the panel
  // scrolls by exactly how far that card moved (or, if the card left the list, the card after it), so a second
  // click in a row lands where the first one did.
  const anchor = useRef<{ el: HTMLElement; next: HTMLElement | null; top: number; nextTop: number } | null>(null);
  const keepInPlace = (from: Element | null | undefined) => {
    const el = from?.closest<HTMLElement>('.production-choice, .wtb-row');
    if (!el || !panel.current) { anchor.current = null; return; }
    const cards = [...panel.current.querySelectorAll<HTMLElement>('.production-choice, .wtb-row')];
    const next = cards[cards.indexOf(el) + 1] ?? null;
    const held = anchor.current = { el, next, top: el.getBoundingClientRect().top, nextTop: next?.getBoundingClientRect().top ?? 0 };
    // A click that changes nothing must not move a later render. The timer can't run before this click's own work is
    // drawn, however long that takes on a slow computer (#5119).
    setTimeout(() => { if (anchor.current === held) anchor.current = null; }, 250);
  };
  useLayoutEffect(() => {
    const a = anchor.current;
    if (!a) return;
    anchor.current = null;
    const scroller = panel.current;
    if (!scroller) return;
    const moved = a.el.isConnected ? a.el.getBoundingClientRect().top - a.top : a.next?.isConnected ? a.next.getBoundingClientRect().top - a.nextTop : 0;
    if (Math.abs(moved) >= 1) scroller.scrollTop += moved;
  });
  // The sticky head's height, published for the sticky "where to build" heads that stack under it.
  useLayoutEffect(() => {
    const scroller = panel.current, head = scroller?.querySelector<HTMLElement>('.cp-head');
    if (!scroller || !head) return;
    const publish = () => scroller.style.setProperty('--cp-head-h', `${head.offsetHeight}px`);
    publish();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(publish);
    observer.observe(head);
    return () => observer.disconnect();
  }, [city.id]);
  // An idle city with nothing queued: choosing is the next decision, so show the picker heading and as many
  // cards as fit below the sticky head. Leave taller panels at their current position when three cards fit.
  useLayoutEffect(() => {
    const scroller = panel.current, dd = city.detail;
    if (city.owner !== view.me || !scroller || !dd || dd.producing || dd.production_queue?.length) return;
    if (orders.some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id)) return;
    revealIdleProductionPicker(scroller);
  }, [city.id, city.owner, view.me]);
  // A production warning that appears while the panel is scrolled to the build list would sit half under the
  // sticky head: scroll it whole into view once.
  const shownWarning = useRef<string | null>(null);
  useLayoutEffect(() => {
    const scroller = panel.current, warning = scroller && firstProductionWarning(scroller);
    const key = warning ? `${city.id}:${warning.textContent}` : null;
    if (key === shownWarning.current) return;
    shownWarning.current = key;
    if (scroller && warning) revealBelowStickyHead(scroller, warning);
  });
  // The star marks the original capital for the whole game (the scoring rule), not the current capital. In the common case, your own
  // founding city, the line is a tooltip so it costs the build list no room; any other original capital prints it under the head.
  const capMark = capitalMark(reader, city);
  const capKicker = (placement: 'right' | 'bottom') => capMark
    ? <Tip content={capitalLine(reader, capMark)} placement={placement}><CapitalStarGlyph mark={capMark} size={11} /></Tip> : <KickerDot />;
  // A replacement capital says what it is on hover: it is the current capital, but capturing it scores nothing.
  const replacedLine = replacementKickerLine(view, city);
  const ownerName = owner ? empireOfPlayer(view, owner.id) : 'the unknown';
  const kickerLabel = !observerActive && city.owner === view.me ? isOccupied(city) ? <>Occupied city</> : <>Your {city.visible && city.is_capital ? 'capital' : 'city'} <PlayerBadge id={city.owner} /></>
    : <>{city.visible && city.is_capital ? 'Capital' : 'City'} of {unmetPlayer(view, city.owner) ? UNKNOWN_EMPIRE : <>{ownerName !== withThe(ownerName) && 'the '}<PlayerBadge id={city.owner} /> {ownerName}</>}</>;
  // The sticky head: name, three numbers and, for a city you can see into, its yields row, so scrolling to the build
  // cards never hides what the city makes (the 1000x600 laptop opened an idle city with the yields scrolled away).
  const cityArticle = cityHistory.get(city.name);
  const headWith = (yieldsRow?: ReactNode) => (
    <div className="cp-head">
      <div className="cp-kicker">
        {capKicker('right')}
        {replacedLine ? <Tip content={replacedLine} placement="right"><span data-testid="city-replacement">{kickerLabel}</span></Tip> : kickerLabel}
        {capKicker('bottom')}
      </div>
      {city.owner !== view.me && city.has_forge && <small>{city.visible ? 'Has a Forge or its upgrade' : 'Had a Forge or its upgrade when last seen'}</small>}
      <div className="cp-name">{cityArticle ? <button className="city-history" aria-label={cityArticle.title} onClick={() => useGuide.getState().show('history', cityArticle.title)}>{city.name}</button> : city.name}</div>
      {!city.visible && city.population_known && (
        <div className="cp-meta">
          <span className="cp-population" title={`${city.population} population`}>
            <span className="cp-pop" style={{ color: inkOn(col) }}>{city.population}</span> population
          </span>
        </div>
      )}
      {city.visible && (() => {
        const hasWallsBar = (city.walls_max_hp ?? 0) > 0;
        // Only Byzantium's Walls read "Breached", so before contact the row stays out (#2805).
        const breachedConstantinople = !!landmarks.cities.find((c) => c.id === city.id)?.constantinople_walls && !hasWallsBar;
        const showWallsMeta = hasWallsBar || breachedConstantinople;
        return <div className={showWallsMeta ? 'cp-meta cp-meta-walls' : 'cp-meta'}>
          <span className="cp-population" title={`${city.population} population`}>
            <span className="cp-pop" style={{ color: inkOn(col) }}>{city.population}</span> population
          </span>
          <Tip content={<CityStrengthTip parts={cityStrengthParts(view, city)} />}>
            <span className="lbl">Strength</span>
            <b>{city.strength}</b>
          </Tip>
          {showWallsMeta && <span className="cp-break" aria-hidden="true" />}
          {/* With Walls, the two bars line up as label | bar | number columns, however long the faction's name (#2183). */}
          {(() => {
            const wallsName = baseItemName({ kind: 'Building', building: 'Walls' }, shownFaction);
            const health = <Tip content={`City health ${city.hp} of ${city.max_hp}. ${CITY_HEAL_RULE}`}>
              <span className="lbl">Health</span>
              <CityMeter kind="health" value={city.hp} max={city.max_hp} />
              <b>{city.hp}</b>
            </Tip>;
            if (!showWallsMeta) return health;
            return <span className="cp-bars">
              <Tip content={(hasWallsBar ? `${wallsBarLine(city, wallsName)} ` : '') + wallsBarRule(city, wallsName)}>
                <span className="lbl" data-testid="city-walls-label">{wallsName}</span>
                {hasWallsBar ? <>
                  <CityMeter kind="walls" className={city.walls ? undefined : 'unfinished'} value={city.walls_hp ?? 0} max={city.walls_max_hp ?? 0} />
                  <b data-testid="city-walls-bar">{city.walls_hp ?? 0}</b>
                </> : <b className="cp-breached" data-testid="city-walls-bar">Breached</b>}
              </Tip>
              {health}
            </span>;
          })()}
        </div>;
      })()}
      {yieldsRow}
    </div>
  );
  const head = headWith();

  // Egypt's Royal Tomb work: none of its cities builds or grows (core `economy`), and every panel says so.
  const tombStopped = city.owner === view.me && tombOnAfterOrders(view, orders);
  const fallLine = capitalFallLine(reader, city);
  const queuedRaze = city.owner === view.me ? queuedRazeOrder(orders, city.id) : undefined;
  const effectiveRazing = queuedRaze ? queuedRaze.razing !== false : Boolean(city.razing);
  const showingRazing = city.owner === view.me ? effectiveRazing : Boolean(city.visible && city.razing);
  const projectedRazePop = city.owner === view.me ? projectedPopulationForRaze(city, orders, tombStopped, view) : city.population;
  const razeTurns = Math.max(1, projectedRazePop);
  const reward = razeReward(view, city, orders);
  const turnLabel = razeTurns === 1 ? '1 turn left' : `${razeTurns} turns left`;
  // Healing, fire and bounty scroll with the list instead of riding in the sticky head: the head stays a name and three numbers, so the build cards keep the room.
  const status = (
    <>
      {showingRazing && <div className="cp-status cp-exposed" data-testid="city-razing-status">
        <span>Razing — loses 1 population/turn ({turnLabel}){city.owner === view.me && reward ? ` · +${RULES.razeGoldPerPopulation} ${reward}/turn` : ''}</span>
      </div>}
      {capMark && !(capMark.founder === reader.me && city.owner === reader.me) && <div className="cp-capital"><CapitalNote view={reader} mark={capMark} testId="city-capital" /></div>}
      {city.owner === view.me && missionSummary(view, orders).refused.filter((n) => n.refused!.order.city === city.id).map((n) => <RefusedMission key={`refused-${n.chapter}-${n.route}`} view={view} node={n} />)}
      {/* Mission trees: the mission this city hosts, and any that score while it is held. */}
      {cityMissionLines(reader, city.id, orders).map(({ text, slot }) => {
        const line = <><Icon name={MISSION_ICON} size={16} /><span className="cp-mission-text">{text}</span></>;
        return slot ? <button key={text} type="button" className="cp-capital cp-goal-city cp-mission" data-testid="city-mission" onClick={() => { openMissions({ slot }); feel.select(); }}>{line}<span aria-hidden="true">›</span></button>
          : <div key={text} className="cp-capital cp-goal-city" data-testid="city-mission">{line}</div>;
      })}
      {/* Rome's Colonia and Egypt's tomb: public goal cities, named with whose goal it is and who scores now. */}
      {goalCitiesAt(reader, city.id).map((g) => <div key={g.kind} className="cp-capital cp-goal-city" data-testid={`city-goal-${g.kind}`}>
        <Icon name={GOAL_CITY_ICON[g.kind]} size={16} /><span>{goalCityLine(reader, g)}</span>
      </div>)}
      {tombStopped && (() => {
        const plan = city.detail ? plannedGrowth(view, city, orders) : null;
        return <div className="cp-capital cp-goal-city cp-tomb-work" data-testid="city-tomb-work"><Icon name="goal-royal-tomb" size={16} /><span>{tombCityNote(plan?.growth?.state === 'growing', plan?.turns === 1)}</span></div>;
      })()}
      {/* The fall of Constantinople: a Byzantine capital says what taking it does, to everyone. */}
      {fallLine && <div className="cp-capital cp-goal-city" data-testid="city-capital-fall"><Icon name="capital" size={16} /><span>{fallLine}</span></div>}
      {/* Your own city: an offer running on it, or what a Byzantium would pay for it now. */}
      {city.owner === view.me && <CityBuy view={view} city={city} />}
      {exposed && <Tip as="div" className="cp-status cp-exposed" content={BOMBARD_RULE}><span data-testid="city-exposed">{exposed}</span></Tip>}
      {(fire || heal || bounty !== null || city.greece_captive_at_risk) && <div className="cp-status">
        {heal && <Tip as="div" className="cp-healing-wrap" content={CITY_HEAL_RULE}>
          <ProgressBar className="cp-healing" testId="city-heal" subject={city.id} name="City healing"
            label={heal.blocked ? 'Healing' : `Healing · ${heal.text.replace(/^Heals /, '')}`} color={healthColor(city.max_hp > 0 ? city.hp / city.max_hp : 1)} tone={heal.blocked ? 'paused' : 'good'}
            value={city.hp} max={city.max_hp} turns={heal.blocked ? heal.text : undefined} />
        </Tip>}
        {fire && <Tip content={CITY_STRIKE_RULE}>
          <span className={`cp-fire ${fire.fires ? 'fires' : 'quiet'}`} data-testid="city-fire">{fire.text}</span>
        </Tip>}
        {bounty !== null && bountyPays && <Tip content="A Swiss city pays its captor treasury × this city's share of the empire's population, doubled for a capital, at most the whole treasury.">
          {/* From the viewer's side: a prize to take from a rival, a loss to defend at home. */}
          <span className={`cp-bounty ${owner?.team === view.team ? 'risk' : 'gain'}`}>
            <span aria-hidden="true"><ToneIcon tone={owner?.team === view.team ? 'bad' : 'good'} /> </span>Capture bounty ~<Amount n={bounty} unit={bountyPays} />
          </span>
        </Tip>}
        {bounty !== null && !bountyPays && <span data-testid="no-bounty">You gain no Food for capturing it: you have no unoccupied city.</span>}
        {city.greece_captive_at_risk && <span className="cp-captive-risk">If a rival captures this city: +1 free technology for them</span>}
      </div>}
    </>
  );

  if (!d) {
    const teammate = owner?.team === reader.team;
    return (
      <div className="panel city-panel" style={{ ['--pc' as string]: col }}>
        {head}
        {status}
        {(teammate || !city.visible) && <div className="hint">
          {teammate ? (
            <>
              Managed by {owner?.name}.{' '}
            </>
          ) : (
            <>{city.walls && <span data-testid="city-fog-walls">{baseItemName({ kind: 'Building', building: 'Walls' }, shownFaction)} {wallLevelLabel(Math.max(1, city.walls_level ?? 1))}. </span>}{city.population_known ? 'Out of sight: owner, population and Walls are current; other details may be old.' : 'Out of sight: other details may be old.'}</>
          )}
        </div>}
        {!teammate && !observerActive && <ForeignCityActions city={city} view={view} />}
      </div>
    );
  }

  const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
  // An occupied city doesn't grow, razed or not: its garrison is what must stay.
  const razePause = isOccupied(city) ? ', your army must stay' : ', growth paused';
  const razeToggleRow = (() => {
    if (city.razing) {
      if (queuedRaze && queuedRaze.razing === false) {
        return <div className="raze-row">
          <p>Stopping raze this turn: remaining {city.population} population kept{isOccupied(city) ? '' : ', growth resumes'}.</p>
          <button className="btn" aria-label="Undo stop razing" onClick={() => editOrders((list) => withoutRaze(list, city.id))}>Stop ordered · Undo</button>
        </div>;
      }
      return <div className="raze-row">
        <p>Razing is on: loses 1 population each turn ({turnLabel}){razePause}{reward ? `, +${RULES.razeGoldPerPopulation} ${reward}/turn.` : '.'}</p>
        <button className="btn" disabled={view.finished} onClick={() => editOrders((list) => withRaze(list, city.id, false), 'commit')}>Stop razing</button>
      </div>;
    }
    if (queuedRaze && queuedRaze.razing !== false) {
      return <div className="raze-row">
        <p>Razing starts this turn: −1 population/turn ({turnLabel}){razePause}{reward ? `, +${RULES.razeGoldPerPopulation} ${reward}/turn.` : '.'}</p>
        <button className="btn" aria-label="Undo raze" onClick={() => editOrders((list) => withoutRaze(list, city.id))}>Raze ordered · Undo</button>
      </div>;
    }
    return <div className="raze-row">
      <p><RazeForecast turns={razeTurns} reward={reward} occupied={isOccupied(city)} /></p>
      <button ref={razeButton.ref} className="btn danger" disabled={view.finished || !!d.raze_blocker} onClick={() => setRazeConfirmCity(city.id)}>Raze city</button>
    </div>;
  })();
  // One compact block: the confirm replaces the idle row in place, so a captured city's build list sits no lower than it must.
  const razeControl = d.captured && city.owner === view.me && !city.original_capital && <section className="cp-block cp-raze" data-testid="city-raze">
    <div className="cp-sub">Raze</div>
    {city.raze_progress && <p>{city.name} adds {city.raze_progress[1]} population to Avenge the envoys once it is gone. Keep your garrison here until then.</p>}
    {d.raze_blocker && !city.razing && <p role="note" className="prod-blocked">{d.raze_blocker}</p>}
    {razeConfirm && !effectiveRazing ? (
      <RazeConfirm
        view={view}
        city={city}
        orders={orders}
        reward={reward}
        onCancel={() => { razeButton.back(); setRazeConfirmCity(null); }}
        onConfirm={() => {
          editOrders((list) => withRaze(list, city.id, true), 'commit');
          setRazeConfirmCity(null);
        }}
      />
    ) : razeToggleRow}
  </section>;
  const pendingQueue = orders.some((o) => (o.type === 'SetProductionQueue' || o.type === 'SetProduction') && o.city === city.id);
  const producing = effectiveProduction(orders, city.id, d.producing);
  const spend = pendingSpend(view, orders, errors);
  /** What starts or waits first when the turn ends, while nothing is in production. A build bought this turn is no longer in the queue then. */
  const waiting = producing ? null : waitingBuild(view, city, spend);
  const waitingQueue = !!waiting;
  /** The place in `queue` of the build in "Now producing": only the builds after it are listed. */
  const nowAt = producing ? 0 : waiting ? queue.findIndex((q) => sameItem(q, waiting.item)) : queue.length - 1;
  const behind = queue.length - 1 - nowAt;
  /** A waiting queue banks Production only up to its first item's cost (core `bank_cap`). */
  const waitingCap = waiting ? d.options.find((o) => sameItem(o.item, waiting.item))?.cost ?? d.idle_production_cap : null;
  const buildChanged = pendingQueue && !(sameItem(producing, d.producing) || (!producing && !d.producing));
  const pendingItem = buildChanged ? producing : null;
  const option = producing ? d.options.find((o) => sameItem(o.item, producing)) : null;
  // The build, a Raze and the Royal Tomb as ordered this turn: the forecast every surface shows.
  const { planned: yields, surplus, growth, turns: buildTurns } = plannedGrowth(view, city, orders);
  const eaten = foodEaten(city);
  // The Nile (core `economy::nile`): while an Egyptian city builds anything but Grow, its surplus Food is already
  // converted in the yields, so the Production total is the progress from Food and the converted Food is on its own line.
  // Food stored earlier can still cover the next growth (a trained Settler lowers the threshold), so it can grow then.
  const egyptBuilding = owner?.faction === 'Egypt' && !!producing && !isGrow(producing);
  const egyptProgress = Math.max(0, yields.total.production);
  /** A project's per-turn result: Germany's Gold or Science, or how soon Grow grows the city. */
  const projectRate = (item: ProductionItem & { kind: 'Project' }, y: typeof yields): string => projectRateText(item.project, y, owner?.faction, city.population, d);
  const growOption = owner?.faction === 'Egypt' ? d.options.find((o) => isGrow(o.item)) ?? null : null;
  // The Royal Tomb also takes it with nothing queued, or on Grow.
  const nileSurplus = (egyptBuilding ? nileBuildFood(yields) : 0) + (tombStopped ? tombFood(yields) : 0);
  const storedProduction = pendingItem ? option?.production_stored ?? 0 : d.production_stored;
  const productionWarning = cityProductionWarning(city, orders, owner?.faction, view, spend);
  // A queued build that nothing blocks is not a warning: it is drawn neutral, not red (#2051).
  const headStarts = !!waiting && !waiting.block;
  const unlockItems = growth?.unlocks ?? [];
  const unlockNames = unlockItems.map((item) => itemName(item, owner?.faction)).join(', ');
  // One rule, one wording (legatum-ui): "Grows to N · unlocks X" everywhere this is shown
  // (the turn report and the growth celebration moment use the same "unlocks X" phrase).
  // Population is territory: the growth bar is the territory bar, and each growth claims a tile.
  const claim = claimSummary(city, view);
  const reach = cityReach(view, city);
  // The rule behind the claim lives in this phrase's tooltip: ring order, then the focus (an auto focus).
  const focusReason = yields.focus_reason.split(';')[0] ?? '';
  const claimTip = claim ? <Tip content={<span data-testid="claim-rule">
    <Amounts text={`Ring ${claim.ring}. ${claim.worked ? `Worked as soon as it is claimed: ${claim.effect}.` : claim.handoffTo ? `Beyond ${reach} tiles from this city: ${claim.handoffTo} takes over and works it at the end of the turn.` : `Beyond ${reach} tiles from the city: claimed but not worked. It keeps rivals out.`} `} />
    {view.players.find((p) => p.id === city.owner)?.faction === 'Egypt'
      ? `Claims the nearest ring first, then the best tile for Food, whatever the city builds. ${TILE_PRIORITY_INFO.Growth}`
      : <>
        {`Claims the nearest ring first, then the best tile for your focus (${yields.focus}${focusReason.startsWith('building') ? `, from ${focusReason}` : `, ${focusReason}`}). `}
        {`${yields.focus} is this city's focus, and you never set it by hand. It follows what the city builds: military units and world wonders favour Production, a Settler at population 1 favours Food. ${TILE_PRIORITY_INFO[yields.focus]}`}
      </>}
    {pendingQueue && ' Preview after Ready.'}
  </span>}>{claim.text}</Tip> : null;
  // Under the bar: what the claim adds, as icons with counts (or that it only blocks rivals).
  const claimFoot = growth?.state === 'starving' || !claim ? undefined : claim.worked
    ? <><span className="cp-next-tile">Next tile</span>{YIELD_KEYS.filter((k) => claim.yields[k] !== 0).map((k) => <span key={k} className="cp-claim-yield"><Quantity plus value={claim.yields[k]} unit={YIELD_LABEL[k] as AmountUnit} /></span>)}
        {YIELD_KEYS.every((k) => claim.yields[k] === 0) && <span className="muted">no yield</span>}</>
    : <span className="muted">Next tile · {claim.effect}</span>;
  const growthLabel = growth?.state === 'starving' ? 'Starving'
    : <span className="cp-grow-label">Grows to {city.population + 1}{claimTip && <> · {claimTip}</>}{unlockItems.length > 0 && <> · <Tip content={unlockItems.map((item) => unlockReason(item, itemName(item, owner?.faction), city.population + 1)).join(' ')}>unlocks {unlockNames}</Tip></>}</span>;
  const growthLabelText = growth?.state === 'starving' ? 'Starving' : `Grows to ${city.population + 1}${claim ? ` · ${claim.text}` : ''}${unlockNames ? ` · unlocks ${unlockNames}` : ''}`;
  const counts = territoryCounts(d);
  const ownedWonders = cityWonders(view, city);
  const foodTaken = foodTakenBy(city.name, { tomb: tombStopped && growth?.state !== 'shortage', build: nileSurplus > 0 });
  const growthTurns = effectiveRazing && d.resistance === 0 ? 'Paused'
    : growth?.state === 'resisting' ? 'Paused'
    : growth?.state === 'starving' ? `−1 population in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}`
    : growth?.state === 'growing' ? `${growth.turns} turn${growth.turns === 1 ? '' : 's'}`
    : foodTaken ? foodTaken.word
    : growth?.state === 'shortage' ? 'Short of Food' : 'Not growing';
  // Egypt builds with surplus Food, so a city without any can only buy what adds Food.
  const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
  const corruptHelp = foodHelp(view, city, orders, errors, yields.total.food);
  const foodAdvice = corruptHelp ? ` ${foodHelpShort(corruptHelp)}`
    : owner?.faction !== 'Egypt' ? ' Build a Farm or a Granary to add Food.'
    : d.options.some((o) => sameItem(o.item, granary) && o.buy_cost !== null) ? ` Buy a ${itemName(granary, 'Egypt')} to add Food.` : '';
  // Why the city isn't growing, or null while it grows: the breakdown's note and the bar's hover line.
  const growthHeld = effectiveRazing && d.resistance === 0 ? `Growth is paused while ${city.name} is being razed.`
    : growth?.state === 'starving' ? `${corruptHelp ? '' : 'Stored Food runs out and '}${city.name} loses 1 population in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}.${foodAdvice}`
    : growth?.state === 'resisting' ? (d.resistance === 1 ? 'No growth during resistance (1 turn).' : `No growth during resistance (${d.resistance} turns).`)
    : growth?.state === 'growing' ? null
    : foodTaken ? foodTaken.why
    : owner?.faction === 'Egypt' ? `${city.name} has no surplus Food, so it can't build or grow.${foodAdvice}`
    : `A city grows when it has Food left after its people eat.${foodAdvice}`;
  const growthTip = (
    <div className="bd">
      <div className="bd-title">Growth</div>
      <div className="bd-row"><span>Food per turn</span><span>{yields.total.food + nileSurplus}</span></div>
      {eaten > 0 && <div className="bd-row"><span>Eaten (2 per population)</span><span className="neg">−{eaten}</span></div>}
      <div className="bd-row bd-total"><span>Surplus</span><span>{surplus + nileSurplus}</span></div>
      {nileSurplus > 0 && <div className="bd-row"><span>Goes into the {tombStopped ? 'Royal Tomb' : itemName(producing!, owner?.faction)}</span><span>−{nileSurplus} Food{tombStopped ? '' : `, +${egyptProgress} progress`}</span></div>}
      {nileSurplus > 0 && <div className="bd-row bd-total"><span>Left to grow</span><span>{surplus}</span></div>}
      <div className="bd-row"><span>Stored</span><span><Amount n={`${d.food_stored}/${d.growth_threshold}`} unit="Food" /></span></div>
      <div className="bd-note"><Amounts text={growthHeld ?? `Grows at ${d.growth_threshold} Food. The first growth costs ${FIRST_GROWTH} Food. After that, each growth costs ${GROWTH_BASE} Food plus ${GROWTH_PER_POP} for every population above 1. Leftover Food carries over, and a city grows at most 1 population a turn. Each growth claims one more tile.`} /></div>
      {unlockItems.map((item) => <div className="bd-note" key={itemKey(item)}>{unlockReason(item, itemName(item, owner?.faction), city.population + 1)}</div>)}
      {d.growth_breakdown && <BreakdownTable b={d.growth_breakdown} title="Growth threshold" unit="Food" />}
    </div>
  );
  const faction = owner?.faction;
  // The Mongols's Yam Relay Station in its own city: a greyed card too, so the Station reads as built where it is bought.
  const hallHere = city.owner === view.me && faction === 'Mongols' && d.buildings.includes('YamRelayStation');
  const unavailable: UnavailableOption[] = [...(d.unavailable ?? []), ...(hallHere && !(d.unavailable ?? []).some((u) => sameItem(u.item, { kind: 'Building', building: 'YamRelayStation' })) ? [{ item: { kind: 'Building' as const, building: 'YamRelayStation' as const }, cost: 0, reason: `The Yam Relay Station already stands in ${city.name}`, production_banked: 0 }] : [])];
  const listOptions = cityNow(view, city, spend).detail!.options;
  const askedForge = asking ? listOptions.find((o) => sameItem(o.item, FORGE)) : undefined;
  const forgeName = itemName(FORGE, owner?.faction);
  const listUnavailable = unavailable.filter((u) => !isHired(view, u));
  const permanentLine = (items: UnavailableOption[], options: ProductionOption[] = []) => {
    const excluded = items.filter((u) => isPermanentlyUnavailable(u, faction, industryMode));
    const hasAztecHorse = faction === 'Aztecs' && [...items.map((u) => u.item), ...options.map((o) => o.item), ...d.options.map((o) => o.item)].some((item) => item.kind === 'Unit' && HORSE_MOUNTED.includes(item.unit));
    if ((!excluded.length && !hasAztecHorse) || !faction) return null;
    if (hasAztecHorse || (faction === 'Aztecs' && excluded.some((u) => u.item.kind === 'Unit' && HORSE_MOUNTED.includes(u.item.unit))))
      return 'Aztecs train no horse-mounted units (Early Tanks, Tanks and later armour allowed)';
    const rules = [...new Set(excluded.map((u) => u.reason))];
    return `Unavailable by faction rule: ${rules.join('; ')}`;
  };
  const banks = d.production_banked ?? [];
  const costOf = (item: ProductionItem) => d.options.find((o) => sameItem(o.item, item))?.cost ?? unavailable.find((u) => sameItem(u.item, item))?.cost ?? null;
  /** "120/360", or "120" alone for a build this city can't be quoted a cost for (another of your cities is making that wonder). */
  const ofCost = (progress: number, item: ProductionItem) => { const cost = costOf(item); return cost === null ? `${progress}` : `${progress}/${cost}`; };
  const bankOf = (item: ProductionItem) => banks.find((b) => sameItem(b.item, item))?.progress ?? 0;
  // Only a different unit can receive the active unit's progress. The engine's preview already
  // accounts for upgrade branches and excludes legacy purchased progress; don't rebuild that graph here.
  const carryTo = (next: ProductionOption | null | undefined) => d.producing?.kind === 'Unit' && next?.item.kind === 'Unit' && !sameItem(d.producing, next.item)
    ? Math.max(0, next.production_stored - next.production_banked) : 0;
  const pendingCarry = buildChanged ? carryTo(option) : 0;
  const whyUnavailable = (u: UnavailableOption) => unavailableText(u, city.name, city.population, growth, itemName(u.item, faction), foodTaken?.short);
  // What the turn began with, also where a stopped mission has taken a build out.
  const standingQueue = [...(standing.detail?.producing ? [standing.detail.producing] : []), ...(standing.detail?.production_queue ?? [])];
  const queueSig = queue.map(itemKey).join('|');
  const changeQueue = (items: ProductionItem[]) => { setQueueNotice(null); editOrders((o) => setProductionQueue(o, city.id, playerQueue(standing, queue, items), standingQueue), 'queue'); };
  const refuseQueueEdit = (text: string) => { feel.invalid(); setQueueNotice({ city: city.id, queueSig, text }); };
  const pendingBuy = (orders ?? []).find((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  // A building, wonder or improvement bought this turn is paid for and leaves the queue: nothing it costs holds up a change to the queue.
  const queueEditCtx = { producing: d.producing, buildings: d.buildings, options: listOptions.map((o) => (spend.buysFromQueue(city.id, o.item) ? { ...o, resource_blocker: null } : o)), unavailable: listUnavailable, nameOf: placedName };
  const append = (item: ProductionItem, from?: Element | null) => {
    const next = [...queue, item];
    keepInPlace(from);
    changeQueue(next);
    const count = next.filter((queued) => sameItem(queued, item)).length;
    setNotice(null);
    setFlash({ city: city.id, key: itemKey(item), label: count > 1 ? `Queued ×${count}` : `Queued #${next.length}`, name: itemName(item, owner?.faction) });
    clearTimeout(flashTimer.current);
    flashTimer.current = setTimeout(() => setFlash(null), 1500);
  };
  /** A Shift+click that can't queue says why on the card, in place of a greyed-out + Queue. */
  const refuseQueue = (item: ProductionItem, label: string) => {
    setFlash({ city: city.id, key: itemKey(item), label, name: itemName(item, owner?.faction) });
    clearTimeout(flashTimer.current);
    flashTimer.current = setTimeout(() => setFlash(null), 1500);
  };
  const shiftQueue = (item: ProductionItem, from: Element, duplicate = false) => {
    if (duplicate) refuseQueue(item, 'In the queue');
    else if (queue.length >= 50) refuseQueue(item, 'Queue full');
    else append(item, from);
  };
  /** "Queue all N": adds every item at once (up to the 50-item queue), with one flash on the card. */
  const appendAll = (items: ProductionItem[], key: string, from?: Element | null) => {
    const room = Math.max(0, 50 - queue.length);
    const added = items.slice(0, room);
    if (added.length === 0) { setFlash({ city: city.id, key, label: 'Queue full' }); clearTimeout(flashTimer.current); flashTimer.current = setTimeout(() => setFlash(null), 1500); return; }
    keepInPlace(from);
    setImproveHover(null);
    changeQueue([...queue, ...added]);
    setNotice(null);
    setFlash({ city: city.id, key, label: `Queued ${added.length}` });
    clearTimeout(flashTimer.current);
    flashTimer.current = setTimeout(() => setFlash(null), 1500);
  };
  /** True when it replaced the current build: that shows the G17 notice, which must not be hidden by the next decision. */
  const buildNow = (item: ProductionItem, from?: Element | null): boolean => {
    setNotice(null);
    keepInPlace(from);
    const next = queueAfterBuild(queue, producing, item);
    // Misclick guard: replacing the current build names both, with Undo (G17).
    if (producing && !sameItem(producing, item)) {
      answerDecision(`${city.name} now builds ${placedName(item)} instead of ${placedName(producing)}.${handPickNote(view, city.id, orders ?? [], item)}`, (o) => setProductionQueue(o, city.id, next, standingQueue), undefined, 'queue');
      return true;
    }
    changeQueue(next);
    return false;
  };
  /** " for 801 Gold, 10 Microchips and 10 Munitions": what buying `item` takes now. The build in progress has set its materials aside already. */
  const priceText = (item: ProductionItem, price: number | null) => price === null ? '' : ` for ${andList([`${thousands(price)} Gold`,
    ...(producing && item.kind !== 'Unit' && sameItem(producing, item) ? [] : itemCosts(view, item, owner?.faction).map((c) => `${c.amount} ${c.kind}`))])}`;
  /** What a purchase gives: "2 Conscripts", else the item. */
  const boughtName = (item: ProductionItem) => isConscript(item, owner?.faction) ? builtItemName(item, owner?.faction) : placedName(item);
  /** Buying names the city, with Undo (G17): a buy in the wrong city is easy to miss before End Turn. */
  const buy = (item: ProductionItem, price: number | null) => answerDecision(
    `Buying ${boughtName(item)} in ${city.name}${priceText(item, price)}.`, (ord) => toggleBuy(ord, city.id, item), undefined, 'purchase');
  /** A greyed-out item never adds an order; clicking it says why, on the card (never a silent bounce). */
  const refuse = (u: UnavailableOption) => {
    const why = whyUnavailable(u);
    feel.invalid();
    setNotice({ city: city.id, key: itemKey(u.item), tone: 'bad', text: `Can't build ${placedName(u.item)} yet: ${lowerFirst(why.short)}.${why.growth ? ` ${why.growth}.` : ''}` });
  };
  // A queued purchase is said under "Now producing": it lands only when the turn ends, so the panel names what the Gold buys.
  const buyRefusal = refusalOf(orders, errors, pendingBuy);
  const pendingBuyPrice = pendingBuy ? purchases.options.get(itemKey(pendingBuy.item))?.cost ?? null : null;
  const pendingBuyText = !pendingBuy ? null : buyRefusal ? `Can't buy ${placedName(pendingBuy.item)}. ${refusalLine(buyRefusal)}`
    : `Buying ${boughtName(pendingBuy.item)}${priceText(pendingBuy.item, pendingBuyPrice)}. ${isConscript(pendingBuy.item, owner?.faction) ? 'They arrive' : 'It arrives'} when the turn ends.`;
  // A newer form receives the active unit's progress; other switches keep it with the old item.
  const oldItem = d.producing;
  // Said only when progress moves somewhere: an old build's banks, or a new one resuming or carrying some.
  const switchNote = buildChanged && ((oldItem && oldItem.kind !== 'Project' && d.production_stored > 0) || (option?.production_stored ?? 0) > 0) ? upperFirst([
    pendingCarry > 0 && oldItem && producing ? `${pendingCarry} ${costYield(faction ?? 'India')} from ${theName(placedName(oldItem))} carries to ${theName(placedName(producing))}`
      : oldItem && oldItem.kind !== 'Project' && d.production_stored > 0 ? `${city.name} keeps the ${d.production_stored} ${costYield(faction ?? 'India')} already put into ${theName(placedName(oldItem))}` : null,
    !producing ? 'choose a new build' : producing.kind !== 'Project' && option ? `${placedName(producing)} ${option.production_banked > 0 ? 'resumes' : 'starts'} at ${option.production_stored}/${option.cost}` : null,
  ].filter(Boolean).join('; ')) : '';
  // No build because the city can't make what it banked (e.g. a Settler after the city shrank to 1).
  const parked = !producing && !waitingQueue ? banks.find((b) => unavailable.some((u) => sameItem(u.item, b.item))) : undefined;
  const parkedText = (() => {
    if (!parked) return null;
    const u = unavailable.find((x) => sameItem(x.item, parked.item));
    if (!u) return null;
    const why = whyUnavailable(u);
    const until = why.growth?.startsWith(`${city.name} grows to`) ? why.growth : `${city.name} can build it again (${lowerFirst(why.short)}${why.growth ? `; ${why.growth}` : ''})`;
    return `${city.name} keeps the ${parked.progress} ${costYield(faction ?? 'India')} already put into ${theName(placedName(parked.item))} until ${until}.`;
  })();
  // The Kept line skips what another line already states (the resumed build, the parked item).
  const shownBanks = banks.filter((b) => !(buildChanged && sameItem(b.item, producing)) && b !== parked);
  /** Build completes this decision; the Cities list keeps this panel reachable. */
  const advanceAfterBuild = () => {
    const s = useGame.getState();
    const pending = pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s);
    if (pending.some((decision) => decision.kind === 'city' && decision.id === city.id)) return;
    closeTips();
    document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
    if (nextInCities(pending)) return;
    s.nextDecision();
    if (!pending.length) s.select(null);
  };
  // Tile-chosen builds (the Yam Relay Station, world wonders) are placed the way Civ places a district:
  // one card per building, whose Build, Queue or Buy lights the eligible tiles on the map to click.
  const siteOptions = (building: BuildingKind) => d.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === building);
  const siteChosen = (o: ProductionOption) => queue.some((item) => sameItem(item, o.item)) || (orders ?? []).some((x) => x.type === 'BuyItem' && x.city === city.id && sameItem(x.item, o.item));
  /** One building's card: the tile already in the queue, else the one holding its progress, else any, standing for them all. */
  const siteCard = (building: BuildingKind) => siteOption(siteOptions(building), siteChosen, d.producing, view);
  /** "Plains, Wheat, 3 tiles SW": the chosen tile, as the card names it. */
  const sitePlace = (tile: CityView['pos']) => { const t = view.tiles[tileIndex(tile, view.width, view.height)]; return [t?.terrain ? TERRAIN_NAME[t.terrain] : null, t?.resource ? RESOURCE_INFO[t.resource].name : null, wonderWhere(tile)].filter(Boolean).join(', '); };
  const yamCard = listOptions.some((o) => o.item.kind === 'Wonder' && o.item.building === 'YamRelayStation') ? siteCard('YamRelayStation') : undefined;
  const placing = (building: BuildingKind) => place?.city === city.id && place.building === building;
  const startPlace = (building: BuildingKind, intent: 'build' | 'queue' | 'buy') => {
    setImproveHover(null);
    const s = useGame.getState();
    const cancel = placing(building) && place!.intent === intent;
    if (!cancel) placementReturnScroll.current = { city: city.id, top: panel.current?.scrollTop ?? 0 };
    s.set({ place: cancel ? null : { city: city.id, building, intent, pick: null } });
    if (!cancel) s.jumpTo(city.pos);
  };
  /** "Buy a tile" opens the same placement mode: the map prices every buyable tile and a click on one queues the purchase. */
  const startBuyTile = () => {
    setImproveHover(null);
    const s = useGame.getState();
    placementReturnScroll.current = { city: city.id, top: panel.current?.scrollTop ?? 0 };
    s.set({ place: { city: city.id, building: null, intent: 'tile', pick: null } });
    s.jumpTo(city.pos);
  };
  const buyTile = (slot: 'row' | 'inline' | 'territory') => !noGold && !observerActive && city.owner === view.me ? <CityBorders city={city} view={view} onChoose={startBuyTile} slot={slot} /> : null;
  // A lit tile clicked on the map becomes the order the placement was opened for (run by the effect above the early return).
  applyPlacePick.current = () => {
    if (!place?.pick || place.city !== city.id) return;
    const o = place.building
      ? siteOptions(place.building).find((x) => x.item.kind === 'Wonder' && hexEq(x.item.tile, place.pick!))
      : undefined;
    useGame.getState().set({ place: null });
    if (!o) return;
    if (place.intent === 'queue') { if (queue.length < 50) append(o.item); else refuseQueue(o.item, 'Queue full'); }
    else if (place.intent === 'buy') buy(o.item, null);
    // Placing a world wonder keeps the city panel open so the player sees it in Great Works.
    else if (!buildNow(o.item) && o.item.kind !== 'Wonder') advanceAfterBuild();
  };
  const corruptionLine = corruptionText(city.name, d.corruption);
  const supply = supplyText(view, city);
  /** A building's listed yields come before the capital takes its half. */
  const halfSent = d.capital_supply?.to ? `Half of the Production and surplus Food goes to ${view.cities.find((c) => c.id === d.capital_supply!.to!.city)?.name ?? 'your capital'}.` : null;
  const industryFood = (item: ProductionItem) =>
    owner?.faction === 'Germany' && (item.kind === 'Building' || item.kind === 'Wonder') && isProductionBuilding(item.building);
  const recipeOf = (item: ProductionItem) => industryMode && item.kind === 'Building' ? industryBuildingLine(item.building, view.research.known) : null;
  /** The details of a building row whose listed yields stand: each listed amount, then what else the building is. */
  const listedLines = (item: ProductionItem, listed: string): string[] | null => {
    if (item.kind !== 'Building' || !owner || isUpgradeWalls(item)) return null;
    const amounts = recipeOf(item) || Object.keys(BUILDING_STATS[item.building].yields).length ? listed.split(' · ').map((s) => s.split('; ')[0]!.replace(/\.?$/, '.')) : [];
    return [...amounts, ...buildingUse(item.building, owner.faction, { industry: industryMode })];
  };
  /** What a building gives this city, in the engine's own before and after (#4755, #4777). Null where its listed text stands. */
  const textHere = (item: ProductionItem, gain: BuildingGain | undefined, farms = 0, farmFood?: number) =>
    item.kind === 'Building' && owner ? buildingText(item.building, owner.faction, gain, { corrupt: !!d.corruption, industry: industryMode, recipe: recipeOf(item), farms, farmFood: farmFood ?? undefined }) : null;
  const fortName = itemName({ kind: 'Building', building: 'Walls' }, owner?.faction);
  /** `asked`: the governor's question, whose Build answers it and goes on to the next decision. */
  const renderOption = (o: ProductionOption, keeps?: string, asked = false) => {
    // A tile-chosen build not yet placed stands for every eligible tile, so it goes by its plain name.
    const name = reinforcing(o.item) ? `Reinforce ${fortName}` : o.item.kind === 'Building' && o.item.building === 'UpgradeWalls' ? wallsUpgradeName(city.walls_upgrades ?? 0, fortName) : o.item.kind === 'Wonder' && !siteChosen(o) ? baseItemName(o.item, owner?.faction) : itemName(o.item, owner?.faction);
    if (o.item.kind === 'Project') {
      const grow = isGrow(o.item);
      const positions = grow ? queue.flatMap((item, i) => sameItem(item, o.item) ? [i + 1] : []) : [];
      const key = itemKey(o.item);
      return <div className={`production-choice${grow ? '' : ' project-choice'}`} key={key} data-item={key}>
        <Tip as="div" placement="right" info={`Details of ${name}`} content={<RowDetails lines={[summaryOf(o.item, owner?.faction), descriptionOf(o.item, owner?.faction)]} />}>
          <button className="prod" aria-label={`Run ${name}`} onClick={(event) => { if (grow && event.shiftKey) { shiftQueue(o.item, event.currentTarget); } else { buildNow(o.item, event.currentTarget); } }} disabled={view.finished}>
            <span className="prod-icons"><ItemArt item={o.item} faction={owner?.faction} size={ROW_ART} /></span>
            <span className="prod-text">
            <span className="prod-head"><span className="prod-name">{name} {positions.length > 1
              ? <span className="queue-badge queue-count" title={`In the queue ${positions.length} times (positions ${positions.join(', ')})`}>×{positions.length}</span>
              : positions.map((n) => <span className="queue-badge" key={n} title={`Position ${n} in the queue`}>{n}</span>)}</span>
            {' '}<span className="prod-cost">{projectRate(o.item, o.yields)}</span></span>
            <span className="prod-effect"><Amounts text={summaryOf(o.item, owner?.faction)} /></span>
            </span>
            <span className={`prod-go${!touch && flash?.key === key && flash.city === city.id && !flash.label.startsWith('Queued') ? ' refused' : ''}`}>{!touch && flash?.key === key && flash.city === city.id ? <>{flash.label.startsWith('Queued') && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{flash.label}</> : sameItem(producing, o.item) ? 'Active' : grow ? 'Grow →' : 'Run project →'}</span>
          </button>
        </Tip>
        {grow && touch && <div className="production-secondary">
          <button className={`queue-add ${flash?.key === key && flash.city === city.id ? 'queued' : ''}`} aria-label={`Queue ${name}`} title="Add Grow to the queue; with an item after it, it grows once and starts the next item." disabled={view.finished || queue.length >= 50} onClick={(event) => append(o.item, event.currentTarget)}>
            {flash?.key === key && flash.city === city.id ? <>{flash.label.startsWith('Queued') && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{flash.label}</> : queue.length >= 50 ? 'Queue full' : '+ Queue'}
          </button>
        </div>}
        {grow && flash?.key === key && flash.city === city.id && <span className="sr-only" role="status">{flash.label.startsWith('Queued') ? `${name}: ${flash.label} in the queue` : `${name}: ${flash.label}`}</span>}
      </div>;
    }
    const imp = o.item.kind === 'Improvement' ? o.item : null;
    const site = o.item.kind === 'Wonder' ? o.item : null;
    const terrainAuto = !!imp && !o.improvement?.resource && !o.improvement?.repair;
    const resourceStack = imp && !terrainAuto && !o.improvement?.repair ? resourceStackByItem.get(itemKey(o.item)) ?? null : null;
    const resourceAuto = !!resourceStack && resourceStack.remaining.length > 0;
    const stackedImprovement = terrainAuto || resourceAuto;
    const stackCount = terrainAuto ? (terrainCounts.get(imp!.improvement) ?? 1) : resourceStack ? resourceStack.remaining.length : 0;
    const positions = terrainAuto
      ? queue.flatMap((item, i) => item.kind === 'Improvement' && item.improvement === imp!.improvement && !view.tiles[tileIndex(item.tile, view.width, view.height)]?.resource ? [i + 1] : [])
      : resourceStack
        ? queue.flatMap((item, i) => resourceStack.items.some((stacked) => sameItem(stacked, item)) ? [i + 1] : [])
        : queue.flatMap((item, i) => sameItem(item, o.item) ? [i + 1] : []);
    const active = !!producing && positions.includes(1);
    const chosen = pendingQueue && positions.length > 0;
    const unlock = view.research.unlocks.find((u) => sameItem(u.item, o.item));
    const after = unlock?.cities?.find((c) => c.city === city.id);
    const afterYields = after && yieldsAfterTombOrder(view, city, orders, after.yields_after);
    const purchase = purchases.options.get(itemKey(o.item))!;
    const { cost: price, selected: selectedBuy } = purchase;
    // Keep higher-priority refusals (such as an earlier purchase) in the tooltip.
    const refusedWalls = purchase.reason === "Walls can't be bought." && o.item.kind === 'Building' && buildingFamily(o.item.building) === 'Walls';
    const reason = refusedWalls ? wallsRefusal(name) : purchase.reason;
    // Upgrade Walls stacks: it can be queued once per upgrade left, each copy starting when the last one completes.
    const duplicate = !stackedImprovement && (o.item.kind === 'Building' || o.item.kind === 'Improvement' || o.item.kind === 'Wonder') && positions.length >= (isUpgradeWalls(o.item) ? wallsUpgradesLeft : 1);
    // G11: an item short of its strategic resource can't start now, but can wait behind other work.
    const resourceBlocked = !!o.resource_blocker && !active;
    const headOnly = queue.length === 0;
    // The card shows the item's own progress: "so far" on the active or chosen build, as the meter above says, "kept" on the rest.
    const wasActive = sameItem(o.item, d.producing);
    // By item, not `active`: a Farm card stands for one tile while the city may be building another.
    const progress = sameItem(o.item, producing) ? progressText(buildChanged ? o.production_stored : d.production_stored, 0, o.cost, true)
      : wasActive ? pendingCarry > 0 ? null : progressText(d.production_stored, d.production_stored, o.cost, false)
        : (o.production_banked ?? 0) > 0 ? progressText(o.production_stored, o.production_banked, o.cost, false) : null;
    const key = itemKey(o.item);
    // G53: every build card shows its ongoing cost. Gold/turn after sits in the tooltip, not the
    // card, to keep the card's fixed set of rows from growing per item (legatum-ui: must fit at
    // 1000x600).
    const upkeepLine = !noGold && o.upkeep ? `${upkeepText(o.upkeep)}. Gold/turn${beforeTrades} ${signed(view.economy.gold_per_turn.total)} → ${signed(o.upkeep.gold_per_turn_after)} after building.` : null;
    // A tile-chosen build (Yam Relay Station, world wonders) opens the map placement picker; terrain improvements auto-pick.
    const unplaced = !!site && !siteChosen(o);
    const placingHere = !!site && placing(site.building);
    // Progress stays with its tile, so the card says which one to choose to keep it.
    const progressAt = unplaced && progress && heldProgress(o, d.producing) > 0 ? ` on ${sitePlace(site.tile)}` : null;
    // A full queue refuses before the map opens, so a tile is never picked for an order the core would reject.
    const openPlace = (intent: 'build' | 'queue' | 'buy') => { if (intent === 'queue' && queue.length >= 50) refuseQueue(o.item, 'Queue full'); else startPlace(site!.building, intent); };
    // "Queue all N": every free tile of a terrain improvement (nearest first), every Walls stack left,
    // or unbuilt Walls with all their stacks. Shown only when it saves a click.
    const wallsLeft = isUpgradeWalls(o.item) ? Math.max(0, wallsUpgradesLeft - positions.length) : 0;
    const wallsUpgradeNext = o.item.kind === 'Building' && o.item.building === 'Walls' && positions.length === 0 && !city.walls
      && unavailable.some((u) => isUpgradeWalls(u.item) && u.prerequisite_building === 'Walls');
    const allItems: ProductionItem[] = view.finished || observerActive || city.owner !== view.me || unplaced || resourceBlocked || !!o.improvement?.repair ? []
      : terrainAuto ? terrainRemaining.get(imp!.improvement) ?? []
        : resourceStack ? resourceStack.remaining
        : wallsLeft > 0 ? Array.from({ length: wallsLeft }, () => o.item)
          : wallsUpgradeNext ? [o.item, ...Array.from({ length: wallsUpgradesLeft - queue.filter(isUpgradeWalls).length }, (): ProductionItem => ({ kind: 'Building', building: 'UpgradeWalls' }))]
            : [];
    // Keyed by kind/stack for stacked improvement cards (their item changes tile once the first is claimed), by item otherwise.
    const allKey = terrainAuto ? `all:terrain:${imp!.improvement}` : resourceStack ? `all:resource:${resourceStack.key}` : `all:${key}`;
    const allFlash = flash?.key === allKey && flash.city === city.id ? flash.label : null;
    // A card whose every copy was just queued stays for the confirmation, with nothing left to click.
    const spent = !!allFlash && allItems.length === 0;
    const baseImpName = imp ? improvementName(imp.improvement, null) : '';
    const impPlural = `${baseImpName}${/(s|Aquaculture)$/.test(baseImpName) ? '' : 's'}${resourceStack && o.improvement?.resource ? ` (${RESOURCE_INFO[o.improvement.resource].name})` : ''}`;
    const allWhat = terrainAuto || resourceStack ? `${allItems.length} ${impPlural}, nearest first,`
      : wallsUpgradeNext ? `${name} and ${allItems.length - 1} upgrade${allItems.length === 2 ? '' : 's'}` : `${allItems.length} ${fortName} upgrades`;
    // The label says what it counts where the card's name doesn't (a Walls card queues Walls and its upgrades).
    const allLabel = terrainAuto || resourceStack ? `Queue all ${allItems.length}` : wallsUpgradeNext ? `Queue ${name} + ${allItems.length - 1} upgrade${allItems.length === 2 ? '' : 's'}` : `Queue ${allItems.length} upgrades`;
    const queueAll = allItems.length > 1 || allFlash ? <button className={`queue-all${allFlash?.startsWith('Queued') ? ' queued' : ''}`} data-testid="queue-all"
      aria-label={`Queue all: ${allWhat}`} title={queue.length >= 50 ? QUEUE_FULL : `Add ${allWhat} to the end of the queue`}
      disabled={queue.length >= 50 || allItems.length < 2} onClick={(event) => appendAll(allItems, allKey, event.currentTarget)}>
      {allFlash ? <>{allFlash.startsWith('Queued') && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{allFlash}</> : queue.length >= 50 ? 'Queue full' : allLabel}
    </button> : null;
    const tile = imp?.tile ?? (unplaced ? undefined : site?.tile);
    const picked = !!improve.pick && (
      (!!tile && hexEq(improve.pick, tile))
      || (!!resourceStack && resourceStack.items.some((stacked) => stacked.kind === 'Improvement' && hexEq(improve.pick!, stacked.tile)))
    );
    // Stacked improvement cards advance to the next free tile after queueing one, so match the flash across the stack.
    const cardFlash = flash?.city !== city.id ? null
      : flash.key === key
        || (!!resourceStack && resourceStack.items.some((stacked) => itemKey(stacked) === flash.key))
        || (terrainAuto && terrainImprovementOptions.some((t) => t.item.kind === 'Improvement' && t.item.improvement === imp!.improvement && itemKey(t.item) === flash.key))
        ? flash : null;
    // Map-first: an improvement card lights its target tile on the map while hovered or focused.
    const target = tile ?? o.fertilizer_farms?.[0];
    const lightTiles = () => target && setImproveHover(target, o.fertilizer_farms?.length ? true : undefined);
    const mapHover = target ? { onPointerEnter: lightTiles, onPointerMove: lightTiles, onPointerLeave: () => setImproveHover(null), onFocus: lightTiles, onBlur: () => setImproveHover(null) } : {};
    const preview = o.improvement;
    const info = imp ? IMPROVEMENT_INFO[imp.improvement] : null;
    // The engine has already applied this people's rules to the city gain.
    const tileGain = imp && preview ? nileYields(owner?.faction, preview.gain) : null;
    const cityGain = tileGain && o.gain?.total;
    const improvementTile = imp ? view.tiles[tileIndex(imp.tile, view.width, view.height)] : undefined;
    const terrainChange = terrainAuto && preview ? terrainYieldChange(owner?.faction, improvementTile?.terrain, preview.gain) : null;
    const supplyGain = imp && preview?.resource && isStrategic(preview.resource)
      ? `+${depositSupply(preview.resource, owner?.faction, view.research.known, industryMode, improvementTile?.ground?.left)} ${RESOURCE_INFO[preview.resource].name} a turn`
      : '';
    const tileProducts = tileGain ? YIELD_KEYS.filter((k) => tileGain[k]) : [];
    const changes = cityGain ?? tileGain;
    const hasGain = changes && YIELD_KEYS.some((k) => changes[k]);
    const gainYields = hasGain ? yieldsText(changes)
      : tileProducts.length ? `No extra ${tileProducts.map((k) => YIELD_LABEL[k]).join(' or ')} here` : '';
    const shared = cityGain?.food && o.gain?.shares_food ? ' (before Food is shared)' : '';
    const gains = [gainYields, supplyGain].filter(Boolean).join(hasGain ? ' and ' : ' · ') + shared;
    // A replacement's tile preview leaves out what was lost, such as a Farm's Food.
    const replacing = improvementTile?.improvement && !improvementTile.improvement.pillaged;
    const tileNote = tileGain && cityGain && !terrainChange && !replacing && tileProducts.length > 0 && YIELD_KEYS.some((k) => tileGain[k] !== cityGain[k])
      ? `The tile itself gives ${yieldsText(tileGain)}.` : null;
    const repair = !!preview?.repair;
    const upgradeGain = imp && preview?.upgrade ? nileYields(owner?.faction, preview.upgrade.gain) : null;
    // What the tile makes for this people (Egypt: Food, never Production).
    const wonderLost = o.wonder ? nileYields(owner?.faction, o.wonder.lost) : null;
    const effect = site && wonderLost && !unplaced ? `Replaces ${YIELD_KEYS.some((k) => wonderLost[k]) ? yieldsText(wonderLost) : 'nothing'} on this tile${view.tiles[tileIndex(site.tile, view.width, view.height)]?.improvement ? ' and removes its improvement' : ''}.` : imp && preview && info ? [
      terrainChange ? `This tile: ${terrainChange}` : cityGain ? null : gains ? (repair ? `${gains} when repaired (half cost)` : `${gains} when built`) : null,
      ...(preview.upgrade && upgradeGain && YIELD_KEYS.some((k) => upgradeGain[k]) ? [`Later: ${preview.upgrade.name} with ${TECH_NAME[preview.upgrade.tech]}, ${yieldsText(upgradeGain)}`] : []),
    ].filter(Boolean).join(' · ') : null;
    const against = owner ? pieceAgainst(owner.faction, o.item) : null;
    // A piece that renames its standard item (the Alpine Redoubt) has one quote, so only a distinct item gives a second price.
    const againstCost = against && !sameItem(against, o.item) ? costOf(against) : null;
    // The gap is between the two prices this city quotes now (faction prices included), not the static tables.
    const vs = owner ? pieceComparison(owner.faction, o.item, againstCost !== null ? { now: o.cost, was: againstCost } : null, o.gain?.new_walls && { now: o.gain.new_walls.strength, was: o.gain.new_walls.standard }) : null;
    const description = descriptionOf(o.item, owner?.faction);
    // Upgrade Walls' text is computed for this city, so its static card text would repeat it.
    const cardText = reinforcing(o.item) || isUpgradeWalls(o.item) ? description : itemCardText(o.item, owner?.faction, industryMode);
    const fullCopy = cardText === description ? description : `${cardText} ${description}`;
    const hallDetail = (o.item.kind === 'Building' || o.item.kind === 'Wonder') && o.item.building === 'YamRelayStation' ? HALL_CARD_TEXT : null;
    const growthTurns = city.population < 6 ? after?.turns_to_six_after : after?.turns_to_eight_after;
    const farmGrowth = o.fertilizer_food && city.population < 8 && growthTurns != null
      ? `With Fertilizer Works today, population ${city.population < 6 ? 6 : 8} in ${growthTurns} turn${growthTurns === 1 ? '' : 's'} at current yields.` : null;
    const text = reinforcing(o.item) ? null : textHere(o.item, o.gain, fertilizerFarms(o), o.fertilizer_food ?? undefined);
    const detail = text ? null : [o.item.kind === 'Building' && !isUpgradeWalls(o.item) ? null : fullCopy, effect, hallDetail, farmGrowth].filter(Boolean).join(' ');
    const improvementLine = cityGain ? gains : terrainChange || gains;
    const base = site && isGreatWork(site.building) ? summaryOf(o.item, owner?.faction).replace(/^World wonder: /, '')
      : [keeps, improvementLine || summaryOf(o.item, owner?.faction)].filter(Boolean).join(' · ');
    const listed = industryForecast(o, city.id, view.industry) ?? `${base}${industryFood(o.item) ? ' · −1 Food' : ''}`;
    const recipe = recipeOf(o.item);
    const cardLine = text ? [keeps, text.row].filter(Boolean).join(' · ') : recipe ? listed.replace(recipe, shortRecipe(recipe)) : listed;
    // A unit's class says what it beats, so the row keeps only what is special about this one; the rest is in its details.
    const rowLine = o.item.kind === 'Unit' ? [keeps, rowSummary(o.item, summaryOf(o.item, owner?.faction))].filter(Boolean).join(' · ') : cardLine;
    const industryUnit = industryMode && o.item.kind === 'Unit' ? o.item.unit : null;
    const costs = itemCosts(view, o.item, owner?.faction);
    const materials = costText(costs);
    const materialsTip = industryUnit
      ? unitSupplyLine(industryUnit, true, owner?.faction, { canBuy: !noGold }) ?? undefined
      : materials ? `Costs ${materials.replace(' · ', ' and ')}.${costs.length === 1 && isStrategic(costs[0]!.kind as Resource) ? ` ${supplyRuleText(costs[0]!.kind as Resource, faction, view.research.known, industryMode)}` : ''}` : undefined;
    const costLine = <span className="prod-cost">{progress ? <><span className="prod-progress">{progress}</span>{progressAt && <span className="prod-progress-at">{progressAt}</span>}</> : <>{costInFactionYield(owner?.faction ?? 'India', o.cost)} <YieldIcon k={costYield(owner?.faction ?? 'India') === 'Food' ? 'food' : 'production'} size={11} /></>}</span>;
    const materialCost = materials && <span className="prod-supply-need" title={materialsTip}>{costs.map((c, i) => <Fragment key={c.kind}>{i > 0 && ' '}<span className="prod-material"><Amounts text={`${c.amount} ${c.kind}`} /></span></Fragment>)}</span>;
    // A build that can't start has no turns to give: the reason on the card, or the tomb line above the list, says why.
    const stopped = resourceBlocked || (!active && !!d.walls_blocked && waitsUnderAttack(o.item)) || (tombStopped && o.turns <= 0);
    // The card quotes a start now. A queued copy has its own estimate in the queue.
    const queuedOnly = chosen && !active && !stackedImprovement;
    const turnLine = !stopped && !queuedOnly && <span className="prod-turns">{o.turns > 0 ? `${o.turns} turn${o.turns === 1 ? '' : 's'}` : 'No output'}</span>;
    const blockerChipTarget = resourceBlocked ? shortKind(o.resource_blocker!) : null;
    const card = <>
        <button className={`prod ${active ? 'active' : ''} ${chosen ? 'pending' : ''}`} aria-label={`${reinforcing(o.item) ? '' : repair ? 'Repair ' : 'Build '}${name}`} aria-pressed={active}
        aria-disabled={resourceBlocked || undefined}
        aria-description={resourceBlocked ? `${o.resource_blocker}${blockerChipTarget ? ` Open ${blockerChipTarget} stockpile.` : ''}` : undefined}
        disabled={view.finished || spent} onClick={(event) => { if (asked) { answerForge(standing, true); return; } if (unplaced) { openPlace(event.shiftKey ? 'queue' : 'build'); return; } if (resourceBlocked) { if (headOnly) { if (blockerChipTarget) openResourceChip(blockerChipTarget); return; } if (!duplicate && queue.length < 50) append(o.item, event.currentTarget); return; } if (event.shiftKey) { shiftQueue(o.item, event.currentTarget, duplicate); } else if (!buildNow(o.item, event.currentTarget)) advanceAfterBuild(); }}>
        <span className="prod-icons"><ItemArt item={o.item} faction={owner?.faction} size={ROW_ART} />{imp && preview?.resource && <Icon name={`resource-${preview.resource.toLowerCase()}`} size={18} label={RESOURCE_INFO[preview.resource].name} />}</span>
        <span className="prod-text">
        <span className="prod-head"><span className="prod-name">{imp ? <><span className="prod-what">{repair ? `Repair ${improvementName(imp.improvement, preview?.resource)}` : improvementName(imp.improvement, preview?.resource)}</span><span className="prod-where">{improvementWhere(imp, city.pos)}{stackCount > 1 ? ` · ${stackCount} to improve` : ''}</span></> : site ? <><span className="prod-what">{baseItemName(site, owner?.faction)}</span>{unplaced && !isGreatWork(site.building) && <span className="prod-where place-where">{placingHere ? 'Click a highlighted tile on the map' : 'Choose its tile on the map'}</span>}{!unplaced && <><span className="prod-where">{sitePlace(site.tile)}</span>{o.wonder && <span className="prod-where site-cost"><Amounts text={givesUpText(wonderLost)} /></span>}</>}</> : name} {positions.length > 1
          ? <span className="queue-badge queue-count" title={`In the queue ${positions.length} times (positions ${positions.join(', ')})`}>×{positions.length}</span>
          : positions.map((n) => <span className="queue-badge" key={n} title={`Position ${n} in the queue`}>{n}</span>)}</span>
        {' '}{costLine}</span>
        {(materialCost || (o.item.kind === 'Unit' && classWord(o.item.unit))) && <span className="prod-unit-facts">{o.item.kind === 'Unit' && <ClassLabel kind={o.item.unit} />}{materialCost}</span>}
        {rowLine && <span className="prod-effect"><Amounts text={rowLine} /></span>}
        {o.item.kind === 'Unit' && ((!noGold && o.upkeep) || (o.consumes_population && o.item.unit !== 'Settler')) && <span className={`prod-upkeep ${!noGold && o.upkeep ? o.upkeep.free ? 'free' : 'paid' : 'none'}`}>{!noGold && o.upkeep && <Amounts text={upkeepText(o.upkeep)} />}{o.consumes_population && o.item.unit !== 'Settler' && <span className="prod-upkeep-after" data-testid="conscription-pop-cost">{`${noGold || !o.upkeep ? '' : ' · '}−${o.units ?? 1} pop`}</span>}{!noGold && o.upkeep && o.upkeep.gold_per_turn_after < 0 && <span className="prod-upkeep-after" title="Your total Gold/turn once this unit exists"> → <Amounts text={`${signed(o.upkeep.gold_per_turn_after)} Gold/turn${beforeTrades}`} /></span>}</span>}
        {repair && <span className="prod-upkeep none">Repair · half cost</span>}
        </span>
        <span className={`prod-go${!touch && cardFlash && !cardFlash.label.startsWith('Queued') ? ' refused' : ''}`} title={chosen ? 'Chosen: it starts when the turn ends' : undefined}>{!touch && cardFlash ? <>{cardFlash.label.startsWith('Queued') && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{cardFlash.label}</> : placingHere ? 'Cancel' : resourceBlocked ? headOnly ? 'Blocked' : 'Queue →' : chosen && !stackedImprovement ? active ? 'Chosen' : 'Queued' : tombStopped ? 'Queue' : repair ? 'Repair →' : asked ? <>Build{askLeads && !touch && <Kbd>Return</Kbd>}</> : 'Build →'}</span>
        {turnLine}
      </button>
    </>;
    // Everything the row leaves out, on hover, on keyboard focus, and behind its ⓘ for a click or a tap.
    const detailLine = cityGain && !terrainChange && (hasGain || supplyGain)
      ? `${cardLine} ${repair ? 'when repaired (half cost)' : 'when built'}.` : cardLine;
    const details = <RowDetails lines={[...(text?.tip ?? listedLines(o.item, listed) ?? (isUpgradeWalls(o.item) || (o.item.kind === 'Unit' && rowLine === cardLine) ? [] : [detailLine])), tileNote, halfSent && o.gain && (o.gain.total.food > 0 || o.gain.total.production > 0) ? halfSent : null, detail, text && farmGrowth,
      o.consumes_population && !(o.item.kind === 'Unit' && o.item.unit === 'Settler') ? `Mass Conscription: requires population ${1 + (o.units ?? 1)}+ and consumes ${o.units ?? 1} population on completion or purchase.` : null,
      materialsTip, upkeepLine ?? (!noGold && (imp || o.item.kind === 'Unit') ? 'No upkeep.' : null)]}>
      {o.item.kind === 'Unit' && classSentence(o.item.unit) && <p className="class-sentence"><Amounts text={classSentence(o.item.unit)!} /></p>}
      {vs && <p><PieceVsLine comparison={vs} /></p>}
    </RowDetails>;
    // The engine's number comes before Science is converted, so the city's yields beside it do too.
    const whole = o.gain?.after ?? afterYields, converted = o.gain && whole?.sources.find((s) => s.conversion);
    const built = whole && converted ? { ...whole, total: { ...whole.total }, sources: whole.sources.filter((s) => s !== converted) } : whole;
    if (built && converted) for (const k of YIELD_KEYS) built.total[k] -= converted.yields[k];
    // Both sides have nothing being built and come before Food is shared (the first line says so), so their difference is the building's alone.
    const now = built && o.gain ? { food: 0, production: 0, gold: 0, science: 0 } : d.yields.total;
    if (built && o.gain) for (const k of YIELD_KEYS) now[k] = built.total[k] - o.gain.total[k];
    // The sources behind `now`: nothing being built, before Science is converted and before roads move Food.
    const before = o.gain ? (d.idle_yields ?? d.yields).sources.filter((s) => !s.conversion && !/^(Sent|Received) by road$|^Sent (to|from) |^Road bonus on Food/.test(s.label)) : d.yields.sources;
    const hasBuy = !noGold && (!site || !isGreatWork(site.building));
    const hasSecondary = asked || touch || hasBuy || !!queueAll;
    const stackItemKeys = resourceStack && resourceStack.items.length > 1 ? resourceStack.items.map(itemKey).join(' ') : undefined;
    const choice = <div className={`production-choice ${picked ? ' picked' : ''}${resourceBlocked ? ' supply-blocked' : ''}${site ? ' wonder-site' : ''}${hasSecondary ? '' : ' no-secondary'}`} key={terrainAuto ? `terrain-auto:${imp!.improvement}` : resourceStack ? `resource-stack:${resourceStack.key}` : key} data-item={key} data-stack-items={stackItemKeys} data-resource-stack={resourceStack && resourceStack.items.length > 1 ? `${imp!.improvement}:${o.improvement!.resource}` : undefined} data-landmark={isDeedBuild(o.item) || undefined} data-picked={picked || undefined} data-terrain-place={terrainAuto ? imp!.improvement : undefined}
      ref={picked ? (el) => el?.scrollIntoView?.({ block: 'nearest' }) : undefined} {...mapHover}>
      <Tip as="div" placement="right" info={`Details of ${name}`} summary={details} rich={!!historyOf(o.item, faction) || undefined}
        content={<>{details}{o.item.kind === 'Building' && built && YIELD_KEYS.some((k) => built.total[k] !== now[k]) && <YieldsAfter now={now} before={before} after={built} leftOver={built.total.food - 2 * city.population} basis={o.gain ? `, with nothing being built${converted ? ', before Science is converted' : ''}` : ''} />}<HistoryLink article={historyOf(o.item, faction)} /></>}>{card}</Tip>
      {hasSecondary && <div className="production-secondary">
        {touch && !asked && <button className={`queue-add ${cardFlash ? 'queued' : ''}`} aria-label={`Queue ${name}`} title={duplicate ? isUpgradeWalls(o.item) ? 'Every upgrade left is in the queue' : 'Already in the queue' : resourceBlocked && headOnly ? 'Queue it behind another build: it starts once you have enough' : 'Add to the end of the production queue'} disabled={view.finished || duplicate || queue.length >= 50 || (resourceBlocked && headOnly)} onClick={(event) => unplaced ? openPlace('queue') : append(o.item, event.currentTarget)}>
          {/* A greyed-out + Queue names its state on the button itself: already queued, or the queue is full. */}
          {cardFlash ? <>{cardFlash.label.startsWith('Queued') && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{cardFlash.label}</> : duplicate ? 'In the queue' : queue.length >= 50 ? 'Queue full' : '+ Queue'}
        </button>}
        {queueAll}
        {hasBuy ? <>
        <Tip content={`${reason ? `${reason}${reason.endsWith('.') ? ' ' : '. '}` : price !== null && !selectedBuy ? `Costs ${thousands(price)} of your ${thousands(purchase.gold)} Gold, leaving ${thousands(purchase.gold - price)}. ${materials ? `Also costs ${materials.replace(' · ', ' and ')}${active && o.item.kind !== 'Unit' ? ', already set aside' : ''}. ` : ''}` : ''}${o.consumes_population && !(o.item.kind === 'Unit' && o.item.unit === 'Settler') ? `Consumes ${o.units ?? 1} population (Mass Conscription). ` : ''}${purchase.breakdown}`}>
          <button className={`btn-buy ${selectedBuy ? 'active' : ''}`}
            aria-label={selectedBuy ? `Cancel buying ${name}` : `Buy ${name}${price === null ? '' : ` for ${thousands(price)} Gold${materials ? ` and ${materials.replace(' · ', ' and ')}` : ''}`}`}
            aria-describedby={`purchase-status-${city.id}`}
            disabled={view.finished || (!selectedBuy && !!reason)} onClick={() => unplaced && !selectedBuy ? openPlace('buy') : selectedBuy ? editOrders((ord) => toggleBuy(ord, city.id, o.item)) : buy(o.item, price)}>
            {/* G16: the price is a spend chip; a chosen buy keeps it, with ✓ (clicking again cancels). */}
            <>{selectedBuy ? <Icon name="ui-check" size={13} className="ui-mark" label="Buying" /> : 'Buy'} {price === null ? '—' : resourceBlocked && !selectedBuy ? null : <CostChip spends={[selectedBuy ? { unit: 'Gold', amount: price, from: purchase.gold, to: purchase.gold - price } : { unit: 'Gold', amount: price }, ...(active && o.item.kind !== 'Unit' ? [] : costs.map((c) => ({ unit: c.kind, amount: c.amount })))]} />}</>
          </button>
        </Tip>
        </> : null}
        {asked && <button type="button" className="btn cp-ask-no" onClick={() => answerForge(standing, false)}>No {name} here</button>}
      </div>}
      {resourceBlocked && <div className="production-blocker prod-blocked"><Icon name="ui-alert" size={11} className="ui-mark" /><Amounts text={o.resource_blocker!} /></div>}
      {d?.walls_blocked && waitsUnderAttack(o.item) &&
        <div className="production-blocker prod-blocked" data-testid="walls-under-attack"><Icon name="ui-alert" size={11} className="ui-mark" />{WALLS_UNDER_ATTACK_NOTE}</div>}
      {!noGold && refusedWalls && reason &&
        <div className="production-refusal"><Amounts text={reason} /></div>}
      {o.item.kind === 'Building' && !asked && <WhereToBuild item={o.item} here={city.id} onEdit={keepInPlace} />}
      {cardFlash && <span className="sr-only" role="status">{(() => { const flashName = cardFlash.key !== key ? cardFlash.name ?? name : name; return cardFlash.label.startsWith('Queued') ? `${flashName}: ${cardFlash.label} in the queue` : `${flashName}: ${cardFlash.label}`; })()}</span>}
      {allFlash && <span className="sr-only" role="status">{allFlash.startsWith('Queued') ? `${allFlash} in the queue` : allFlash}</span>}
    </div>;
    return choice;
  };
  /** The newer unit of a line that a material it costs holds back: one line under the unit the city can build now. */
  const renderBetter = (o: ProductionOption) => {
    const name = itemName(o.item, owner?.faction);
    const key = itemKey(o.item);
    const reason = o.resource_blocker ? shortReason(o.resource_blocker) : null;
    const chip = o.resource_blocker ? shortKind(o.resource_blocker) : null;
    const short = reason ? `${name} ${lowerFirst(reason)}` : `${name} can't start yet`;
    const headOnly = queue.length === 0;
    const flashed = flash?.key === key && flash.city === city.id;
    return <div className="upgrade-line unit-better" key={key} data-better={key}>
      <Tip as="span" className="upgrade-detail" placement="right" summary={o.resource_blocker!} content={<><p><Amounts text={`${o.resource_blocker} ${itemDescription(o.item, owner?.faction)}`} /></p>{o.item.kind === 'Unit' && classSentence(o.item.unit) && <p className="class-sentence">{classSentence(o.item.unit)}</p>}</>}>
        <ItemArt item={o.item} faction={owner?.faction} size={BETTER_ART} />
        <span>{chip ? <ResourceReason text={short} resource={chip} /> : short}{o.item.kind === 'Unit' && <ClassLabel kind={o.item.unit} />}</span>
      </Tip>
      <button className="upgrade-queue" aria-label={`Queue ${name}`} disabled={view.finished || headOnly || queue.length >= 50}
        title={headOnly ? 'Nothing to queue behind yet. Start another build first.' : chip ? `Add to the end of the queue. It starts once you have enough ${chip}.` : 'Add to the end of the queue. It starts once this city can build it.'}
        onClick={(event) => append(o.item, event.currentTarget)}>{/* A greyed-out + Queue names its state on the button, like the build cards. */}{flashed ? <><Icon name="ui-check" size={11} className="ui-mark" /> {flash.label}</> : headOnly ? 'Queue after a build' : queue.length >= 50 ? 'Queue full' : '+ Queue'}</button>
    </div>;
  };
  /** A researched item this city can't choose yet: greyed out in its section, with the reason. */
  const renderUnavailable = (u: UnavailableOption) => {
    const name = u.item.kind === 'Building' && u.item.building === 'UpgradeWalls' ? wallsUpgradeName(city.walls_upgrades ?? 0, itemName({ kind: 'Building', building: 'Walls' }, faction)) : itemName(u.item, faction);
    const why = whyUnavailable(u);
    const wallsOnly = u.item.kind === 'Building' && buildingFamily(u.item.building) === 'Walls';
    const buyReason = wallsOnly ? wallsRefusal(name) : `Can't buy ${name} yet: ${lowerFirst(why.short)}.`;
    const key = itemKey(u.item);
    const text = textHere(u.item, u.gain), recipe = recipeOf(u.item);
    const listed = `${summaryOf(u.item, faction)}${industryFood(u.item) ? ' · −1 Food' : ''}`;
    const effect = text?.row ?? (recipe ? listed.replace(recipe, shortRecipe(recipe)) : listed);
    const rowEffect = rowSummary(u.item, effect);
    const hasBuy = !noGold && !(u.item.kind === 'Wonder' && isGreatWork(u.item.building));
    const hasSecondary = touch || hasBuy;
    const details = <RowDetails lines={[why.full, ...(text?.tip ?? listedLines(u.item, listed))?.map((l) => (why.growth ? l.replace(/ Needs \d+ population\./, '') : l)) ?? [isUpgradeWalls(u.item) || (u.item.kind === 'Unit' && rowEffect === effect) ? null : effect, descriptionOf(u.item, faction)]]}>{u.item.kind === 'Unit' && classSentence(u.item.unit) && <p className="class-sentence"><Amounts text={classSentence(u.item.unit)!} /></p>}</RowDetails>;
    const choice = <div className={`production-choice unavailable${hasSecondary ? '' : ' no-secondary'}`} key={key} data-item={key} data-unavailable="true">
      <Tip as="div" placement="right" info={`Details of ${name}`} summary={details} rich={!!historyOf(u.item, faction) || undefined} content={<>{details}<HistoryLink article={historyOf(u.item, faction)} /></>}>
        <button className="prod" aria-label={`Build ${name}`} aria-disabled="true" aria-description={why.line} disabled={view.finished} onClick={() => refuse(u)}>
          <span className="prod-icons"><ItemArt item={u.item} faction={owner?.faction} size={ROW_ART} /></span>
          <span className="prod-text">
          <span className="prod-head"><span className="prod-name">{name}</span>
          {/* One statement of why not: a clicked card says it in red below, so the grey line steps aside. */}
          {' '}<span className="prod-cost">{u.reason.startsWith('Already built') || hallStands(u.reason) ? <><Icon name="ui-check" size={11} className="ui-mark" /> Built</> : u.production_banked > 0 ? <span className="prod-progress">{u.production_banked}/{u.cost} kept</span> : <>{costInFactionYield(owner?.faction ?? 'India', u.cost)} <YieldIcon k={costYield(owner?.faction ?? 'India') === 'Food' ? 'food' : 'production'} size={11} /></>}</span></span>
          {u.item.kind === 'Unit' && classWord(u.item.unit) && <span className="prod-unit-facts"><ClassLabel kind={u.item.unit} /></span>}
          {rowEffect && <span className="prod-effect"><Amounts text={rowEffect} /></span>}
          </span>
          <span className="prod-go">{u.reason.startsWith('Already built') || hallStands(u.reason) ? 'Built' : isPermanentlyUnavailable(u, faction, industryMode) ? 'Never available' : 'Not yet'}</span>
        </button>
      </Tip>
      {hasSecondary && <div className="production-secondary">
        {touch && <button className="queue-add" aria-label={`Queue ${name}`} aria-disabled="true" disabled={view.finished} onClick={() => refuse(u)}>+ Queue</button>}
        {hasBuy && <Tip content={buyReason}>
          <button className="btn-buy" aria-label={`Buy ${name}`} aria-description={wallsOnly ? buyReason : undefined} disabled>Buy</button>
        </Tip>}
      </div>}
      {/* The reason sits in one place: the clicked refusal replaces the grey line where it stood, never below the yield line. */}
      {notice?.key === key && notice.city === city.id
        ? <div className={`production-notice ${notice.tone}`} role="status"><Amounts text={notice.text} /></div>
        : <div className="production-blocker prod-unavailable"><Amounts text={why.line} /></div>}
      {!noGold && wallsOnly && <div className="production-refusal"><Amounts text={buyReason} /></div>}
      {u.item.kind === 'Building' && <WhereToBuild item={u.item} here={city.id} onEdit={keepInPlace} hideNone />}
    </div>;
    return choice;
  };

  const queueUpgrade = (upgrade: UnavailableOption, parentName: string, missing: ProductionItem[]) => {
    const next = [...queue, ...missing];
    changeQueue(next);
    setNotice(null);
    setFlash({ city: city.id, key: itemKey(upgrade.item), label: `Queued after ${parentName}` });
    clearTimeout(flashTimer.current);
    flashTimer.current = setTimeout(() => setFlash(null), 1500);
  };
  function renderUpgradeBranch(node: BuildingLineNode, ancestors: ProductionItem[]): ReactNode {
    const locked = node.entry.unavailable;
    if (!locked) return renderBuildingNode(node, ancestors);
    const parent = ancestors[ancestors.length - 1];
    if (!parent) return renderBuildingNode(node, ancestors);
    const name = itemName(locked.item, faction);
    const parentName = itemName(parent, faction);
    const path = [...ancestors, locked.item];
    const missing = missingForQueue(path, d?.buildings ?? [], queue, wallsUpgradesLeft);
    const head = !queue.length && missing[0] ? listOptions.find(o => sameItem(o.item, missing[0]!)) : undefined;
    // Core projects the standing head as continuing. Moving it in a pending plan
    // makes it a new start, subject to the same refusal as its Build button.
    const restart = sameItem(path[0], d?.producing) && !sameItem(queue[0] ?? missing[0], d?.producing)
      ? listUnavailable.find(u => sameItem(u.item, path[0])) : undefined;
    const blocked = head?.resource_blocker ? { item: head.item, reason: head.resource_blocker } : restart ?? locked.queue_blocker;
    const full = queue.length + missing.length > 50;
    const reason = missing.length && !full && blocked ? `${itemName(blocked.item, faction)} · ${blocked.reason}` : null;
    const action = <button className="upgrade-queue" disabled={view.finished || !missing.length || full}
      aria-disabled={reason ? true : undefined} aria-label={`Queue ${name} after ${parentName}`} title={full ? QUEUE_FULL : undefined}
      onClick={() => { if (!reason) queueUpgrade(locked, parentName, missing); }}>
      {!missing.length ? 'Already in the queue' : full ? 'Queue full' : `+ Queue after ${parentName}`}
    </button>;
    return <div className="upgrade-branch" key={itemKey(locked.item)}>
      <div className="upgrade-line">
        <Tip as="span" className="upgrade-detail" placement="right" summary={`${name} · ${costInFactionYield(faction ?? 'India', locked.cost)} ${costYield(faction ?? 'India')}`} content={<><p><Amounts text={`${descriptionOf(locked.item, faction)} ${whyUnavailable(locked).full}`} /></p><WhereToBuildLine item={locked.item} /></>}>
          <ItemArt item={locked.item} faction={owner?.faction} size={14} />
          <span>Leads to: {name} <span style={{ whiteSpace: 'nowrap' }}>({costInFactionYield(faction ?? 'India', locked.cost)} <YieldIcon k={costYield(faction ?? 'India') === 'Food' ? 'food' : 'production'} size={11} />)</span></span>
        </Tip>
        {reason ? <Tip content={reason} placement="top">{action}</Tip> : action}
      </div>
      {reason && <div className="upgrade-reason"><Amounts text={head?.resource_blocker
        ? `${itemName(head.item, faction)} · ${shortReason(head.resource_blocker)}` : reason} /></div>}
      {node.upgrades.length > 0 && <div className="upgrade-children">{node.upgrades.map((child) => renderUpgradeBranch(child, path))}</div>}
    </div>;
  }
  function renderBuildingNode(node: BuildingLineNode, ancestors: ProductionItem[] = []): ReactNode {
    const item = node.entry.row?.item ?? node.entry.unavailable!.item;
    const path = [...ancestors, item];
    return <div className="building-line" key={itemKey(item)}>
      {node.entry.row ? renderOption(node.entry.row) : renderUnavailable(node.entry.unavailable!)}
      {node.upgrades.length > 0 && <div className="upgrade-nest" aria-label={`Upgrades after ${itemName(item, faction)}`}>
        {node.upgrades.map((upgrade) => renderUpgradeBranch(upgrade, path))}
      </div>}
    </div>;
  }
  const renderBuildingPicker = (options: ProductionOption[], locked: UnavailableOption[]) =>
    nestBuildingUpgrades(withUnavailable(options, (o) => o.item, locked.filter((u) => !isPermanentlyUnavailable(u, faction, industryMode)))).map((node) => renderBuildingNode(node));

  /** Improvements: pillaged repairs per tile, identical resource improvements stacked into one card, plus one auto-picked card per non-resource terrain improvement. */
  const improvementOptions = listOptions.filter((o) => o.item.kind === 'Improvement');
  const directImprovementOptions = improvementOptions.filter((o) => !!o.improvement?.resource || !!o.improvement?.repair);
  const terrainImprovementOptions = improvementOptions.filter((o) => o.improvement && !o.improvement.resource && !o.improvement.repair);
  const claimedImprovementTiles = new Set<string>();
  for (const item of queue) {
    if (item.kind === 'Improvement') claimedImprovementTiles.add(`${item.tile.q},${item.tile.r}`);
  }
  for (const ord of orders) {
    if (ord.type === 'BuyItem' && ord.city === city.id && ord.item.kind === 'Improvement') {
      claimedImprovementTiles.add(`${ord.item.tile.q},${ord.item.tile.r}`);
    }
  }
  const resourceStackKey = (o: ProductionOption): string => {
    if (o.item.kind !== 'Improvement' || !o.improvement?.resource || o.improvement.repair) return itemKey(o.item);
    const tile = view.tiles[tileIndex(o.item.tile, view.width, view.height)];
    const resource = o.improvement.resource;
    const supply = isStrategic(resource) ? depositSupply(resource, owner?.faction, view.research.known, industryMode, tile?.ground?.left) : 0;
    const replacing = Boolean(tile?.improvement && !tile.improvement.pillaged);
    const g = o.gain?.total;
    const tg = o.improvement.gain;
    return [
      o.item.improvement,
      resource,
      o.cost,
      g ? `${g.food},${g.production},${g.gold},${g.science},${o.gain?.shares_food ? 1 : 0}` : '',
      `${tg.food},${tg.production},${tg.gold},${tg.science}`,
      supply,
      replacing ? 1 : 0,
      o.resource_blocker ?? '',
    ].join(':');
  };
  const nearestFirst = (a: ProductionOption, b: ProductionOption) =>
    distance(city.pos, (a.item as Extract<ProductionItem, { kind: 'Improvement' }>).tile)
      - distance(city.pos, (b.item as Extract<ProductionItem, { kind: 'Improvement' }>).tile);
  const byProgressThenDistance = (a: ProductionOption, b: ProductionOption) =>
    heldProgress(b, d.producing) - heldProgress(a, d.producing) || nearestFirst(a, b);
  const resourceGroups = new Map<string, ProductionOption[]>();
  const directOrder: ({ kind: 'repair'; option: ProductionOption } | { kind: 'resource'; stackKey: string })[] = [];
  for (const o of directImprovementOptions) {
    if (o.item.kind !== 'Improvement' || o.improvement?.repair || !o.improvement?.resource) {
      directOrder.push({ kind: 'repair', option: o });
      continue;
    }
    const stackKey = resourceStackKey(o);
    const group = resourceGroups.get(stackKey);
    if (group) group.push(o);
    else {
      resourceGroups.set(stackKey, [o]);
      directOrder.push({ kind: 'resource', stackKey });
    }
  }
  const resourceStackByItem = new Map<string, { key: string; items: ProductionItem[]; remaining: ProductionItem[] }>();
  const directCards: ProductionOption[] = [];
  for (const entry of directOrder) {
    if (entry.kind === 'repair') {
      directCards.push(entry.option);
      continue;
    }
    const all = [...resourceGroups.get(entry.stackKey)!].sort(nearestFirst);
    const remaining = all.filter((o) =>
      o.item.kind === 'Improvement' && !o.resource_blocker && !claimedImprovementTiles.has(`${o.item.tile.q},${o.item.tile.r}`),
    );
    const pickedMatch = (list: ProductionOption[]) =>
      improve.pick ? list.find((o) => o.item.kind === 'Improvement' && hexEq(o.item.tile, improve.pick!)) : undefined;
    const card = remaining.length > 0
      ? (pickedMatch(remaining) ?? [...remaining].sort(byProgressThenDistance)[0]!)
      : (pickedMatch(all) ?? all.find((o) => sameItem(o.item, producing)) ?? all.find((o) => queue.some((q) => sameItem(q, o.item))) ?? all[0]!);
    resourceStackByItem.set(itemKey(card.item), {
      key: entry.stackKey,
      items: all.map((o) => o.item),
      remaining: remaining.map((o) => o.item),
    });
    directCards.push(card);
  }
  const terrainOrder: ImprovementKind[] = ['Farm', 'Mine', 'LumberMill', 'Aquaculture'];
  const terrainCounts = new Map<ImprovementKind, number>();
  const terrainRemaining = new Map<ImprovementKind, ProductionItem[]>();
  const terrainPlaceCards = terrainOrder.flatMap((kind) => {
    const remaining = terrainImprovementOptions
      .filter((o) => o.item.kind === 'Improvement' && o.item.improvement === kind && !claimedImprovementTiles.has(`${o.item.tile.q},${o.item.tile.r}`))
      .sort(nearestFirst);
    const firstRemaining = remaining[0];
    if (!firstRemaining) {
      // Just queued every tile with Queue all: the card stays while it confirms ("Queued N"), then goes.
      const last = flash?.city === city.id && flash.key === `all:terrain:${kind}` && flash.label.startsWith('Queued')
        ? terrainImprovementOptions.find((o) => o.item.kind === 'Improvement' && o.item.improvement === kind) : undefined;
      return last ? [last] : [];
    }
    terrainCounts.set(kind, remaining.length);
    terrainRemaining.set(kind, remaining.map((o) => o.item));
    return [firstRemaining];
  });
  const hasResourceStack = [...resourceStackByItem.values()].some((s) => s.items.length > 1);
  // The same check as the map's faded medallions and the tile card: owned, known and unimproved.
  const dormant = d.territory.filter((h) => { const t = view.tiles[tileIndex(h, view.width, view.height)]; return !!t && isDormant(t, view.me, owner?.faction, view.research?.known); }).length;
  const terrainRemainingCount = terrainImprovementOptions.filter((o) =>
    o.item.kind === 'Improvement' && !claimedImprovementTiles.has(`${o.item.tile.q},${o.item.tile.r}`),
  ).length;
  // One count: the rows below already say which tiles hold a resource and which are bare terrain.
  const toImprove = dormant + terrainRemainingCount;
  const improvementsSubNote = `${toImprove} tile${toImprove === 1 ? '' : 's'} to improve`;
  const improvements = (city.owner === view.me && (directCards.length > 0 || terrainPlaceCards.length > 0)) ? <section aria-label="Improvements" data-testid="improvements-group">
    <Tip as="div" className="cp-sub" content={<>
      <p>Improve resources for their tile bonuses. A strategic deposit gives {supplyPerMine(faction)} of its resource every turn once it is improved, and nothing before.</p>
      {(hasResourceStack || terrainPlaceCards.length > 0) && <p>A card for several tiles builds on the nearest free one.{hasResourceStack && ' If you already started one of its resource tiles, it builds there first. To choose another resource tile, pick it on the map.'} Hover a card to see its tile.</p>}
      <p>Improvements upgrade automatically with technology. Captured cities and released tiles keep their improvements.</p>
    </>}>
      Improvements <span className="cp-sub-note">· {improvementsSubNote}</span>
    </Tip>
    <div className={`prod-list ${producing ? '' : 'choosing'}`}>
      {directCards.map((o) => renderOption(o))}
      {terrainPlaceCards.map((o) => renderOption(o))}
    </div>
  </section> : null;

  /** Idle with nothing queued: the control sits on the "Choose what ... builds" line, so it never scrolls out of view above the cards and costs no extra row. */
  const idleChoice = city.owner === view.me && !producing && !waiting;

  const availableWonderCards: ReactNode[] = [];
  for (const building of GREAT_WORKS) {
    if (!listOptions.some((o) => o.item.kind === 'Wonder' && o.item.building === building)) continue;
    const card = siteCard(building);
    if (card) availableWonderCards.push(renderOption(card));
  }
  if (place?.city === city.id) {
    if (place.intent === 'tile') return <section className="panel city-panel city-placement" aria-label="Choose a tile to buy" data-testid="city-placement">
      <p className="city-placement-kicker">{city.name} · Buy a tile</p>
      <p className="city-placement-instruction">{tap ? 'Tap' : 'Click'} a highlighted tile to buy it for {city.name}</p>
      <p className="city-placement-note"><Amounts text={`You have ${tilePurchasePreview(city, view, orders, errors).funds} Gold. A greyed price costs more than that.`} /></p>
      <button type="button" className="btn city-placement-cancel" onClick={() => useGame.getState().set({ place: null })}>Cancel <kbd>Esc</kbd></button>
    </section>;
    const name = baseItemName({ kind: 'Building', building: place.building! }, faction);
    const named = theName(name);
    const held = siteCard(place.building!);
    const banked = held && !siteChosen(held) ? heldProgress(held, d.producing) : 0;
    const placed = placeSitesFor(view, { kind: 'city', id: city.id }, place, orders, errors);
    const suggestedTile = placed?.kind === 'wonder' ? placed.suggested : null;
    return <section className="panel city-panel city-placement" aria-label="Choose a build tile" data-testid="city-placement">
      <p className="city-placement-kicker">{city.name} · {place.intent === 'buy' ? 'Buy' : place.intent === 'queue' ? 'Queue' : 'Build'} {named}</p>
      <p className="city-placement-instruction">Choose a tile for {named}: {tap ? 'tap' : 'click'} a highlighted tile near {city.name}</p>
      {held?.item.kind === 'Wonder' && banked > 0 && <p className="city-placement-note" data-testid="placement-banked">{banked}/{held.cost} is kept on {sitePlace(held.item.tile)}.</p>}
      {suggestedTile && <p className="city-placement-note" data-testid="placement-suggested">Suggested beside water: {sitePlace(suggestedTile)}.</p>}
      {!tap && <p className="city-placement-note">Hover a highlighted tile to see what it gives up.</p>}
      <button type="button" className="btn city-placement-cancel" onClick={() => useGame.getState().set({ place: null })}>Cancel <kbd>Esc</kbd></button>
    </section>;
  }

  const wallsBlocked = !!d.walls_blocked && waitsUnderAttack(producing);
  const stopBuild = !observerActive && city.owner === view.me && queue.length > 0 && !onlyGovernor(city, queue) && (producing || (waitingQueue)) && (() => {
    // One click to stop the active build (user, 2026-11-01): the next queued item that can start takes over, or the city goes idle.
    const headItem = producing ?? waiting?.item;
    if (!headItem) return null;
    const name = placedName(headItem);
    const rest = queue.slice(nowAt + 1);
    const blockedWhy = (item: ProductionItem): string | null => {
      const o = listOptions.find((x) => sameItem(x.item, item));
      if (!o) return 'it is not available now';
      if (item.kind === 'Unit' && item.unit === 'Settler' && city.population < 2) return 'a Settler needs population 2';
      return o.resource_blocker ?? null;
    };
    const first = rest.findIndex((item) => blockedWhy(item) === null);
    const firstItem = first >= 0 ? rest[first] : undefined;
    const after = [...queue.slice(0, nowAt), ...(first > 0 && firstItem ? [firstItem, ...rest.filter((_, k) => k !== first)] : rest)];
    const next = firstItem ?? null;
    const rest0 = rest[0];
    const carry = carryTo(next ? d.options.find((o) => sameItem(o.item, next)) : null);
    const nextName = next ? placedName(next) : null;
    const progressRule = carry > 0 && nextName
      ? `${nextName} starts with ${carry} ${costYield(faction ?? 'India')} from this build`
      : `its progress is kept${nextName ? `, and ${nextName} starts` : ''}`;
    const blockedNote = first > 0 && rest0 ? `. ${placedName(rest0)} can't start: ${blockedWhy(rest0)}` : '';
    const waitingNote = !next && rest0 ? `. Nothing queued can start yet: ${placedName(rest0)} ${blockedWhy(rest0)}` : '';
    const stopBlocker = queueEditBlocker(queueEditCtx, queue, after, { kind: 'remove', index: nowAt });
    const stopName = buildChanged ? `Cancel pending build of ${name}` : `Stop building ${name}`;
    const tip = stopBlocker ?? (buildChanged ? stopName : `${stopName}: ${progressRule}${blockedNote}${waitingNote}`);
    return <Tip content={tip} placement="top" className="cp-now-stop-tip"><button className="queue-remove cp-now-stop" data-testid="production-stop" aria-label={stopName}
      aria-disabled={stopBlocker ? true : undefined} aria-description={stopBlocker ?? undefined}
      disabled={view.finished} onClick={() => stopBlocker ? refuseQueueEdit(stopBlocker) : changeQueue(after)}><Icon name="ui-cross" size={12} /></button></Tip>;
  })();

  // The mission's work comes before the queue (core `missions::fill`): the item under way says so, or the next one heads the list.
  const missionNext = city.owner === view.me && !tombStopped ? missionThen(view, city.id, orders ?? [], producing) : null;
  const missionNote = city.owner === view.me && !missionNext ? missionTag(view, city.id, orders ?? [], producing) : null;
  const missionHeldByProject = !!missionNote && infiniteProjectHoldsMission(view, city, orders ?? [], producing);
  const rawProjectStall = city.owner === view.me && !tombStopped ? cityInfiniteProjectStall(view, city, orders ?? [], owner?.faction) : null;
  // Deduplicate: if the leading project already shows the mission-hold warning with Stop project, don't repeat a head stall banner.
  const projectStall = rawProjectStall && !(missionHeldByProject && rawProjectStall.projectIndex === 0) ? rawProjectStall : null;
  const missionFirst = missionNext && <div className="cp-mission-next" data-testid="queue-mission"><Icon name={MISSION_ICON} size={12} className="ui-mark" /><b>{placedName(missionNext.next)}</b> for “{missionNext.name}”</div>;
  const saving = city.owner === view.me && !noGold ? savingWarning(view, orders ?? []) : null;
  const buyline = <div className="cp-buyline">
    {!noGold && <div className="purchase-status" id={`purchase-status-${city.id}`} role="status">
      <Tip content={`Gold available for purchases this turn. Gold/turn: ${signed(ledger.total)}.`}><span><Amount n={purchases.gold} unit="Gold" /> to spend</span></Tip>
    </div>}
    {saving && <p className="cp-saving" data-testid="saving-warning">{saving}</p>}
  </div>;
  const enemy = view.players.find((p) => p.id === city.occupied_from)?.team;
  const held = isOccupied(city) && city.owner === view.me;
  const province = held || city.owner !== view.me || movesThisTurn(orders, 'RunByHand', city.id) ? undefined : provinceOf(view, city.id);
  const next = province ? governorNext(view, city, orders, queue) : null;
  const wallsReason = province ? governedWallsReason(view, city) : null;
  const tombFinishes = tombStopped && !!producing && buildTurns === 1;
  // Nothing chosen and nothing queued: the heading below asks for the choice, so the empty bar and queue line would only
  // repeat it. What the city has stored stands beside the heading, unless the waste warning already gives the number.
  const idleHead = idleChoice && !d.colony && !observerActive && !held && !tombStopped;
  const storedNote = idleHead && !buildChanged && d.production_stored > 0 && !productionWarning?.includes('stored')
    ? `${d.production_stored}/${d.idle_production_cap} stored` : null;
  const wallOption = listOptions.find((o) => isWall(o.item) && !o.resource_blocker);
  const wallHealth = city.walls_hp ?? 0;
  const wallMax = city.walls_max_hp || wallOption?.gain?.new_walls?.health || 0;
  const wallAction = `${city.walls ? 'Reinforce' : 'Build'} ${fortName}`;
  const wallPreview = d.wall_work && wallMax
    ? wallHealth === wallMax ? `Repair up to ${d.wall_work} after combat`
      : `${wallHealth} → ${Math.min(wallMax, wallHealth + d.wall_work)} of ${wallMax} if no damage`
    : 'Work continues after combat';
  const recommendWalls = (alarmed || d.walls_blocked) && !held && !tombStopped && !d.colony && !observerActive && !view.finished && !isWall(producing);
  const nowBlock = <>
      {recommendWalls && (wallOption
        ? <button type="button" data-wall-recommendation className="cp-wall-choice" data-testid="defend-walls" onClick={(e) => buildNow(wallOption.item, e.currentTarget)}>
            <ItemArt item={wallOption.item} faction={faction} size={25} />
            <span><strong>{wallAction}</strong><small>{wallPreview}{city.walls ? '' : ' · Fires when complete'}</small></span>
          </button>
        : faction !== 'Mongols' && !city.walls && !view.research.known.includes('Masonry')
          ? <div data-wall-recommendation className="cp-now-mission">Research Masonry to build {fortName}.</div> : null)}
      <div className="cp-block cp-now">
        {/* The active item shares this row, keeping at least five choices visible at 1280x800. */}
        {!idleHead && <ProgressBar className={isWall(producing) && !city.walls ? 'cp-production unfinished' : 'cp-production'} testId="city-production" subject={`${city.id} ${JSON.stringify(producing)}`} name={egyptBuilding ? 'Built from Food' : 'Production'} color={isWall(producing) && !city.walls ? 'repeating-linear-gradient(120deg, #746957 0 3px, #e1cfab 3px 5px)' : YIELD_COLORS.production} tone={wallsBlocked && !tombStopped ? 'paused' : undefined}
          label={<span className="cp-now-line"><span className="lbl">{tombStopped && !tombFinishes ? 'Waiting for the Royal Tomb' : 'Now producing'}</span>{producing ? <>
            <span className="cp-now-item"><ItemArt item={producing} faction={owner?.faction} size={16} /><span className="cp-now-name">{meterName(producing)}</span></span>
          </> : waiting ? <>
            <span className="cp-now-item"><ItemArt item={waiting.item} faction={owner?.faction} size={16} /><span className="cp-now-name">{meterName(waiting.item)}</span></span>
            <span className={`cp-now-tag${headStarts ? ' starts' : ''}`}>{waitingTag(waiting)}</span>
          </> : null}{!d.colony && stopBuild}</span>}
          turns={<span className={`cp-now-turns${tombStopped || egyptBuilding || isWall(producing) ? ' wrap' : ''}`}>
            {tombStopped ? (producing ? <>{storedProduction}/{buildChanged ? option?.cost ?? '—' : d.production_cost ?? option?.cost ?? '—'} so far · {tombFinishes ? '1 turn' : 'waits for the Royal\u00a0Tomb'}</> : 'Nothing queued') : <>
            {producing && pendingQueue && <><span className="pending-dot" aria-hidden="true" /><span className="pending-label" title="Pending until Ready">pending</span>{' '}</>}
            {isWall(producing) && d.wall_work != null ? <>{wallPreview}{!city.walls && ' · Fires when complete'}</> : buildChanged
              ? !producing ? '—' : producing.kind === 'Project' ? projectRate(producing, yields) : option
                ? <>{option.production_stored}/{option.cost} so far · {egyptBuilding ? `+${egyptProgress} from Food` : <Amount sign="+" n={yields.total.production} unit="Production" />}/turn · <span className="cp-now-left">{wallsBlocked ? 'Blocked' : buildTurns ? `${buildTurns} turn${buildTurns === 1 ? '' : 's'}` : '—'}</span></>
                : '—'
              : d.producing?.kind === 'Project' ? projectRate(d.producing, yields)
              : d.producing
                ? <>{d.production_stored}/{d.production_cost} so far · {egyptBuilding ? `+${egyptProgress} from Food` : <Amount sign="+" n={yields.total.production} unit="Production" />}/turn · <span className="cp-now-left">{wallsBlocked ? 'Blocked' : d.production_stall ? 'Stalled' : `${buildTurns ?? '—'} turn${buildTurns === 1 ? '' : 's'}`}</span></>
                : waitingCap !== null ? `${d.production_stored}/${waitingCap} kept` : `${d.production_stored}/${d.idle_production_cap} stored`}
            </>}
          </span>}
          value={isWall(producing) ? wallHealth : storedProduction} max={isWall(producing) ? wallMax || 1 : waitingCap !== null ? Math.max(1, waitingCap) : pendingQueue ? producing ? option?.cost ?? d.production_cost ?? 1 : d.idle_production_cap : d.production_cost ?? d.idle_production_cap} />}

        {province && d.governed && !buildChanged && <div className="cp-now-mission" data-testid="now-governed">{governedNote(faction, d.producing)}</div>}
        {province && d.governed && !buildChanged && wallsReason && <div className="cp-now-mission" data-testid="now-governed-reason">{wallsReason}</div>}
        {province && !producing && !waitingQueue && <div className="cp-now-mission">The governor picks at turn end.</div>}
        {missionNote && (missionHeldByProject
          ? <div className="production-warning cp-project-stall" data-testid="now-mission" role="status"><span><Icon name="ui-alert" size={12} className="ui-mark" /> {missionNote}</span>{!view.finished && !observerActive && <button type="button" className="btn" data-testid="mission-stop-project" onClick={() => changeQueue(queue.slice(1))}>Stop project</button>}</div>
          : <div className="cp-now-mission" data-testid="now-mission"><Icon name={MISSION_ICON} size={12} className="ui-mark" />{missionNote}</div>)}
        {wallsBlocked && !tombStopped && <div className="cp-now-blocked" data-testid="now-walls-under-attack" role="status"><Icon name="ui-alert" size={11} className="ui-mark" />{WALLS_UNDER_ATTACK_NOTE}</div>}

        {industryMode && !godView && city.owner === view.me && d.buildings.includes('Factory') && (cityHasWorkingFactory(view, city.id)
          ? <div className="cp-industry-note working" data-testid="city-working-factory"><Icon name="building-factory" size={14} /> <span><Amounts text={`Factory: ${factoryNote(ammoniaPlant(city, spend.effectiveProducing.get(city.id) ?? null))}`} />{worksWait('Machines')}</span></div>
          : <div className="cp-industry-note idle" data-testid="city-idle-factory"><Icon name="ui-alert" size={12} className="ui-mark" /> <span>{ammoniaPlant(city, spend.effectiveProducing.get(city.id) ?? null) === 'working' ? 'Factory stopped: it makes no Niter or Machines' : 'Factory stopped: it makes no Steel or Machines'}</span></div>)}
        {industryMode && !godView && city.owner === view.me && !d.buildings.includes('Factory') && d.buildings.includes('Forge') && (() => {
          const forgeLabel = owner?.faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
          return cityHasWorkingForge(view, city.id)
            ? <div className="cp-industry-note working" data-testid="city-working-forge"><Icon name="building-forge" size={14} /> <span><Amounts text={`${forgeLabel}: ${industryBuildingRecipe('Forge')}`} />{worksWait('Steel')}</span></div>
            : <div className="cp-industry-note idle" data-testid="city-idle-forge"><Icon name="ui-alert" size={12} className="ui-mark" /> <span>{`${forgeLabel} stopped: it makes no Steel`}</span></div>;
        })()}
        {industryMode && !godView && city.owner === view.me && (() => {
          const { incoming, outgoing } = cityCorridors(view, city.id);
          return <>
            {incoming.map((c) => c.blocked_at
              ? <div key={`in-${c.from}`} className="production-warning cp-corridor-blocked" data-testid="city-corridor-blocked" role="status"><Icon name="ui-alert" size={12} className="ui-mark" /> Production from {corridorCityName(view, c.from)} interrupted on the road. <button type="button" className="link" onClick={() => useGame.getState().jumpTo(c.blocked_at!, true)}>Show pass</button></div>
              : c.production > 0 && <div key={`in-${c.from}`} className="production-switch cp-corridor" data-testid="city-corridor-in" role="status"><Icon name="building-roadworks" size={14} className="cp-corridor-icon" /> <Amounts text={`+${c.production} Production by road from ${corridorCityName(view, c.from)}`} /></div>)}
            {outgoing.map((c) => c.blocked_at
              ? <div key={`out-${c.to}`} className="production-warning cp-corridor-blocked" data-testid="city-corridor-blocked" role="status"><Icon name="ui-alert" size={12} className="ui-mark" /> Production to {corridorCityName(view, c.to)} interrupted on the road. <button type="button" className="link" onClick={() => useGame.getState().jumpTo(c.blocked_at!, true)}>Show pass</button></div>
              : c.production > 0 && <div key={`out-${c.to}`} className="production-switch cp-corridor" data-testid="city-corridor-out" role="status"><Icon name="building-roadworks" size={14} className="cp-corridor-icon" /> <Amounts text={`Sending ${c.production} Production by road to ${corridorCityName(view, c.to)}`} /></div>)}
          </>;
        })()}

        {productionErrs.map((m, i) => <div key={i} className="order-error production-refused" role="alert" data-testid="production-refused"><Amounts text={`${refusalLine(m)} Choose another build.`} /></div>)}
        {switchNote && <div className="production-switch" data-testid="production-switch" role="status"><Amounts text={`${switchNote}.`} /></div>}
        {pendingBuy && <div className={buyRefusal ? 'order-error production-refused' : 'production-switch'} data-testid="pending-purchase" role={buyRefusal ? 'alert' : 'status'}><Amounts text={pendingBuyText!} />{' '}<button className="btn quiet" aria-label={`Cancel buying ${placedName(pendingBuy.item)}`} disabled={view.finished} onClick={() => editOrders((ord) => toggleBuy(ord, city.id, pendingBuy.item))}>Cancel</button></div>}
        {!d.colony && egyptBuilding && !tombStopped && <div className="production-switch" data-testid="egypt-construction" role="status">{nileSurplus > 0 ? `${city.name}'s ${nileSurplus} surplus Food goes into the ${producing ? placedName(producing) : 'build'} this turn${growth?.state === 'growing' ? '' : `, so ${city.name} doesn't grow`}.` : `${city.name} has no surplus Food to build with this turn.`}{growOption && nileSurplus > 0 && <>{' '}<button className="btn quiet" data-testid="egypt-grow-instead" disabled={view.finished} onClick={() => buildNow(growOption.item)}>Grow instead →</button></>}</div>}
        {isGrow(producing) && queue[1] && !tombStopped && <div className="production-switch" data-testid="egypt-grow-queue" role="status">{`Grow once, then start the next item (${itemName(queue[1], owner?.faction)}).`}</div>}
        {!d.colony && parkedText && <div className="production-choose" data-testid="production-choose"><b>Choose a new build.</b> <Amounts text={parkedText} /></div>}
        {productionWarning && <Tip as="div" className={startsItself(productionWarning) ? 'production-switch' : 'production-warning'} content={FORECAST_ASSUMPTIONS}><Amounts text={productionWarning} /></Tip>}
        {shownBanks.length > 0 && <Tip as="div" className="cp-banked" content="Your city keeps this progress for later. Switch an active unit to a newer form to carry its progress over.">
          <span data-testid="city-banked"><span className="lbl">Kept</span> {shownBanks.map((b) => `${placedName(b.item)}\u00a0${ofCost(b.progress, b.item)}`).join(' · ')}</span>
        </Tip>}
      </div>
  </>;
  return (
    <div ref={panel} className="panel city-panel" style={{ ['--pc' as string]: col }}>
      {headWith(<>
      <div className="cp-yields" aria-label="City yields per turn" data-testid="city-yields">
        {YIELD_KEYS.filter((k) => !(owner?.faction === 'Inca' && k === 'gold')).map((k) => owner?.faction === 'Egypt' && k === 'production' ? (
          // The Nile: Egypt has no Production, so this cell says what its surplus Food builds instead.
          <Tip key={k} content={`Egypt has no Production. Surplus Food builds what ${city.name} is working on, or grows it if you choose Grow.`} className="cp-yield" placement="top">
            <span><YieldIcon k="food" size={15} /> <b data-testid="city-nile-builds">{egyptBuilding ? egyptProgress : 0}</b></span>
            <span className="cp-yield-l">Builds</span>
          </Tip>
        ) : (
          <Tip key={k} content={<YieldSourceTable yields={yields} k={k} population={eaten ? city.population : undefined} />} summary={<CityYieldHover yields={yields} k={k} eaten={k === 'food' && eaten ? eaten : undefined} />} className="cp-yield" placement="top">
            {/* Food is what is left after the population eats, so a starving city reads negative (8.9.23 review: a gross "+2 Food" beside "losing population"). Occupied cities and cities in resistance neither eat nor grow. */}
            <span><YieldIcon k={k} size={15} /> <b className={k === 'food' && surplus < 0 ? 'neg' : undefined} data-testid={k === 'food' ? 'city-food-net' : undefined}>{k === 'food' ? signed(surplus) : yields.total[k]}</b></span>
            <span className="cp-yield-l">{YIELD_LABEL[k]}</span>
          </Tip>
        ))}
      </div>
      {/* Pinned with the yields it explains: an idle city opens scrolled to its build list (#4755). */}
      {corruptionLine && <Tip as="div" className="cp-corruption" content={<RowDetails lines={corruptionRule(d.corruption!, d.buildings.some((b) => buildingFamily(b) === 'Market'))} />}><span data-testid="city-corruption"><Amounts text={corruptionLine} /></span></Tip>}
      {supply && <Tip as="div" className="cp-corruption" content={<RowDetails lines={supply.rows} />}><span data-testid="city-supply"><Amounts text={supply.line} /></span></Tip>}
      </>)}
      {status}
      {!observerActive && city.owner === view.me && !held && !runsItself(view, city) && !effectiveRazing && !view.finished && <AskCity key={city.id}
        view={view} cityId={city.id} orders={orders} surplus={surplus} faction={faction} yields={yields} idle={d.idle_yields ?? d.yields} queue={queue} producing={producing}
        turns={buildTurns} warning={productionWarning} options={d.resistance > 0 ? [] : [...listOptions.filter(o => o.item.kind === 'Building'), ...directCards, ...terrainPlaceCards]} />}
      {askedForge && <section className="cp-ask" data-testid="forge-ask" aria-label="The governor asks">
        <div className="cp-block production-choose-block">
          <div className="cp-choose-title">The governor asks: build a {forgeName}?</div>
          <p className="pv-note">It costs Iron, so the choice is yours.</p>
        </div>
        <div className="prod-list choosing">{renderOption(askedForge, undefined, true)}</div>
      </section>}
      {d.colony ? <section className="cp-block" data-testid="colony-status">
        <b>Colony · Automatic development</b>
        <p>This colony improves deposits for your empire and chooses its own builds. Send military units to defend it.</p>
      </section> : held && <section className="cp-block pv-card" data-testid="occupied-city-card" aria-label={`${city.name} is occupied`}>
        <p className="pv-note">{occupiedLine(view, city)}</p>
        <p className="hint warn">If the garrison dies, replace it with your own military unit by the end of movement or lose the city.</p>
        {!observerActive && enemy !== undefined && city.raze_progress && (effectiveRazing || city.raze_progress[0] > 0) && <p className="hint warn">Peace before the fire ends costs you credit for {city.raze_progress[1]} population.</p>}
        {!observerActive && enemy !== undefined && <button type="button" className="btn primary" data-testid="occupied-peace" disabled={view.finished}
          onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: enemy, kind: 'Peace', ask: city.id } })}>{settleButton(view, enemy, city.id)}</button>}
      </section>}
      {held && !observerActive && razeControl}
      {city.owner === view.me && based.length > 0 && <div className="city-hangar" aria-label={`City hangar: ${based.length} of ${hangarCap} slots used`} data-testid="city-hangar">
        {/* A capacity of 2 or 3 is a slot count: one slot per place, filled with the aircraft's icon and a health tick, empty slots outlined. */}
        <Tip content={`Aircraft based in ${city.name}: ${based.length} of ${hangarCap} hangar slots used.`}><b>Hangar</b></Tip>
        {Array.from({ length: Math.max(hangarCap, based.length) }, (_, i) => {
          const a = based[i];
          if (!a) return <span key={`empty-${i}`} className="hangar-slot empty" role="img" aria-label="Empty hangar slot" data-testid="hangar-slot-empty" />;
          const name = baseItemName({ kind: 'Unit', unit: a.kind }, owner?.faction);
          // What it does this turn, as its card says it ("Striking this turn, so it will not intercept"): the card moves on after an order.
          const doing = a.owner === view.me ? airHeadline(a, city, airState(view, city, a, acceptedOrders, airHeld), view, acceptedOrders) : null;
          const active = selection?.kind === 'air' && selection.id === a.id;
          return <Tip key={a.id} content={`${name} · ${a.hp} health${doing ? ` · ${doing}` : ''}. Select it.`}>
            <button className={`hangar-slot filled${active ? ' active' : ''}`} aria-pressed={active} aria-label={`${name}, ${a.hp} health${doing ? `, ${doing}` : ''}`} data-testid="hangar-slot" data-plane-slot={a.id} onClick={() => useGame.getState().select({ kind: 'air', id: a.id }, true)}>
              <Icon name={unitIconName(a.kind, owner?.faction)} size={18} />
              <span className="hangar-hp" aria-hidden="true"><span style={{ width: `${a.hp}%`, background: healthColor(a.hp / 100) }} /></span>
            </button>
          </Tip>;
        })}
      </div>}
      {city.owner !== view.me && city.visible && (view.air_sightings ?? []).some((a) => a.city === city.id) && <div className="city-hangar" aria-label="Visible rival hangar">
        <b>Hangar in sight</b>
        {(view.air_sightings ?? []).filter((a) => a.city === city.id).map((a, i) => <span key={i}>{baseItemName({ kind: 'Unit', unit: a.kind }, shownFaction)}</span>)}
      </div>}
      {d.resistance > 0 && !isOccupied(city) && (
        <Tip as="div" className="cp-block cp-resist" content="A captured city resists: no Food, Production, growth or border growth until resistance ends.">
          <ProgressBar testId="city-resistance" subject={city.id} label="Resistance after capture" tone="paused" color={YIELD_COLORS.production}
            value={Math.max(0, CAPTURE_RESISTANCE_TURNS - d.resistance)} max={CAPTURE_RESISTANCE_TURNS}
            turns={`${d.resistance} turn${d.resistance === 1 ? '' : 's'} left`} />
        </Tip>
      )}
      {!held && <div className="cp-progress" data-testid="city-progress">
        <div className="cp-progress-cell cp-territory-bar" onPointerEnter={() => setClaimHover(true)} onPointerLeave={() => setClaimHover(false)}
          onFocus={() => setClaimHover(true)} onBlur={() => setClaimHover(false)}>
          <Tip as="div" content={growthTip} summary={growthHeld ?? `Grows at ${d.growth_threshold} Food. Each growth claims one more tile.`}>
            <ProgressBar testId="city-growth" subject={city.id} label={growthLabel} name={growthLabelText} color={YIELD_COLORS.food}
              value={d.food_stored} max={d.growth_threshold} amount={`${d.food_stored}/${d.growth_threshold}`} foot={claimFoot ?? <span />}
              turns={growthTurns} tone={growth?.state === 'starving' ? 'bad' : growth?.state === 'growing' ? 'neutral' : 'paused'} />
          </Tip>
        </div>
      </div>}
      {ownedWonders.length > 0 && <div className="cp-wonders" data-testid="city-wonders">
        {ownedWonders.map((w) => (
          <Tip key={`${w.hex.q},${w.hex.r}`} as="div" className="cp-wonder" content={`${wonderBonusSentence(w.wonder)} It follows the tile: lose the tile and the bonus goes with it.`}>
            <img src={wonderArt(w.wonder, 'b', 128)} width={26} height={26} alt="" />
            <span><b>{WONDER_INFO[w.wonder].name}</b> +{WONDER_PERCENT}% {wonderYieldWord(w.wonder)}{w.amount ? <> (<b>+{w.amount}</b> <YieldIcon k={WONDER_INFO[w.wonder].yield} size={13} />)</> : null}</span>
          </Tip>
        ))}
      </div>}
      <div className="cp-economy-row">
        <details className="cp-economy" open={territory.open} onToggle={(e) => setTerritoryOpen(e.currentTarget.open)}><summary>
          <span data-testid="city-tiles">Tiles</span>{' '}
          <span className="cp-economy-borders" data-testid="city-territory">{counts.worked} worked · {counts.owned} owned</span>
        </summary>
          <div className="cp-territory">
            <Tip as="div" className="hint" summary="The city claims one more tile for each population above 1." content={<div className="bd"><div className="bd-note">This city works every tile it owns within {reach} tiles. Each population above 1 claims one more tile next to its border, nearest first and the best by its focus within a ring. An out-of-reach tile goes to another city of yours that can work it, if there is one. Otherwise it keeps rivals out. {TILE_RELEASE_RULE}</div></div>}>
              Works every tile it owns within {reach} tiles{counts.owned > counts.worked ? ` · ${counts.owned - counts.worked} claimed, not worked` : ''}
            </Tip>
          </div>
        </details>
        {!godView && city.owner === view.me && <button className="link cp-compare" onClick={() => openPanel('Cities')}>Compare cities{!watching && <> <kbd>C</kbd></>}</button>}
      </div>
      {/* A building city has no picker header, so the tile purchase sits right under the tile count. */}
      {!d.colony && !held && !idleChoice && buyTile('territory')}

      {province && <section className="cp-block pv-card" data-testid="city-province" aria-label={province.name}>
        <div className="pv-card-head"><b>{province.name}</b><small>Province. Its governor puts first:</small></div>
        <FocusPicker province={province} faction={faction} orders={orders} disabled={observerActive || view.finished} />
        {!observerActive && <CityRunner view={view} city={city} orders={orders} disabled={view.finished} />}
      </section>}
      {!observerActive && !held && city.owner === view.me && (mayJoinProvince(view, city.id) || movesThisTurn(orders, 'RunByHand', city.id)) && <section className="cp-block" aria-label="Who runs this city">
        <CityRunner view={view} city={city} orders={orders} disabled={view.finished} />
      </section>}
      {!held && nowBlock}

      {!d.colony && !observerActive && !held && <>
      {/* The production queue: its own section under "Now producing", never hidden. */}
      {city.owner === view.me && !(idleHead && !next && !missionFirst) && <section className="cp-block production-queue" data-testid="production-queue" aria-label="Production queue">
        {/* The first item is the one in "Now producing" above, so it is not listed twice; the rows start at #2 and the up arrow on #2 swaps it in. */}
        {behind <= 0 && missionFirst
          ? <><div className="queue-head"><span className="lbl">Next</span></div>{missionFirst}</>
          : next
          ? <p className="queue-empty" data-testid="governor-next"><span className="lbl">Next</span> {next} · the governor’s choice</p>
          : idleChoice
          ? <p className="queue-empty"><span className="lbl">Queue</span> Empty · add from the list below</p>
          : behind === 0
            ? <p className="queue-empty"><span className="lbl">Queue</span> Nothing after this · add from the list below</p>
          : <>
            <div className="queue-head"><span className="lbl">Next in queue</span><span className="queue-count-note">{behind} item{behind === 1 ? '' : 's'} · {(missionNote || missionNext) && !projectHolds(view, city.id, orders ?? [], producing) ? 'after the mission’s work' : 'builds in this order'}</span></div>
            {projectStall && (() => {
              const movedQueue = queueAfterMovingProjectToEnd(queue, projectStall.projectIndex);
              const moveBlocker = queueEditBlocker(queueEditCtx, queue, movedQueue, { kind: 'move' });
              const removeQueue = queue.filter((_, j) => j !== projectStall.projectIndex);
              const removeBlocker = queueEditBlocker(queueEditCtx, queue, removeQueue, { kind: 'remove', index: projectStall.projectIndex });
              return <div className="production-warning cp-project-stall" role="status" data-testid="infinite-project-stall">
                <span><Icon name="ui-alert" size={12} className="ui-mark" /> {projectStall.text}</span>
                {!view.finished && !moveBlocker
                  ? <button type="button" className="btn" data-testid="infinite-project-move-end" onClick={() => changeQueue(movedQueue)}>Move to end</button>
                  : !view.finished && !removeBlocker
                    ? <button type="button" className="btn" data-testid="infinite-project-stop" onClick={() => changeQueue(removeQueue)}>Stop project</button>
                    : null}
              </div>;
            })()}
            {missionFirst}
            <ol aria-label="Production queue" start={2}>
              {queue.map((item, i) => {
                if (i <= nowAt) return null;
                const nthWalls = isUpgradeWalls(item) ? queue.slice(0, i + 1).filter(isUpgradeWalls).length : 0;
                const name = nthWalls ? nthWallsUpgradeName(nthWalls) : itemName(item, owner?.faction);
                const queued = listOptions.find((o) => sameItem(o.item, item));
                // Build now can resume or carry progress. In the queue only the first copy
                // can use its bank, and earlier builds finish before this one starts.
                const earlier = queue.slice(0, i);
                const repeatUnit = item.kind === 'Unit' && earlier.some((q) => sameItem(q, item));
                // Projects leave idle Production for the first build. A displaced active build keeps its own work.
                const storeUsed = queued && !sameItem(d.producing, item) && queued.production_stored > queued.production_banked
                  && earlier.some((q) => q.kind !== 'Project');
                const remaining = queued ? queued.cost - (repeatUnit ? 0 : queued.production_banked) : 0;
                // Each queued Upgrade Walls costs 80 more than the one before, and an unwalled city
                // has no option to price it: time the row from its own stack's cost.
                const wallsRate = d.building_rate ?? 0;
                const wallsLeft = nthWalls ? upgradeWallsCost((city.walls_upgrades ?? 0) + nthWalls - 1) - (nthWalls === 1 ? bankOf(item) : 0) : 0;
                const turns = nthWalls
                  ? wallsLeft <= 0 ? 1 : wallsRate > 0 ? Math.ceil(wallsLeft / wallsRate) : -1
                  : queued && (repeatUnit || storeUsed || carryTo(queued) > 0) && queued.turns > 0
                  ? remaining <= 0 ? 1 : queued.yields.total.production > 0 ? Math.ceil(remaining / queued.yields.total.production) : -1
                  : queued?.turns;
                const blocker = queued?.resource_blocker;
                const blockerText = blocker ? lowerFirst(shortReason(blocker)) : null;
                const blockerChipTarget = blocker ? shortKind(blocker) : null;
                const note = !repeatUnit && bankOf(item) > 0 ? `${ofCost(bankOf(item), item)} kept` : null;
                const underAttack = !!d.walls_blocked && waitsUnderAttack(item);
                const growTail = isGrow(item) ? (i < queue.length - 1 ? 'Grow once (+1 pop)' : 'Keeps growing') : null;
                const unavail = !queued && !nthWalls ? unavailable.find((u) => sameItem(u.item, item)) : undefined;
                const unavailPrereq = unavail ? (unavail.prerequisite_building ?? (/^Needs a working Factory\b/.test(unavail.reason) ? 'Factory' : null)) : null;
                const noTurns = tombStopped ? { label: 'waits for the Royal\u00a0Tomb', title: 'Egypt’s Royal Tomb stops every city’s build while it is under way.' }
                  : unavail ? {
                    label: unavailPrereq && queue.slice(0, i).some((q) => q.kind === 'Building' && q.building === unavailPrereq)
                      ? `after ${itemName({ kind: 'Building', building: unavailPrereq }, faction)}`
                      : lowerFirst(whyUnavailable(unavail).short).replace(/\.$/, ''),
                    title: whyUnavailable(unavail).full,
                  }
                  : queued && item.kind === 'Project' && !isGrow(item)
                    ? { label: projectRate(item, queued.yields), title: undefined }
                  : queued || nthWalls ? { label: 'no output', title: `${city.name} has no ${costYield(faction ?? 'India')} for this build at current yields.` }
                  : { label: "can't start here now", title: `${city.name} can't start this build right now, so no turn count can be shown.` };
                const hasTurns = !!(turns && turns > 0);
                const upNext = [...queue];
                upNext[i - 1] = item;
                upNext[i] = queue[i - 1]!;
                const upBlocker = queueEditBlocker(queueEditCtx, queue, upNext, { kind: 'move' });
                const downNext = i < queue.length - 1 ? [...queue] : null;
                if (downNext) { downNext[i] = queue[i + 1]!; downNext[i + 1] = item; }
                const downBlocker = downNext ? queueEditBlocker(queueEditCtx, queue, downNext, { kind: 'move' }) : null;
                const removeNext = queue.filter((_, j) => i !== j);
                const removeBlocker = queueEditBlocker(queueEditCtx, queue, removeNext, { kind: 'remove', index: i });
                const upBtn = <button className="queue-move" aria-label={`Move ${name} up`} title={upBlocker ? undefined : `Move ${name} up in the queue`}
                  aria-disabled={upBlocker ? true : undefined} aria-description={upBlocker ?? undefined} disabled={view.finished}
                  onClick={() => upBlocker ? refuseQueueEdit(upBlocker) : changeQueue(upNext)}><Icon name="ui-chevron-up" size={14} /></button>;
                const downBtn = <button className="queue-move" aria-label={`Move ${name} down`} title={downBlocker ? undefined : `Move ${name} down in the queue`}
                  aria-disabled={downBlocker ? true : undefined} aria-description={downBlocker ?? undefined} disabled={view.finished || i === queue.length - 1}
                  onClick={() => { if (downBlocker) refuseQueueEdit(downBlocker); else if (downNext) changeQueue(downNext); }}><Icon name="ui-chevron-down" size={14} /></button>;
                const removeBtn = <button className="queue-remove" aria-label={`Remove ${name} from queue`} title={removeBlocker ? undefined : `Remove ${name} from the queue`}
                  aria-disabled={removeBlocker ? true : undefined} aria-description={removeBlocker ?? undefined} disabled={view.finished}
                  onClick={() => removeBlocker ? refuseQueueEdit(removeBlocker) : changeQueue(removeNext)}><Icon name="ui-cross" size={12} /></button>;
                return <li key={`${i}-${itemKey(item)}`}>
                  <span className="queue-badge">{i + 1}</span>
                  <ItemArt item={item} faction={owner?.faction} size={18} />
                  <span className="queue-text">
                    <span className="queue-name">{name}</span>
                    <span className="queue-sub">{note && <><span className="queue-note">{note}</span><span aria-hidden="true"> · </span></>}<span className={`queue-turns${growTail || (blockerText && !blockerChipTarget) || (!underAttack && !blockerText && !hasTurns) ? ' queue-turns-wrap' : ''}`} title={underAttack ? WALLS_UNDER_ATTACK_NOTE : blocker ? blocker : growTail ? (i < queue.length - 1 ? 'Grow once, then start the next item' : undefined) : !hasTurns ? noTurns.title : undefined}>{underAttack ? 'under attack' : blockerText ? (blockerChipTarget ? <ResourceReason text={blockerText} resource={blockerChipTarget} /> : blockerText) : growTail ?? (hasTurns ? `${turns} turn${turns === 1 ? '' : 's'}` : noTurns.label)}</span></span>
                  </span>
                  {upBlocker ? <Tip content={upBlocker} placement="top">{upBtn}</Tip> : upBtn}
                  {downBlocker ? <Tip content={downBlocker} placement="top">{downBtn}</Tip> : downBtn}
                  {removeBlocker ? <Tip content={removeBlocker} placement="top">{removeBtn}</Tip> : removeBtn}
                </li>;
              })}
            </ol>
            {queueNotice?.city === city.id && queueNotice.queueSig === queueSig && <div className="queue-edit-notice" role="status" data-testid="queue-edit-notice">
              <Icon name="ui-alert" size={11} className="ui-mark" /><Amounts text={queueNotice.text} />
            </div>}
          </>}
      </section>}

      {!d.colony && razeControl}
      <div className="cp-block production-choose-block">
        {/* How Build and Queue differ is one hover away, so the choices start right under the title. */}
        <Tip as="div" className="cp-choose-title" content={BUILD_RULE}>{province ? 'Choose a build yourself' : tombStopped ? 'Queue for after the Royal Tomb' : `Choose what ${city.name} builds`}</Tip>
        {storedNote && <Tip content={`${d.production_stored} ${costYield(faction ?? 'India')} stored, up to ${d.idle_production_cap}. Your next build starts with it.`}><span className="cp-stored" data-testid="city-stored">{storedNote}</span></Tip>}
        {!touch && !idleHead && !tombStopped && <span className="cp-queue-hint" data-testid="queue-hint">Shift+click to queue</span>}
      </div>
      {province && <p className="hint" data-testid="own-pick-note">{OWN_PICK_NOTE}</p>}
      {tombStopped && <p className="hint" data-testid="city-tomb-picker">You can still buy with Gold.</p>}
      {buyline}
      {idleChoice && buyTile('row')}
      {growOption && <><div className="cp-sub">Growth</div><div className="prod-list">{renderOption(growOption)}</div></>}
      <div className="cp-sub"><span>Units</span>{idleChoice && buyTile('inline')}</div>
      <div className={`prod-list ${producing ? '' : 'choosing'}`}>
        {withUnavailable(unitLines(listOptions, owner?.faction ?? 'India'), (line) => line.main.item, listUnavailable.filter((u) => u.item.kind === 'Unit' && !isPermanentlyUnavailable(u, faction, industryMode))).map((r) => r.row ? <div key={itemKey(r.row.main.item)}>
          {renderOption(r.row.main, r.row.keeps)}
          {r.row.better && renderBetter(r.row.better)}
          {r.row.older.length > 0 && <details className="unit-line"><summary>Also: {r.row.older.map((o) => itemName(o.item, owner?.faction)).join(', ')}</summary>{r.row.older.map((o) => renderOption(o))}</details>}
        </div> : renderUnavailable(r.unavailable))}{permanentLine(listUnavailable.filter((u) => u.item.kind === 'Unit'), listOptions.filter((o) => o.item.kind === 'Unit')) && <p className="prod-faction-rule" role="note">{permanentLine(listUnavailable.filter((u) => u.item.kind === 'Unit'), listOptions.filter((o) => o.item.kind === 'Unit'))}</p>}
      </div>
      <CityHire view={view} city={city} />
      <div className="cp-sub">Buildings</div>
      <div className={`prod-list ${producing ? '' : 'choosing'}`}>{renderBuildingPicker(listOptions.filter((o) => o.item.kind === 'Building' && o !== askedForge), listUnavailable.filter((u) => u.item.kind === 'Building'))}</div>
      {permanentLine(listUnavailable.filter((u) => u.item.kind === 'Building'), listOptions.filter((o) => o.item.kind === 'Building')) && <p className="prod-faction-rule" role="note">{permanentLine(listUnavailable.filter((u) => u.item.kind === 'Building'), listOptions.filter((o) => o.item.kind === 'Building'))}</p>}
      {improvements}

      {owner?.faction === 'Mongols' && <section aria-label="Yam Relay Station"><div className="cp-sub">Yam Relay Station · one per empire</div>{yamCard && <div className="prod-list">{renderOption(yamCard)}</div>}{!yamCard && <p className="hint">{yamRelayHint(view, city, orders)}</p>}</section>}
      <section className="cp-great-works" aria-label="World wonders">
        <h3 className="cp-great-works-head">World wonders</h3>
        <p className="hint" data-testid="wonders-for-missions">{wonderAskedIn(view, city.id, orders)
          ? availableWonderCards.length ? 'Your mission here asks for one. Choose Build, then pick a highlighted tile.' : 'Your mission here asks for one, but this city can’t build one yet.'
          : availableWonderCards.length ? 'You can build another here until this mission is done.' : 'You build one when a mission asks for it.'}</p>
        {availableWonderCards.length > 0 && <div className="prod-list">{availableWonderCards}</div>}
      </section>
      {/* Projects come last, as in Civ 6: the fallback when nothing else is worth building (Sam, 2026-11-22). */}
      {d.options.some((o) => o.item.kind === 'Project' && !isGrow(o.item)) && <><div className="cp-sub">Projects</div><div className="prod-list">{d.options.filter((o) => o.item.kind === 'Project' && !isGrow(o.item)).map((o) => renderOption(o))}</div></>}

      </>}

      <div className="cp-foot">
        <Tip content="Buildings in this city">
          <span className="lbl">Buildings</span>{' '}
          {d.buildings.length ? d.buildings.map((b, i) => {
            const name = itemName({ kind: 'Building', building: b }, owner?.faction);
            return <span key={b}>{i > 0 && ', '}{name}</span>;
          }) : <span className="muted">none</span>}
        </Tip>
      </div>
      {errs.map((m, i) => (
        <div key={i} className="order-error">
          {m}
        </div>
      ))}
    </div>
  );
}
