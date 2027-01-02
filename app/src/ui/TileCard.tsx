import { cityAfterOrders } from '../tombForecast';
import { missionsLaid } from '../missions/model';
import type { CityView, Faction, Hex, Order, OrderError, PlayerView, UnitKind, Yields } from '../types';
import { alpinePassesEnabled, RULES, TERRAIN_YIELDS, FACTION_ADJECTIVE, BUILDING_NAME, defenseBonus, eraName, isNoGoldPlayer, viewerMoveCost, itemName, ownedName, improvementName, isGreatWork, unitEraTier } from '../data';
import { improvementKindFor, isDormant } from '../improvements';
import { shelterNotice } from '../path';
import { bountyUnit, freedLine } from '../foreignCity';
import { cityReach } from '../capitalSupply';
import { distance, hexEq, tileIndex } from '../hex';
import { occupiedCityAt } from '../map/occupied';
import { handicapLevel, unitStrength } from '../map/unitEra';
import { isCalmRouteNote } from '../path';
import { declaredWarTeams, empireIfMet, empireOfPlayer, factionIfMet, hideUnmetLandmarks, placeName, unmetPlayer, withDeclaredWars } from '../empires';
import { possessiveName, upperFirst, verbFor } from '../plural';
import { Icon, YIELD_KEYS, YIELD_LABEL, YieldIcon } from './bits';
import { RelationBadge } from './ringMedallion';
import { terrainYields } from '../settlement';
import { provinceOf } from '../provinces';
import { provinceMarks } from '../map/provinceDots';
import { RESOURCE_INFO, aWorks, bonusYieldName, DEPOSIT_HOLDS, digRate, empireHolds, improvedTerrainBonus, isStrategic, lackedResources, nileYields, resourceBenefitLines, runningLow, tileYields, withThe } from '../resources';
import { playerColor, playerInk } from '../theme';
import { cityAfterPurchases, pendingSpend } from './productionPurchases';
import { celticSack, cityOccupiedLine, cityProductionWarning, occupationLockWarning, occupationTileLine, startsItself } from './forecastWarnings';
import { growThenText, productionProgress, projectRate, yieldsText } from '../cityProgress';
import { Amount, Amounts } from './Amounts';
import { cityFireStatus } from '../format';
import { usePlacedCard, type CardAnchor } from './usePlacedCard';
import { useMapDisplay } from '../platform/mapDisplay';
import { scholarLine } from '../scholars';
import { BARBARIAN_INK, campAt, CAMP_CLEAR_GOLD, isBarbarian } from '../barbarians';
import { emptyCampLine, guardedCampLine } from '../campPrize';
import { hireSiteAt } from '../hire';
import { emptyCampAt } from '../rangedTargets';
import { isReadOnlyObserver, useGame } from '../store';
import { buildingIconName, isGrow, sameItem, wallLevelLabel, wonderTileText, MAX_WALL_UPGRADES } from '../data';
import { atWar, relationKindOf } from '../diplomacy';
import { WONDER_INFO, cityWonders, holdingCity, wonderArt, wonderBonusParts, wonderDiscoveryLine, wonderGainNote, wonderGainText, wonderOffer, wonderUseless, wonderYieldWord } from '../wonders';
import { FactionSeal } from '../brand/ornaments';
import { RankMark } from './RankMark';
import { buildingArtSlug, slugUrl } from '../unlockArt';
import { pendingProduction, productionQueue, sleepOrderText } from '../orders';
import { capitalMark, isUnseated, replacementTileLine, unseated } from '../capitalMark';
import { CapitalNote, ReplacementNote } from './CapitalStar';
import { GOAL_CITY_ICON, goalCities, goalCitiesAt, goalCityLine, tombSiteAt, tombSiteLine } from '../goalCities';
import { cityBuyTileLines } from '../buyCity';
import { blockedCorridorsAt, cityCorridors, corridorCityName, isIndustryMode } from '../industry';

export const tileDefenceText = (bonus: number) => `+${bonus} defence`;

/** The Walls of Constantinople on a city's tile: what a capture does. */
export function constantinopleWallsLine(view: PlayerView, city: { owner: number }): string {
  if (isUnseated(view)) return 'Walls of Constantinople. Taking the city destroys them';
  return `Walls of Constantinople. ${city.owner === view.me ? 'Lose the city and they are destroyed' : 'Take the city and they are destroyed'}`;
}

/** Delayed hover card describing a tile. */
/** A stable empty list: a fresh `[]` from the store selector re-renders forever. */
const NO_ORDERS: Order[] = [];
const NO_ERRORS: OrderError[] = [];

export function TileCard({ view: shown, hex, anchor, routeWarning, blockedReason, reinforcement, note, refusal, givesUp }: { view: PlayerView; hex: Hex; anchor?: CardAnchor; routeWarning?: string; blockedReason?: string; reinforcement?: { text: string; late: boolean }; note?: string; refusal?: string; /** What a wonder placed here gives up, which `note` states. */ givesUp?: Yields | null }) {
  const placed = usePlacedCard<HTMLDivElement>(anchor);
  const selection = useGame((st) => st.selection);
  const watching = useGame(isReadOnlyObserver);
  const solid = useMapDisplay((s) => s.solid);
  const orders = useGame((st) => st.orders[st.seat]) ?? NO_ORDERS;
  const errors = useGame((st) => st.errors[st.seat]) ?? NO_ERRORS;
  // The end of the game names everyone, as on the map: without a record of who was met, every empire counts as met (`unmetTeam`).
  const seen = shown.finished && shown.diplomacy ? { ...shown, diplomacy: { ...shown.diplomacy, met: undefined } } : shown;
  const view = hideUnmetLandmarks(seen, watching ? seen : withDeclaredWars(seen, orders, errors));
  const declaredTeams = watching ? [] : declaredWarTeams(orders, errors);
  /** Relation badge for a tile or unit owner: a valid queued War displays "War declared" ("War queued" on an empire not met yet) while keeping engine treaty timing untouched. */
  const relationBadgeOf = (ownerId: number, team: number | undefined): { kind: 'War' | 'Peace' | 'Alliance'; text?: string } | null => {
    const kind = relationKindOf(view, ownerId);
    if (!kind) return null;
    if (kind !== 'War' && team !== undefined && declaredTeams.includes(team)) return { kind: 'War', text: unmetPlayer(view, ownerId) ? 'War queued' : 'War declared' };
    return { kind };
  };
  const reader = watching ? unseated(view) : view;
  const t = view.tiles[tileIndex(hex, view.width, view.height)];
  if (!t?.terrain) {
    if (t?.landmark) return <div className="tilecard" ref={placed.ref} style={placed.style}>
      <div className="tilecard-head"><b>{BUILDING_NAME[t.landmark.building]}</b><span className="muted">{placeName(view, hex)}</span></div>
      <div className="tilecard-row">{isGreatWork(t.landmark.building) ? `This wonder occupies its tile.` : `This building occupies its tile.`}</div>
    </div>;
    // Rome's Colonia and Egypt's tomb are public: their tile answers the hover with whose goal it is and who scores.
    const goalHere = goalCities(view).filter((g) => hexEq(g.at, hex));
    if (goalHere[0]) return <div className="tilecard" ref={placed.ref} style={placed.style}>
      <div className="tilecard-head"><b>{goalHere[0].name}</b><span className="muted">{placeName(view, hex)}</span></div>
      {goalHere.map((g) => <div key={g.kind} className="tilecard-row tilecard-goal-city" data-testid={`tile-goal-${g.kind}`}><Icon name={GOAL_CITY_ICON[g.kind]} size={14} /> <Amounts text={goalCityLine(reader, g)} /></div>)}
      <div className="tilecard-row muted">Unexplored: its place is public, the land around it is not.</div>
    </div>;
    return null;
  }
  // The same faction-adjusted yields the map's yield icons count; the base terrain is the breakdown.
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const base = TERRAIN_YIELDS[t.terrain];
  // Worked-tile yields include the resource or terrain improvement (the view hides unrevealed resources).
  const y0 = faction ? tileYields(faction, t) : base;
  const terrainOnly = faction ? terrainYields(faction, t.terrain) : base;
  const adjusted = YIELD_KEYS.some((k) => terrainOnly[k] !== base[k]);
  const nile = faction === 'Egypt';
  const resource = t.resource ?? null;
  const mc = viewerMoveCost(view, t.terrain, t.road);
  const movesLine = mc === null
    ? t.terrain === 'Mountains' && alpinePassesEnabled(view)
      ? shelterNotice(view, hex) ?? 'Only Swiss units can enter'
      : "Land units can't enter"
    : t.road
      ? `Road · costs 1 move (${viewerMoveCost(view, t.terrain)} off road)`
      : `Costs ${mc} ${mc === 1 ? 'move' : 'moves'}`;
  const def = defenseBonus(t.terrain);
  const scholar = solid && !givesUp ? scholarLine(view, hex) : null;
  const owner = t.owner !== null ? view.players.find((p) => p.id === t.owner) : null;
  // Fogged land shows its owner now, so that can be an empire you have not met: the card never says who (`unmetTeam`), even once you queue War on it (#4553).
  const unmetOwner = !!owner && unmetPlayer(view, owner.id);
  const ownerFaction = unmetOwner ? undefined : owner?.faction;
  const units = view.units.filter((u) => hexEq(u.pos, hex));
  const city = view.cities.find((c) => hexEq(c.pos, hex));
  const cityOwner = city && !unmetPlayer(view, city.owner) ? view.players.find((p) => p.id === city.owner) : undefined;
  const cityFaction = cityOwner?.faction;
  const bountyPays = city && bountyUnit(view, city);
  const camp = campAt(view, hex);
  // A barbarian camp or unit on an owned tile: it yields nothing to its owner (Civ 6).
  const barbarianHeld = !!owner && !city && (!!camp || units.some((u) => isBarbarian(u.owner)));
  const mover = selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id && u.owner === view.me && u.military) : undefined;
  const productionWarning = city?.visible ? cityProductionWarning(city, orders, faction, view, city.owner === view.me ? pendingSpend(view, orders, errors) : undefined) : null;
  const lockWarning = occupationLockWarning(view, mover, city, true);
  const fire = city?.visible ? cityFireStatus(view, city) : null;
  // One status line, from the same check as the map's faded medallion and the picker's count.
  const kind = resource ? improvementKindFor(resource) : null;
  const hasResourceWorks = !!resource && !!kind && t.improvement?.kind === kind;
  // Which of your cities builds it: the one whose territory holds the tile, else the nearest.
  const holds = (c: (typeof view.cities)[number]) => !!c.detail?.territory.some((h) => hexEq(h, hex));
  const owningCity = t.owner === view.me ? view.cities.find((c) => c.owner === view.me && holds(c)) : undefined;
  // What the dots round it mean.
  const province = owningCity && provinceOf(view, owningCity.id);
  const reach = owningCity ? cityReach(view, owningCity) : 0;
  const outOfReach = !!owningCity && distance(owningCity.pos, hex) > reach;
  const recipient = owningCity && outOfReach ? view.cities
    .filter((c) => c.owner === view.me && c.id !== owningCity.id)
    .map((c) => ({ city: c, distance: distance(c.pos, hex) }))
    .filter(({ city: c, distance: d }) => d <= cityReach(view, c))
    .sort((a, b) => a.distance - b.distance || a.city.id - b.city.id)[0]?.city : undefined;
  const builder = view.cities.filter((c) => c.owner === view.me)
    .sort((x, y) => Number(holds(y)) - Number(holds(x)) || distance(x.pos, hex) - distance(y.pos, hex))[0];
  const dormantNote = resource && kind && isDormant(t, view.me, faction, view.research?.known)
    ? watching ? (isStrategic(resource) ? `Its ${bonusYieldName(resource)} bonus waits for ${aWorks(resource)}` : `Dormant until it has ${aWorks(resource)}`)
    : `${isStrategic(resource) ? `Its ${bonusYieldName(resource)} bonus is dormant` : 'Dormant'}: build the ${improvementName(kind)}${builder ? ` from ${builder.name}'s production list` : " from a city's production list"}`
    : null;
  // The next action for the tile's resource: improve it (yours), claim it (nobody's) or who holds it.
  const ownerName = owner ? empireIfMet(view, owner.id) : 'another empire';
  // War, Peace or Alliance with the tile's owner, as the diplomacy rows show it (your own team shows none).
  const ownerRelation = owner && owner.id !== view.me && (!unmetOwner || declaredTeams.includes(owner.team)) ? relationBadgeOf(owner.id, owner.team) : null;
  const resourceStatus = !resource || !kind ? null
    : hasResourceWorks && t.improvement?.pillaged
      ? `${improvementName(t.improvement.kind, !!t.improvement.upgraded)} (pillaged): no resource bonus${isStrategic(resource) ? (owner?.faction === 'Mali' ? ' and no Gold' : ` and no extra ${RESOURCE_INFO[resource].name}`) : ''} until repaired${t.owner === view.me && builder ? ` from ${builder.name}'s production list` : ''}`
    : hasResourceWorks ? `${improvementName(t.improvement!.kind, !!t.improvement!.upgraded)}: the resource is yielding its bonus`
    : t.owner === null ? watching ? 'Unclaimed' : (isStrategic(resource) ? 'Unclaimed: bring it inside your borders' : 'Unclaimed: bring it inside your borders to improve it')
    : t.owner !== view.me ? (isStrategic(resource) ? `${empireHolds([ownerName.split(' · ')[0] ?? ownerName])} this deposit.${!watching && faction !== 'Mali' && lackedResources(pendingSpend(view, orders, errors).spare()).has(resource) ? ` You don’t have enough ${RESOURCE_INFO[resource].name}: take it or find another.` : ''}` : `In ${possessiveName(withThe(ownerName))} territory`)
    : dormantNote;
  const terrainBonus = !hasResourceWorks && t.improvement && !t.improvement.pillaged
    ? nileYields(faction, improvedTerrainBonus(t.improvement.kind, !!t.improvement.upgraded, !!t.improvement.railways))
    : null;
  const terrainBonusText = terrainBonus && YIELD_KEYS.some((k) => terrainBonus[k] > 0) ? yieldsText(terrainBonus) : null;
  const terrainImprovementStatus = hasResourceWorks || !t.improvement || t.wonder || t.landmark ? null
    : t.improvement.pillaged
      ? `${improvementName(t.improvement.kind, !!t.improvement.upgraded)} (pillaged): no bonus until repaired${t.owner === view.me && builder ? ` from ${builder.name}'s production list` : ''}`
    : terrainBonusText
      ? `${improvementName(t.improvement.kind, !!t.improvement.upgraded)}: ${terrainBonusText}`
    : `${improvementName(t.improvement.kind, !!t.improvement.upgraded)}: improved`;
  // Limited wars: the tile's owner is only the army holding it.
  const occupied = occupiedCityAt(view, hex);
  const enemyHeld = !barbarianHeld && (!!t.blocked || (!!owner && !city && units.some((u) => u.military && !isBarbarian(u.owner) && owner.id === view.me && atWar(view, u.owner))));
  return (
    <div className="tilecard" ref={placed.ref} style={placed.style}>
      {t.landmark ? <div className="tilecard-lead" data-testid="tile-landmark"><LeadArt url={slugUrl(buildingArtSlug(t.landmark.building, ownerFaction), 128) ?? slugUrl(buildingArtSlug(t.landmark.building), 128)} icon={buildingIconName(t.landmark.building)} /><div><b className="tilecard-lead-name">{BUILDING_NAME[t.landmark.building]}</b><span className="tilecard-lead-kind">Wonder tile · {owner ? ownerName : 'unclaimed'}</span></div></div> : t.wonder ? <WonderLead view={view} hex={hex} t={t} watching={watching} /> : resource ? (
        <div className="tilecard-lead" data-testid="tile-resource">
          <Icon name={`resource-${resource.toLowerCase()}`} size={46} label={RESOURCE_INFO[resource].name} />
          <div>
            <b className="tilecard-lead-name">{RESOURCE_INFO[resource].name}</b>
            <span className={`tilecard-lead-kind ${isStrategic(resource) ? 'strategic' : 'bonus'}`}>{isStrategic(resource) ? 'Strategic' : 'Bonus'} resource</span>
            {t.ground && <span className={`tilecard-ground${runningLow(t.ground, digRate(view, resource, t.owner)) ? ' low' : ''}`} data-testid="tile-ground">{t.ground.size} deposit: {t.ground.left} of {DEPOSIT_HOLDS[t.ground.size]} left</span>}
            {city ? null : <span className="muted tilecard-lead-place">{placeName(view, hex)}</span>}
          </div>
        </div>
      ) : (
        <div className="tilecard-head">
          <b>{t.terrain}</b>
          {/* Where it is, by the nearest known city: raw coordinates meant nothing to players. */}
          {city ? null : <span className="muted">{placeName(view, hex)}</span>}
        </div>
      )}
      {resource && !t.wonder && !t.landmark && (
        <div className={`resource-line ${isStrategic(resource) ? 'strategic' : 'bonus'}`}>
          <ul className="tilecard-benefits">
            {resourceBenefitLines(resource, view.research.known, watching ? ownerFaction : faction, watching, isIndustryMode(view), t.ground?.left).map((line) => <li key={line}><Amounts text={line} /></li>)}
          </ul>
          {resourceStatus && <div className={`tilecard-status ${(t.improvement?.pillaged || (isDormant(t, view.me, faction, view.research?.known) && !isStrategic(resource))) ? 'bad' : ''}`} data-testid="tile-improvement"><Amounts text={resourceStatus} /></div>}
        </div>
      )}
      {t.emptied && !resource && <div className="tilecard-status" data-testid="tile-emptied">The {RESOURCE_INFO[t.emptied].name} here has run out.</div>}
      {terrainImprovementStatus && (
        <div className={`tilecard-status ${t.improvement?.pillaged ? 'bad' : ''}`} data-testid="tile-terrain-improvement"><Amounts text={terrainImprovementStatus} /></div>
      )}
      {!!t.improvement?.fertilizer_food && <div className="tilecard-status"><Amounts text={`Fertilizer Works · +${t.improvement.fertilizer_food} Food`} /></div>}
      {routeWarning && <div className={isCalmRouteNote(routeWarning) ? 'tilecard-warn route-note' : 'tilecard-warn'} role={isCalmRouteNote(routeWarning) ? undefined : 'alert'} data-testid="route-warning">{routeWarning}</div>}
      {blockedReason && <div className="tilecard-row blocked" role="status" data-testid="tile-blocked-reason"><Amounts text={blockedReason} /></div>}
      {reinforcement && (reinforcement.late
        ? <div className="tilecard-warn" role="status" data-testid="reinforcement-note"><Icon name="ui-alert" size={13} className="ui-mark" /> <Amounts text={reinforcement.text} /></div>
        : <div className="tilecard-row good" role="status" data-testid="reinforcement-note"><Amounts text={reinforcement.text} /></div>)}
      {refusal && <div className="tilecard-row blocked" role="status" data-testid="tile-refusal"><Icon name="ui-alert" size={13} className="ui-mark" /> <Amounts text={refusal} /></div>}
      {note && <div className="tilecard-row" role="status" data-testid="tile-note"><Amounts text={note} /></div>}
      {t.landmark && <div className="tilecard-row" data-testid="tile-wonder-yield"><Amounts text={isGreatWork(t.landmark.building) ? wonderTileText(t.landmark.building, ownerFaction) : `The tile itself gives nothing.`} /></div>}
      {(resource || t.wonder) && <div className="tilecard-terrain"><b>{t.terrain}</b></div>}
      {/* A wonder's placement note already lists the yields when it gives up all of them. */}
      {!(givesUp && YIELD_KEYS.every((k) => givesUp[k] === y0[k])) && <div className="tilecard-yields">
        {YIELD_KEYS.filter((k) => y0[k] > 0).map((k) => (
          <span key={k}>
            <YieldIcon k={k} /> {y0[k]}
          </span>
        ))}
        {YIELD_KEYS.every((k) => y0[k] === 0) && <span className="muted">No yield</span>}
      </div>}
      {(adjusted || nile) && (
        <div className="tilecard-row muted" data-testid="tile-base-yields">
          Base {t.terrain}: <Amounts text={YIELD_KEYS.filter((k) => base[k] > 0).map((k) => `${base[k]} ${YIELD_LABEL[k]}`).join(', ') || 'none'} /> · {nile ? `The Nile: +${RULES.egyptNileFoodPercent - 100}% Food, no Production` : `${faction} terrain rule applied`}
        </div>
      )}
      {/* Placing a wonder: the tile is always yours, and what it costs to walk there doesn't help the choice. Its defence does. */}
      {(!givesUp || def > 0) && <div className="tilecard-row">
        {!givesUp && movesLine}
        {!givesUp && def > 0 && ' · '}{def > 0 && tileDefenceText(def)}
      </div>}
      {scholar && <div className="tilecard-row" data-testid="tile-scholar">{scholar}</div>}
      {!!t.river && (
        <div className="tilecard-row" data-testid="tile-river">
          {city
            ? 'River · +2 Food (fresh water) · −20% melee across'
            : !t.landmark && t.terrain !== 'Mountains' && mc !== null
              ? 'River · +1 Food (+2 for a city) · −20% melee across · +1 move across (roads on both sides remove the extra move)'
              : 'River · −20% melee across · +1 move across (roads on both sides remove the extra move)'}
        </div>
      )}
      {owner && !givesUp && !(occupied && owner.id === reader.me) && (
        <div className="tilecard-row">
          {unmetOwner ? 'Unknown empire' : <><span className="swatch" style={{ background: playerColor(owner.id) }} />
          <FactionSeal faction={owner.faction} size={14} color={playerInk(owner.id)} /> {owner.id === reader.me ? 'Your territory' : ownerName}</>}
          {ownerRelation && <> <RelationBadge kind={ownerRelation.kind} text={ownerRelation.text} quiet /></>}
        </div>
      )}
      {occupied && <OccupiedRow view={view} me={reader.me} city={occupied} />}
      {owningCity && outOfReach && <div className="tilecard-row muted" data-testid="tile-work-status">
        {recipient
          ? `${owningCity.name} owns this tile beyond its ${reach}-tile work radius. ${recipient.name} will take it over and work it after the next turn.`
          : `Striped: ${owningCity.name} owns this tile beyond its ${reach}-tile work radius. It gives no yield. It blocks rivals.`}
      </div>}
      {province && !givesUp && <div className="tilecard-row muted" data-testid="tile-province">{provinceMarks(province.id)} inside the border mark {province.name}, a province. Its governor chooses builds when you give no orders.</div>}
      {barbarianHeld && <div className="tilecard-row bad" data-testid="tile-denied">Barbarians hold the tile: it yields nothing{resource && isStrategic(resource) ? (owner?.faction === 'Mali' ? ' and gives no Gold' : ` and gives no ${RESOURCE_INFO[resource].name}`) : ''}.</div>}
      {enemyHeld && <div className="tilecard-row bad" data-testid="tile-denied">Enemy unit holds the tile: it yields nothing{resource && isStrategic(resource) ? (owner?.faction === 'Mali' ? ' and gives no Gold' : ` and gives no ${RESOURCE_INFO[resource].name}`) : ''}.</div>}
      {blockedCorridorsAt(view, hex).map((c) => (
        <div key={`cut-${c.from}-${c.to}`} className="tilecard-row bad" data-testid="tile-corridor-blocked">
          <Icon name="ui-alert" size={12} className="ui-mark" /> Production to {corridorCityName(view, c.to)} interrupted at this pass
        </div>
      ))}
      {city && city.owner === view.me && (() => {
        const { incoming, outgoing } = cityCorridors(view, city.id);
        return <>
          {incoming.filter((c) => !c.blocked_at && c.production > 0).map((c) => (
            <div key={`cin-${c.from}`} className="tilecard-row good" data-testid="tile-corridor-in">
              <Amounts text={`+${c.production} Production by road from ${corridorCityName(view, c.from)}`} />
            </div>
          ))}
          {outgoing.filter((c) => !c.blocked_at && c.production > 0).map((c) => (
            <div key={`cout-${c.to}`} className="tilecard-row" data-testid="tile-corridor-out">
              <Amounts text={`Sending ${c.production} Production by road to ${corridorCityName(view, c.to)}`} />
            </div>
          ))}
        </>;
      })()}
      {(camp || units.some((u) => isBarbarian(u.owner))) && faction === 'Celts' && <div className="tilecard-row good">Barbarians don't attack {watching ? 'the Celts' : 'you'}.</div>}
      {city && owner?.id !== view.me && celticSack(view, city, view.me) && <div className="tilecard-row bad">Celts sack this city when they capture it.</div>}
      {t.ruin && <div className="tilecard-row ruin"><Icon name="ruin" size={15} color="currentColor" /> ancient ruin: unexplored</div>}
      {camp && (
        <div className="tilecard-row barbarian-camp">
          <span className="swatch" style={{ background: BARBARIAN_INK.blood }} /> <b>Barbarian camp</b>
          {!camp.visible && <span className="muted"> · last seen</span>}
          <div className="muted" data-testid="camp-prize">{hireSiteAt(view, hex) ? 'Hires out soldiers to you. Select it to hire one.' : emptyCampAt(view, hex)
            ? watching ? <>Nobody guards it. Clearing it pays <Amount n={CAMP_CLEAR_GOLD} unit="Gold" after="." /></> : <Amounts text={emptyCampLine(view, hex)} />
            : watching ? <>Clearing it pays <Amount n={CAMP_CLEAR_GOLD} unit="Gold" /> once its guard is gone.</> : <Amounts text={guardedCampLine(view, hex)} />}</div>
        </div>
      )}
      {city && <div className="tilecard-row">{city.name}{city.visible ? <> · pop {city.population} · strength {city.strength}{cityFaction && city.capture_bounty !== undefined && city.capture_bounty !== null && bountyPays && <> · Capture bounty: ~<Amount n={city.capture_bounty} unit={bountyPays} /></>}</> : <>{city.population_known && <> · pop {city.population}</>}{city.walls && <> · {itemName({ kind: 'Building', building: 'Walls' }, cityFaction)} {wallLevelLabel(Math.max(1, city.walls_level ?? 1))}</>} · out of sight</>}</div>}
      {city?.visible && (city.walls_max_hp ?? 0) > 0 && (city.walls_hp ?? 0) > 0 && <div className="tilecard-row" data-testid="tile-walls">{itemName({ kind: 'Building', building: 'Walls' }, cityFaction)}{city.walls ? ` ${wallLevelLabel(Math.max(1, city.walls_level ?? 1))}` : ''} · {city.walls_hp} of {city.walls_max_hp}{(city.walls_upgrades ?? 0) > 0 && (city.walls_upgrades ?? 0) < MAX_WALL_UPGRADES && <> · <span style={{ whiteSpace: 'nowrap' }}>{city.walls_upgrades} of {MAX_WALL_UPGRADES} upgrades</span></>}</div>}
      {fire && <div className={`tilecard-row${fire.fires && view.players.find((p) => p.id === city?.owner)?.team !== view.team ? ' bad' : ''}`} data-testid="tile-city-fire">{fire.text}</div>}
      {city?.visible && city.razing && <div className="tilecard-row bad" data-testid="tile-razing">Razing: −1 population/turn ({city.population} {city.population === 1 ? 'turn' : 'turns'} left)</div>}
      {city && !watching && freedLine(view, city) && <div className="tilecard-row" data-testid="tile-freed">{freedLine(view, city)}</div>}
      {city?.greece_captive_tech && !unmetPlayer(view, city.owner) && <div className="tilecard-row">{watching ? `${upperFirst(withThe(empireOfPlayer(view, view.me)))} ${verbFor(empireOfPlayer(view, view.me), 'get')} 1 free technology for taking it` : 'Capture it: +1 free technology'}</div>}
      {city && (() => {
        if (!watching && freedLine(view, city)) return null;
        const mark = capitalMark(reader, city);
        const replaced = replacementTileLine(reader, city);
        return mark ? <div className="tilecard-row"><CapitalNote view={reader} mark={mark} testId="tile-capital" /></div>
          : replaced && <div className="tilecard-row"><ReplacementNote text={replaced} testId="tile-replacement" /></div>;
      })()}
      {city && cityBuyTileLines(reader, city).map((l) => <div key={l.key} className={`tilecard-row${l.tone ? ` ${l.tone}` : ''}`} data-testid={`tile-${l.key}`}>
        {l.icon && <><Icon name={l.icon} size={14} /> </>}<Amounts text={l.text} /></div>)}
      {city && goalCitiesAt(view, city.id).map((g) => <div key={g.kind} className="tilecard-row tilecard-goal-city" data-testid={`tile-goal-${g.kind}`}><Icon name={GOAL_CITY_ICON[g.kind]} size={14} /> <Amounts text={goalCityLine(reader, g)} /></div>)}
      {city && (() => { const site = tombSiteAt(missionsLaid(view, orders), city.id); return site ? <div className="tilecard-row tilecard-goal-city planned" data-testid="tile-goal-tomb-site"><Icon name={GOAL_CITY_ICON.tomb} size={14} /> {tombSiteLine(reader, site)}</div> : null; })()}
      {/* Production is private (pillar 6): only your own city's banner meter gets this tooltip line. */}
      {city && city.visible && city.owner === view.me && (() => {
        // This turn's orders applied: a build a mission takes from the governor loses its bonus.
        const planned = cityAfterPurchases(view, cityAfterOrders(view, city, orders), orders, errors);
        const p = productionProgress(planned, faction);
        if (!p) return null;
        const name = p.item ? itemName(p.item, faction) : null;
        // A choice made this turn shows at once, as it does on the banner beside this card.
        const chosen = pendingProduction(orders, city.id);
        const option = chosen && !sameItem(chosen, city.detail?.producing ?? null) ? planned.detail?.options.find((o) => sameItem(o.item, chosen)) : undefined;
        const chosenText = chosen && option ? `Chosen this turn: ${itemName(chosen, faction)}${option.turns > 0 ? ` · ${option.turns} turn${option.turns === 1 ? '' : 's'}` : ''}` : null;
        // A project never finishes, so it shows its per-turn result, never a fraction of a zero cost.
        const d = planned.detail!;
        // Grow with an item queued after it ends when the city grows, so the line names what starts next.
        const next = isGrow(p.item) ? productionQueue(orders, city.id, d.producing, d.production_queue)[1] : undefined;
        const ongoing = p.item?.kind === 'Project' ? projectRate(p.item.project, d.yields, faction, city.population, d) : null;
        const rate = ongoing && next ? growThenText(ongoing, itemName(next, faction)) : ongoing;
        const held = cityOccupiedLine(view, city);
        const text = held ? upperFirst(held) : chosenText ?? (p.state === 'idle' ? 'No production chosen'
          : p.state === 'stalled' ? p.stallText
          : p.state === 'waiting' ? `Queued: ${name} · ${rate ?? `${p.stored}/${p.needed} kept`}`
          : rate ? `Producing ${name}: ${rate}`
          : `Producing ${name}: ${p.stored}/${p.needed}${p.turns !== null ? `, ${p.turns} turn${p.turns === 1 ? '' : 's'}` : ''}`);
        return <div className="tilecard-row" data-testid="tile-city-production">{text}</div>;
      })()}
      {lockWarning && <div className="tilecard-warn" role="alert" data-testid="occupation-lock-warning">{lockWarning}</div>}
      {productionWarning && <div className={`tilecard-row${startsItself(productionWarning) ? '' : ' production-warning'}`}><Amounts text={productionWarning} /></div>}
      {city?.constantinople_walls && <div className="tilecard-row tilecard-goal-city" data-testid="tile-constantinople-walls"><Icon name="building-wallsofconstantinople" size={14} /> <Amounts text={constantinopleWallsLine(reader, city)} /></div>}
      {units.map((u) => (
        <div className="tilecard-row tilecard-unit" key={u.id}>
          {(() => {
            // A teammate or an ally can show you a unit whose empire you have not met.
            const unmet = unmetPlayer(view, u.owner);
            const player = unmet ? undefined : view.players.find((p) => p.id === u.owner);
            const unit = itemName({ kind: 'Unit', unit: u.kind }, player?.faction);
            const name = isBarbarian(u.owner) ? `Barbarian ${unit}` : u.owner === reader.me ? `Your ${unit}` : ownedName(player ? FACTION_ADJECTIVE[player.faction as Faction] : 'Rival', unit);
            // The unit's own badge only when its empire differs from the tile owner's (that row has it already).
            // An empire you have not met gets one only for a War you have queued on it.
            const team = view.players.find((p) => p.id === u.owner)?.team;
            const relation = team !== undefined && u.owner !== view.me && (player || declaredTeams.includes(team)) ? relationBadgeOf(u.owner, team) : null;
            // The forecast's own number for this unit defending. Terrain and resting have their own lines on this card. An empire you
            // have not met counts as fielding the ordinary unit, as on the map's strength marks: its people's own numbers would say who it is.
            const strength = u.military ? unitStrength(u, player?.faction, 'defend', view.rule_experiments).total : u.strength;
            return <>{(player || isBarbarian(u.owner)) && <span className="swatch" style={{ background: playerColor(u.owner) }} />}
              {player ? <FactionSeal faction={player.faction} size={14} color={playerInk(u.owner)} /> : isBarbarian(u.owner) && <Icon name="ui-cross" size={14} color={faction === 'Celts' ? 'currentColor' : BARBARIAN_INK.blood} />}
              {' '}{u.military && <RankMark level={u.level ?? 0} faction={player?.faction} compact />}{u.name && !unmet ? <><b data-testid="tilecard-unit-name">{u.name}</b> · {name}</> : name}{relation && team !== owner?.team && <> · <RelationBadge kind={relation.kind} text={relation.text} quiet /></>}{u.military && ` · ${eraName(unitEraTier(u.kind as UnitKind))}\u00a0era`} · {u.hp} health · strength {strength}{u.military && u.handicap ? ` (${handicapLevel(u)})` : ''}</>;
          })()}
          {occupationTileLine(view, u) && <div data-testid="tile-lock"><Icon name="mark-lock" size={12} className="ui-mark" /> {occupationTileLine(view, u)}</div>}
          {u.fortify > 0 && ` · resting defence +${u.fortify}`}
          {u.standing_order === 'Heal' && ` · ${sleepOrderText(u, true).toLowerCase()}`}
        </div>
      ))}
      {!t.visible && <div className="tilecard-row muted">{(() => {
        const printingPressMet = Boolean(view.map_expansion) && t.owner != null && !unmetPlayer(view, t.owner);
        if (city) {
          return city.population_known
            ? 'Out of sight: owner, population, improvements and Walls are current; other details may be old.'
            : 'Out of sight: owner and Walls are current; other details may be old.';
        }
        return printingPressMet
          ? 'Out of sight: owner and improvements are current; other details may be old.'
          : 'Out of sight: owner and Walls are current; other details may be old.';
      })()}</div>}
    </div>
  );
}

/** "Munich: occupied by Athens, belongs to you", under the colour and seal its stripes wear. */
function OccupiedRow({ view, me, city }: { view: PlayerView; me: number; city: CityView }) {
  const legal = city.occupied_from!, faction = factionIfMet(view, legal);
  const who = (id: number) => id === me ? 'you' : withThe(empireIfMet(view, id));
  return <div className="tilecard-row" data-testid="tile-occupied">
    {faction && <><span className="swatch" style={{ background: playerColor(legal) }} /><FactionSeal faction={faction} size={14} color={playerInk(legal)} /> </>}
    {city.name}: occupied by {who(city.owner)}, belongs to {who(legal)}
  </div>;
}

/** The wonder leads its tile: the painted vignette, the bonus in plain words, who holds it, the discovery reward. */
function WonderLead({ view, hex, t, watching }: { view: PlayerView; hex: Hex; watching: boolean; t: PlayerView['tiles'][number] }) {
  const wonder = t.wonder!;
  const info = WONDER_INFO[wonder];
  const holder = holdingCity(view, hex);
  const mine = holder ? cityWonders(view, holder).find((w) => w.wonder === wonder) : null;
  const owner = t.owner !== null ? view.players.find((p) => p.id === t.owner) : null;
  const offer = t.owner === null && !watching ? wonderOffer(view, hex) : null;
  const faction = watching ? undefined : view.players.find((p) => p.id === view.me)?.faction, useless = wonderUseless(wonder, faction);
  const place = placeName(view, hex);
  return (
    <div className="tilecard-wonder-lead" data-testid="natural-wonder">
      <div className="tilecard-lead">
        <img src={wonderArt(wonder, 'a')} width={56} height={56} alt="" />
        <div>
          <b className="tilecard-lead-name">{info.name}</b>
          <span className="tilecard-lead-kind wonder">Natural wonder{!t.visible && ' · last seen'}</span>
          {place && <span className="muted tilecard-lead-place">{place}</span>}
        </div>
      </div>
      <ul className="tilecard-benefits">
        <li data-testid="wonder-bonus">{wonderBonusParts(wonder).lead}<b>{wonderBonusParts(wonder).amount}</b><YieldIcon k={info.yield} />.</li>
        <li data-testid="wonder-owner" className={t.owner === null ? undefined : 'good'}>
          {t.owner === null ? watching ? 'Unclaimed.' : offer && !useless ? <>Grow a city's borders over this unclaimed tile: {offer.city.name} would get <b><Amounts text={wonderGainText(wonder, offer.gain)} /></b> from it each turn{wonderGainNote(offer.gain, faction) || '.'}</>
            : <>Unclaimed: grow a city's borders over it to own it.{useless && ` ${useless}.`}</>
            : holder ? <>{watching && owner ? `Held by ${empireOfPlayer(view, owner.id)} (${holder.name})` : `Held by your city ${holder.name}`}{useless ? `. ${useless}` : mine?.amount ? <>, where that bonus is <b>{mine.amount} {wonderYieldWord(wonder)}</b><YieldIcon k={info.yield} /> a turn</> : ''}.</>
            : <>Held by {owner ? empireIfMet(view, owner.id) : 'another empire'}.</>}
        </li>
        <li data-testid="wonder-discovery" className="muted">{wonderDiscoveryLine(wonder, !!t.wonder_found, isNoGoldPlayer(view), watching)}</li>
      </ul>
    </div>
  );
}

/** The card's lead picture: the painting (the same 56 px as a natural wonder's), else the engraved icon. */
function LeadArt({ url, icon }: { url: string | null; icon: string }) {
  return url ? <img src={url} width={56} height={56} alt="" draggable={false} /> : <Icon name={icon} size={46} />;
}
