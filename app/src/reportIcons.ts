// Icons for the turn report: one per category (the header medallion) and one per event (the line's
// own medallion), all from the existing sets. A line without a specific icon falls back to its
// category's, so every line has one.
import { buildingIconName, FACTION_GOAL, itemIcon, SWARM_GOAL, unitIconName } from './data';
import { eraNumeral } from './ui/eraResearch';
import type { Faction, Event } from './types';
import type { EventCategory } from './format';

export const CATEGORY_ICON: Record<EventCategory, string> = {
  losses: 'ui-alert', attack: 'ui-siege', diplomacy: 'treaty-offer', victory: 'vp', discoveries: 'ruin', combat: 'unit-spearman', cities: 'city',
  science: 'yield-science', economy: 'yield-gold', movement: 'mark-move', orders: 'mark-skip',
};

/** The icon for one event, or undefined to use its category's. `faction` names a player's faction; `mine` says whether a player is on the viewer's team (a sack you carried out wears the capture emblem, one you suffered the alert). */
export function eventIcon(e: Event, faction?: (player: number) => Faction | undefined, mine?: (player: number) => boolean): string | undefined {
  switch (e.type) {
    case 'CityCaptured': return 'emblem-captured';
    case 'CityRazed': return mine?.(e.by) ? 'emblem-captured' : 'ui-alert';
    case 'CityRazeTick': return 'goal-new-fire';
    case 'Battle': return e.ranged ? 'unit-archer' : 'unit-spearman';
    case 'UnitDestroyed': return unitIconName(e.unit_kind, faction?.(e.owner));
    case 'UnitPromoted': case 'UnitSpecialized': return unitIconName(e.unit_kind, faction?.(e.owner));
    case 'CityFounded': return 'emblem-founded';
    case 'FlowerWars':
    case 'CityGrew': return 'emblem-growth';
    case 'CityStarved': return 'yield-food';
    case 'ProductionCompleted': return itemIcon(e.item, faction?.(e.owner));
    case 'ItemBought': case 'TileBought': case 'TreatyPayment': return 'yield-gold';
    case 'TileBuyLost': return 'ui-alert';
    case 'CityLooted': case 'CityBombarded': return 'ui-alert';
    case 'TilePillaged': return mine?.(e.raider) ? (e.healed > 0 ? 'mark-heal' : e.food ? 'yield-food' : 'yield-gold') : 'ui-alert';
    case 'WonderRaceLost': return buildingIconName(e.building);
    case 'AircraftRebased': return unitIconName(e.kind, faction?.(e.owner));
    case 'UnitUpgraded': return unitIconName(e.to, faction?.(e.owner));
    case 'MegaprojectStarted': return 'emblem-greatwork';
    case 'TechResearched': return 'emblem-tech';
    case 'GreatWorkCompleted': case 'GreatWorkLost': return buildingIconName(e.building);
    // The era's numeral seal, as on the era banner and the takeover.
    case 'EraEntered': case 'AgeBegan': return `era-numeral:${eraNumeral(e.era - 1)}`;
    case 'EraObjectiveScored': return 'emblem-milestone';
    case 'MissionBegun': case 'MissionCompleted': return 'emblem-milestone';
    case 'MissionLost': return 'ui-trend-down';
    case 'TreatiseBegun': return 'yield-science';
    case 'TributeBegun': return 'yield-food';
    case 'LevyEnded': return 'emblem-milestone';
    case 'CapitalTaken': return 'vp';
    case 'GoldGiven': return 'yield-gold';
    case 'CapitalLost': return 'vp';
    case 'FactionGoalCompleted': return FACTION_GOAL[e.faction]?.icon ?? 'emblem-milestone';
    case 'FactionGoalLost': return e.faction === 'Byzantium' ? 'building-wallsofconstantinople' : e.faction === 'Mongols' ? 'building-yamrelaystation' : e.faction === 'Rome' ? 'goal-colonia' : e.faction === 'Egypt' ? 'goal-royal-tomb' : 'ui-trend-down';
    case 'SwarmUnleashed': return SWARM_GOAL.icon;
    case 'ScorchedEarth': return 'goal-new-fire';
    case 'SakokuClosed': case 'SakokuReopened': return 'ui-sakoku';
    case 'TombStarted': case 'TombPaused': case 'TombRaised': return 'goal-royal-tomb';
    case 'SignalBroadcast': return 'building-lyceum';
    case 'RoadsLaid': return 'building-yamrelaystation';
    case 'VeteranRetired': return 'building-agoge';
    case 'WildCalled': return 'ui-camp';
    case 'FreeTechsChosen': return 'emblem-tech';
    case 'RuinExplored': return 'emblem-ruin';
    case 'WonderDiscovered': return `wonder:${e.wonder}`;
    case 'BarbarianCampCleared': return 'emblem-camp';
    case 'ResourcesRevealed': case 'SupplyShortage': case 'ResourceLeaseExpiring': return `resource-${e.resource.toLowerCase()}`;
    case 'SteelShortage': return 'resource-steel';
    case 'MunitionsShortage': return 'resource-munitions';
    case 'MachinesShortage': return 'resource-machines';
    case 'CityBought': return 'emblem-captured';
    case 'CapitalFell': return 'emblem-captured';
    case 'WarDeclared': case 'WarJoined': case 'CallToArms': case 'CallAnswered': case 'CallLapsed': return 'unit-spearman';
    case 'PeaceEstablished': case 'TreatyActivated': return 'treaty-peace';
    case 'TreatyEnded': case 'TreatyBreached': case 'AllianceBetrayed': case 'Coalition': return 'ui-alert';
    case 'ProposalCreated': case 'ProposalAccepted': case 'ProposalRejected': case 'ProposalWithdrawn': case 'ProposalExpired': case 'ProposalInvalidated':
      return 'treaty-offer';
    case 'PlayerEliminated': return 'ui-cross';
    case 'GameWon': case 'GameDrawn': case 'VictoryHoldStarted': return 'emblem-milestone';
    case 'VictoryHoldBroken': return 'ui-alert';
    default: return undefined;
  }
}
