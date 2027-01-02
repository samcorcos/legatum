// TI4-style faction sheet content for the full-screen faction picker (ui/FactionPicker.tsx).
// Mechanics numbers here must match .claude/skills/legatum-rules/references/game-rules.md and the
// FACTION_INFO entries in data.ts; where the exact wording already exists there (motto, goal, the
// unique piece's stat line), this file points at it instead of retyping it, so a rule has one
// wording. Ratings and the lore paragraph are new presentation, not duplicates of anything.
import {
  FLOWER_WARS, AZTEC_NO_HORSES, BUILDING_STATS, INDIA_CAPITAL_RADIUS, INDIA_NETWORK_PERCENT_PER_CITY, INDIA_NETWORK_RADIUS, INDIA_YIELD_PERCENT_PER_HEX, MONGOLS_SILK_ROAD,
  GERMANY_PROJECT_GOLD_PERCENT, GERMANY_PROJECT_SCIENCE_PERCENT, PROJECT_GOLD_PERCENT, PROJECT_SCIENCE_PERCENT, EGYPT_NILE_BUILD_PERCENT,
  KESHIG_KIND, RULES, effectiveUnitCost, BYZANTIUM_BUY_CITY, BYZANTIUM_COLLAPSE, BYZANTIUM_COLLAPSE_DETAIL, byzantiumBuyCityDetail, SPECIAL_UNIT, TECH_NAME, UNIT_NAME, unitRequires, specialUnit, specialUnitEdge, specialUnitName, CONSCRIPT_EDGE, itemName, swissInterestRule, swissTollRule, SWISS_CHEAP_BUYS, SWISS_CAPTURE_RULE, SWISS_PASSES, unitStatsFor,
} from './data';
import { pieceAgainst } from './pieceCompare';
import type { BuildingKind, Faction, ProductionItem, TechId } from './types';

/** Tiles from the capital at which an Indian city's Food, Gold and Science reach zero. */
const indiaZeroAt = INDIA_CAPITAL_RADIUS + 100 / INDIA_YIELD_PERCENT_PER_HEX;
const keshig = unitStatsFor('Mongols', KESHIG_KIND);
/** The row for a faction's special unit: what it replaces and the edge that sets it apart (the Guide prints it; the sheet shows the unit's card instead). */
const specialRow = (faction: Faction, icon: string): FactionPair =>
  ({ strength: `${specialUnitName(faction)} replaces the ${UNIT_NAME[SPECIAL_UNIT[faction]]}: ${specialUnitEdge(faction)}.`, strengthIcon: icon, onCard: true });

interface FactionPair {
  /** The strength card (green): what the faction can do that others can't. */
  strength?: string;
  /** The cost-column rule (red). A drawback that only restates a strength is not a cost. */
  price?: string;
  /** The Guide's fuller wording of the strength or price, when the sheet's headline leaves out exceptions and numbers a player can look up (the board-game rule: the card says the rule, the Guide the fine print). */
  strengthDetail?: string;
  priceDetail?: string;
  /** Icon-set names for the medallions on this row (src/assets/icons). */
  strengthIcon?: string;
  priceIcon?: string;
  /** The row states a special unit or building that the faction sheet shows as a painted card; the Guide still prints it. */
  onCard?: true;
}

export interface FactionSheet {
  /** The pair lines already state the unique piece's numbers and what it is compared with, so the Guide's card does not say them again. */
  piecePairs?: boolean;
  /** Three-word identity shown on the gallery tile. */
  identity: string;
  /** An early design, tagged on the tile and sheet: not yet through a playtest, or with no faction goal yet (none now). */
  early?: true;
  /**
   * Its group in the picker, and who may play it as a human seat (`access.ts`): `starter` is a Standard empire, open
   * to everyone; `account` is an Advanced one, which changes a basic rule of the game and needs a free account.
   * AI seats may always use every faction. Required, so a new faction has to choose.
   */
  tier: 'starter' | 'account';
  /**
   * Marked Beta on the picker tile and sheet (none now). Random skips beta factions for every seat.
   * Manual picks follow `tier` for human seats. AI seats can always use them.
   */
  beta?: true;
  /** 2-3 sentence lore paragraph in the existing voice. */
  lore: string;
  /** 1-5 pips each. */
  ratings: { aggression: number; economy: number; complexity: number };
  /** 2-4 strength/price rows. */
  pairs: FactionPair[];
  /** The one weakness a rival can use that no price card already states. */
  lose?: string;
  /** What a rival does about it; the sheet leaves the line out for a faction that has none yet. */
  counteredBy?: string;
}

/** What Mass Conscription costs Russia's soldiers in strength. */
const russiaFights = (percent: number) => ({
  price: `Your land military units fight at −${percent}% combat strength.`,
  priceDetail: `All your land military units fight at −${percent}% combat strength, except Scouts and Aircraft.`,
});

/** A special unit or building shown as a painted card on the sheet. */
export interface SheetCard {
  item: ProductionItem;
  name: string;
  /** The standard item it replaces; null for one only this faction can build. */
  replaces: string | null;
  /** The technology it needs and any rule its numbers cannot show. */
  text: string;
}

/** The normal unique buildings only a faction can build, each with painted art (replacements in core `data::building_name_for` and Sparta's Agoge). 2 VP Goal buildings (`ImperialDiwan`, `YamRelayStation`, `RoyalTomb`) live in the Goal block rather than the piece-card row. */
const SPECIAL_BUILDINGS: Partial<Record<Faction, BuildingKind[]>> = {
  Switzerland: ['Walls'],
  India: ['Market'],
  Germany: ['Forge'],
  Egypt: ['Granary'],
  Rome: ['Walls'],
  Sparta: ['Agoge'],
  Athens: ['Library'],
  Russia: ['Mill'],
  Inca: ['Roadworks'],
  Mali: ['University'],
};

/** Rules a card must state because its numbers cannot: the Agoge's levels. */
const BUILDING_RULE: Partial<Record<BuildingKind, string>> = { Agoge: BUILDING_STATS.Agoge.summary };

const requiresText = (tech: TechId | null): string[] => tech ? [`Needs ${TECH_NAME[tech]}.`] : [];

const sheetCard = (faction: Faction, item: ProductionItem, text: string[]): SheetCard => {
  const against = pieceAgainst(faction, item);
  return { item, name: itemName(item, faction), replaces: against ? itemName(against) : null, text: text.join(' ') };
};

/** What the setup option "New rules for peoples" adds to a people's rows (core `RuleExperiments::peoples_test`, a test). */
const TEST_PAIRS: Partial<Record<Faction, (pairs: FactionPair[]) => FactionPair[]>> = {
  // Its first row is its special power, then what that costs, as on every sheet.
  Byzantium: ([buy, ...rest]) => [buy!, {
    strength: 'Your capital receives half the Production and half the surplus Food of every other city.',
    strengthDetail: 'Each turn, every other Byzantine city sends half its Production and half the Food left after its people eat to the capital. No road is needed. If roads join a city to the capital, the Food it sends gets the usual road bonus. A city that is occupied, resisting or being razed sends nothing. If you have no capital that can receive it, each city keeps what it makes.',
    strengthIcon: 'yield-production',
    price: 'Your other cities keep only half of their Production and surplus Food.',
    priceDetail: 'You can’t turn this off, and Byzantine cities don’t share Food with each other by road.',
    priceIcon: 'ui-trend-down',
  }, {
    strength: `Your capital works land up to ${RULES.territory.capitalReach} tiles away.`,
    strengthDetail: `Your capital works, buys and improves tiles up to ${RULES.territory.capitalReach} tiles away. Every other city reaches ${RULES.territory.workRadius} tiles. Two cities never work the same tile: it stays with the city that has it while that city can reach it. If the capital moves or is lost, the old one reaches ${RULES.territory.workRadius} tiles again at once.`,
    strengthIcon: 'city',
  }, ...rest],
  Celts: ([sack, , ...rest]) => [{
    strength: 'Hire soldiers with Gold at barbarian camps in or near your land.',
    strengthDetail: `A camp in your land, or within ${RULES.celtsHireRange} tiles of one of your cities, hires out one soldier a turn of any kind you know. You pay 1 Gold per Production, plus the usual materials. The soldier appears beside the camp after combat and can act next turn. If it can’t appear, you pay nothing. You start with one camp. Every ${RULES.campInterval} turns another appears in your land if a free tile is at least ${RULES.campDistance} tiles from every other camp and every rival city. With no camp and no such tile, your capital hires one soldier a turn instead.`,
    strengthIcon: 'unit-spearman',
    price: 'Your cities can’t train or buy soldiers.',
    priceDetail: 'Your cities can’t train or buy soldiers. They still build Scouts, Settlers and aircraft. Rivals can clear your camps.',
    priceIcon: 'city',
  }, {
    strength: "Barbarians don't attack the Celts.",
    price: 'A tile with a camp or a barbarian on it gives you nothing.',
    strengthIcon: 'ui-camp',
    priceIcon: 'ui-trend-down',
  }, sack!, ...rest],
  Russia: ([cost, fight, ...rest]) => [{
    ...cost!,
    priceDetail: `${cost!.priceDetail} Two Conscripts come together and take 2, so the city needs 3.`,
    strength: `Your land military units cost ${100 - RULES.russiaTestCostPercent}% less.`,
    strengthDetail: `Mass Conscription takes ${100 - RULES.russiaTestCostPercent}% off the Production and Gold cost of land military units (melee, ranged and mounted; Scouts and Aircraft are unaffected).`,
  }, { ...fight!, ...russiaFights(RULES.russiaTestPenaltyPercent) }, ...rest.slice(0, -1), {
    strength: `Conscript replaces the Musketman: ${CONSCRIPT_EDGE}.`, strengthIcon: 'unit-musketman', onCard: true,
  }],
};

/** A people's rows under the rules of this game or lobby. */
export const sheetPairs = (faction: Faction, rules?: { peoples_test?: boolean }): FactionPair[] => {
  const { pairs } = FACTION_SHEETS[faction];
  return rules?.peoples_test ? TEST_PAIRS[faction]?.(pairs) ?? pairs : pairs;
};

/** How to beat a people, under the rules of this game or lobby: Russia has no Cossacks to avoid with the new ones. */
export const counteredBy = (faction: Faction, rules?: { peoples_test?: boolean }): string | undefined =>
  rules?.peoples_test && faction === 'Russia'
    ? 'Strike frontier cities of population 1: they cannot conscript defenders. Pillage Farms and Zemstvos.'
    : FACTION_SHEETS[faction].counteredBy;

/** The cards under a faction's traits: its special unit first, then its special buildings (none for most). */
export function sheetCards(faction: Faction): SheetCard[] {
  const unit = specialUnit(faction);
  const cards = [sheetCard(faction, { kind: 'Unit', unit }, requiresText(unitRequires(unit, true)))];
  for (const building of SPECIAL_BUILDINGS[faction] ?? []) {
    const rule = BUILDING_RULE[building];
    cards.push(sheetCard(faction, { kind: 'Building', building }, [...requiresText(BUILDING_STATS[building].requires), ...(rule ? [`${rule}.`] : [])]));
  }
  return cards;
}

export const FACTION_SHEETS: Record<Faction, FactionSheet> = {
  Egypt: {
    tier: 'account',
    identity: 'The river builds everything',
    lore: 'The Nile flood fed the builders of Egypt. In play, each city chooses between building with its Food and growing with it.',
    ratings: { aggression: 2, economy: 5, complexity: 5 },
    pairs: [
      { strength: `Egyptian cities get +${RULES.egyptNileFoodPercent - 100}% Food, and surplus Food builds what the city is working on.`, strengthDetail: `Egyptian cities get +${RULES.egyptNileFoodPercent - 100}% Food. Food beyond what their people eat builds whatever the city is working on, units and Settlers included${EGYPT_NILE_BUILD_PERCENT === 100 ? '' : `: ${EGYPT_NILE_BUILD_PERCENT} progress for every 100 Food`}.`, price: 'You have no Production.', strengthIcon: 'yield-food', priceIcon: 'yield-production' },
      { price: 'A city that builds stops growing.', priceDetail: "A city that is building doesn't grow: switch it to Grow to grow it.", priceIcon: 'city' },
      { strength: 'Royal Granary replaces the Granary and gives +3 Food total.', strengthIcon: 'building-royalgranary', onCard: true },
      specialRow('Egypt', 'unit-chariot-archer'),
    ],
    counteredBy: 'Strike while it grows or builds the Royal Tomb, take its Food-rich sites, and fight its Chariot Archers in Forest or Hills.',
  },
  Rome: {
    tier: 'account',
    identity: 'Veterans found cities',
    lore: 'Roman veterans received land after military service. In play, each new city costs a seasoned soldier, leaving fewer defenders in the field.',
    ratings: { aggression: 5, economy: 2, complexity: 5 },
    pairs: [
      { strength: 'A melee veteran at full health can become a city.', strengthDetail: 'A full-health melee veteran (level 1 or higher) can found a city; the unit is consumed.', price: 'Rome cannot train or buy Settlers.', strengthIcon: 'faction-rome', priceIcon: 'unit-settler' },
      { strength: 'Clearing a barbarian camp can found a city there.', strengthDetail: 'Clearing a camp on a valid site founds a city instead of paying Gold.', price: 'Barbarians spawn more camps on Rome’s frontier and prefer raiding Roman cities.', priceDetail: `Two barbarian camps appear near Rome’s cities on turn ${RULES.firstCampTurn}. After that, whenever a new camp is due and none is near Rome’s cities, it appears there. Barbarian scouts look for Roman cities first.`, strengthIcon: 'ui-camp', priceIcon: 'ui-camp' },
      { strength: `Your units get +${RULES.romeBarbarianBonusPercent}% strength against barbarians.`, strengthIcon: 'title-strongest-army' },
      specialRow('Rome', 'unit-legionary'),
      { strength: 'Castrum replaces Walls. Upgrading a melee unit in its city restores 50 health.', strengthDetail: 'Castrum replaces Walls. Upgrading a melee unit in its city restores 50 health, up to full health, once per upgrade order.', strengthIcon: 'building-castrum', onCard: true },
    ],
    counteredBy: 'Wound a founder before the city appears, claim the site first, or attack the army left behind.',
  },
  Inca: {
    tier: 'account',
    identity: 'Moneyless labour economy',
    lore: 'Tawantinsuyu ran without coinage: subjects paid mit\'a labour tax, stone roads linked the Andes, and state granaries fed the empire.',
    ratings: { aggression: 3, economy: 5, complexity: 4 },
    pairs: [
      { strength: 'Unit upgrades are free, and your units and Alliances cost no Gold.', strengthDetail: `Mit'a: unit upgrades cost 0 Gold, and armies and Alliances pay no Gold upkeep.`, price: 'You have no Gold.', strengthIcon: 'yield-production', priceIcon: 'yield-gold' },
      { price: `Each military unit past two costs ${RULES.incaMitaArmyFoodUpkeep} Food a turn.`, priceDetail: `Each military unit past two costs ${RULES.incaMitaArmyFoodUpkeep} Food a turn, paid by your cities.`, priceIcon: 'yield-food' },
      { strength: `You start with a Warak'aq instead of a Spearman.`, strengthIcon: 'faction-inca' },
      { strength: 'Your units cross Hills and Forest for 1 move.', strengthDetail: `All Inca units spend 1 move to enter Hills or Forest (river crossings still add 1).`, strengthIcon: 'mark-move' },
      { strength: `Tambos replaces Roadworks (${RULES.tambosCost} Production, ${RULES.tambosRange}/${RULES.railwaysTambosRange} tile range, +1 Food, +${RULES.tambosHealBonus} health heal).`, strengthIcon: 'building-roadworks', onCard: true },
      specialRow('Inca', 'unit-archer'),
    ],
    counteredBy: 'Raid their cities: the Inca can’t buy defenders. Make them raise armies, or take their Food cities.',
  },
  Aztecs: {
    tier: 'starter',
    identity: 'War feeds cities',
    lore: 'From Tenochtitlan, a city of canals and causeways, the Mexica fought to take captives. At the New Fire ceremony, torches carried a renewed flame to the cities.',
    ratings: { aggression: 5, economy: 3, complexity: 2 },
    pairs: [{ strength: 'Flower Wars: when your melee units kill an enemy military unit, your nearest city gains +1 population.', strengthDetail: FLOWER_WARS, price: `You can't train horse-mounted units.`, priceDetail: AZTEC_NO_HORSES + '.', strengthIcon: 'milestone-twenty-population', priceIcon: 'unit-horseman' }, specialRow('Aztecs', 'unit-eaglewarrior')],
    lose: 'Ranged armies and Walls deny you the melee victories that grow your cities.',
    counteredBy: 'Use ranged attacks from behind Walls. Melee kills help Aztec cities grow.',
  },
  Switzerland: {
    tier: 'starter',
    identity: 'Alpine stewards of coin',
    lore: 'Swiss communities guarded Alpine passes and later developed strong traditions of banking and public finance. In play, that wealth buys buildings and units cheaply but is exposed when a city falls.',
    ratings: { aggression: 1, economy: 5, complexity: 1 },
    pairs: [
      { strength: swissTollRule(), price: 'Military unit upkeep is triple: 3 Gold a turn instead of 1.', strengthIcon: 'yield-gold', priceIcon: 'unit-spearman' },
      { strength: swissInterestRule(), strengthIcon: 'building-bank' },
      { strength: 'You buy buildings and units for less Gold.', strengthDetail: SWISS_CHEAP_BUYS, price: 'A rival that captures one of your cities takes part of your treasury.', priceDetail: SWISS_CAPTURE_RULE, strengthIcon: 'building-market', priceIcon: 'city' },
      { strength: SWISS_PASSES, strengthIcon: 'mark-move' },
      specialRow('Switzerland', 'unit-reislaufer'),
    ],
    counteredBy: 'Capture their cities to take a share of their treasury.',
  },
  India: {
    tier: 'starter',
    identity: 'The regional courts',
    lore: 'Akbar ruled a populous Mughal empire through provincial courts and a central treasury. Compact settlements grow quickly, but distant provinces resist the centre.',
    ratings: { aggression: 2, economy: 4, complexity: 4 },
    pairs: [
      { strength: `A city gains ${INDIA_NETWORK_PERCENT_PER_CITY}% Food and Production for every other Indian city within ${INDIA_NETWORK_RADIUS} tiles.`, price: `Corruption: cities lose ${INDIA_YIELD_PERCENT_PER_HEX}% of their Food, Production, Gold and Science for every tile beyond ${INDIA_CAPITAL_RADIUS} from your capital.`, priceDetail: `Corruption cuts all four yields by ${INDIA_YIELD_PERCENT_PER_HEX}% per tile beyond ${INDIA_CAPITAL_RADIUS} from the capital. Without a Revenue Office, Food, Gold and Science reach zero at ${indiaZeroAt} tiles. Production never falls below 3.`, strengthIcon: 'city', priceIcon: 'capital' },
      { strength: 'Your cities can be just 3 tiles apart.', strengthDetail: 'Cities can be founded 3 tiles apart, closer than anyone else.', strengthIcon: 'mark-found' },
      { strength: 'Each of your cities gets +1 Food.', strengthIcon: 'yield-food' },
      { strength: 'Revenue Office replaces the Market and halves the corruption rate in its city. Build one in every city to unlock the Imperial Diwan.', strengthDetail: 'Revenue Office replaces the Market and keeps +3 Gold. It halves the corruption rate in its city. The city panel shows what corruption takes, and the build list shows what the Office would win back.', strengthIcon: 'building-market-india', onCard: true },
      specialRow('India', 'unit-warelephant'),
    ],
    counteredBy: 'Capture the city with the Imperial Diwan to deny India the point for its mission.',
  },
  Byzantium: {
    tier: 'account',
    identity: 'Buys its empire',
    lore: 'The eastern Roman Empire held Constantinople for a thousand years. It took the Armenian kingdoms of Vaspurakan in 1021 and Ani in 1045 when their kings ceded them for estates and titles.',
    ratings: { aggression: 2, economy: 3, complexity: 4 },
    pairs: [
      { strength: BYZANTIUM_BUY_CITY, strengthDetail: byzantiumBuyCityDetail(), price: BYZANTIUM_COLLAPSE, priceDetail: BYZANTIUM_COLLAPSE_DETAIL, strengthIcon: 'yield-gold', priceIcon: 'capital' },
      specialRow('Byzantium', 'unit-tagmatic'),
    ],
    counteredBy: 'Defend the cities next to Byzantium to raise their price, or go to War: take the cities you want first, then Constantinople.',
  },
  Germany: {
    tier: 'starter',
    identity: 'Industry shapes the land',
    lore: 'Nineteenth-century German-speaking lands became centres of engineering, coal and steel. Their workshops and foundries draw workers from farms to drive industry.',
    ratings: { aggression: 2, economy: 5, complexity: 1 },
    piecePairs: true,
    pairs: [
      { strength: 'Ruhr Foundry: +6 Production (a Forge gives +3).', strengthIcon: 'building-foundry', onCard: true },
      { price: 'Each of your Production buildings eats 1 Food a turn.', priceDetail: 'Each Production building in a German city costs 1 Food. An upgraded building keeps the cost of the ones it replaced.', priceIcon: 'yield-food' },
      { strength: 'Your strategic deposits give twice as much.', strengthIcon: 'resource-iron' },
      { strength: `Your Gold and Science projects turn ${GERMANY_PROJECT_GOLD_PERCENT}% and ${GERMANY_PROJECT_SCIENCE_PERCENT}% of a city’s Production into Gold and Science.`, strengthDetail: `Your Gold and Science projects turn ${GERMANY_PROJECT_GOLD_PERCENT}% and ${GERMANY_PROJECT_SCIENCE_PERCENT}% of a city’s Production into Gold and Science. Other empires get ${PROJECT_GOLD_PERCENT}% and ${PROJECT_SCIENCE_PERCENT}%.`, strengthIcon: 'yield-gold' },
      specialRow('Germany', 'unit-panzer'),
    ],
    counteredBy: 'Attack early, before their Production builds up.',
  },
  Celts: {
    tier: 'account',
    identity: 'Communities of the land',
    lore: 'Celtic-speaking peoples formed many communities across Europe, not one state. In play, warbands raid and burn rather than hold what they take.',
    ratings: { aggression: 4, economy: 3, complexity: 5 },
    pairs: [
      { strength: `Burning a city pays you ${RULES.celtsSackGoldPerPopulation} Gold per population and raises a warband camp.`, strengthDetail: `A sack carries off ${RULES.celtsSackGoldPerPopulation} Gold per population and raises a warband camp near the ruins.`, price: 'Celts burn the cities they capture, except original capitals.', priceDetail: 'Celts burn the cities they capture, except original capitals, which they keep. A city you founded comes home intact when you retake it.', strengthIcon: 'yield-gold', priceIcon: 'city' },
      { strength: "Barbarians don't attack the Celts.", price: `Each barbarian camp within ${RULES.celtsWarbandFeedRadius} tiles of your cities costs ${RULES.celtsWarbandFeedGold} Gold a turn.`, strengthIcon: 'ui-camp', priceIcon: 'yield-gold' },
      specialRow('Celts', 'unit-gaesatae'),
    ],
    counteredBy: 'Garrison your cities and build Walls: a sacked city is gone, but a held one costs the Celts their army.',
  },
  Mongols: {
    tier: 'account',
    identity: 'Riders of the steppe',
    lore: 'Mongol horse archers shot at full gallop; the yam relay network linked an empire.',
    ratings: { aggression: 4, economy: 2, complexity: 3 },
    pairs: [
      { strength: 'Your military units, Scouts too, get +1 move.', price: 'Your units get no terrain defence.', strengthIcon: 'mark-move', priceIcon: 'fortify' },
      { price: 'You never build or upgrade Walls.', priceIcon: 'building-walls' },
      { strength: 'You start with a Horseman instead of a Spearman. Horse-mounted units cost 33% less Production and Gold.', strengthDetail: 'Your starting military unit is a Horseman instead of a Spearman. Horse-mounted units (Horseman through Cavalry) cost 33% less Production and Gold.', strengthIcon: 'unit-horseman' },
      { strength: `Chivalry unlocks the Keshig. It replaces the Knight and can shoot up to ${keshig.range} tiles with ${keshig.ranged} ranged strength.`, price: `A Keshig costs ${effectiveUnitCost('Mongols', KESHIG_KIND)} Production.`, strengthIcon: 'unit-keshig', priceIcon: 'yield-production', onCard: true },
      { strength: MONGOLS_SILK_ROAD, strengthDetail: `Silk Road: ${MONGOLS_SILK_ROAD} It pays from the turn after the road is laid, and war or raiders on the road don’t stop it. A city that is resisting, burning or occupied earns nothing and doesn’t count as the other city.`, strengthIcon: 'building-roadworks' },
    ],
    counteredBy: 'Attack their cities, which never have Walls. Hold behind Walls with Spearmen and Archers.',
  },
  Sparta: {
    tier: 'starter',
    identity: 'Raised for war',
    lore: 'Spartan citizens trained for war through the agoge and fought in disciplined hoplite formations, supported by coerced helot labour.',
    ratings: { aggression: 5, economy: 1, complexity: 3 },
    pairs: [
      { strength: 'Your military units start at level 1, level up faster and can reach level 6.', strengthDetail: `Your military units start at level 1, gain experience 50% faster and can reach level 6, Spartan Veteran. Each level adds ${RULES.promotion.strengthPercent}% to a unit’s strength.`, strengthIcon: 'unit-spartanhoplite' },
      { strength: 'Your melee units fight at full strength when wounded.', strengthDetail: 'Your melee units fight at full strength when wounded. Other wounded units lose 1 strength for every 10 health lost.', strengthIcon: 'unit-spearman' },
      { strength: 'Capturing a city fully heals your nearby melee units.', strengthDetail: 'Capturing a city fully heals your melee units within 2 tiles.', strengthIcon: 'mark-heal' },
      { price: 'Settlers and non-military buildings cost 50% more Production.', priceDetail: 'Settlers and non-military buildings cost 50% more Production. Walls, Walls upgrades and the Agoge cost the normal price.', priceIcon: 'unit-settler' },
    ],
    counteredBy: 'Hold behind Walls and protect your cities, so their wounded infantry cannot heal on capture.',
  },
  Athens: {
    tier: 'starter',
    identity: 'Learning in the agora',
    lore: 'Classical Athens was known for civic debate and learning. In play, Athenian scholarship brings quick discoveries at a cost to its treasury.',
    ratings: { aggression: 1, economy: 4, complexity: 1 },
    pairs: [
      { strength: 'Every ruin also gives you 20 Science.', price: 'Your Markets give +1 Gold a turn instead of +3.', priceDetail: `Your Markets give +1 Gold a turn instead of +3, at the normal ${BUILDING_STATS.Market.cost} Production.`, strengthIcon: 'ruin', priceIcon: 'building-market' },
      { strength: 'The Lyceum replaces the Library and gives +5 Science a turn.', strengthIcon: 'building-lyceum', onCard: true },
      { price: 'A rival that captures one of your cities gets a free technology from you.', priceDetail: 'A rival that captures one of your cities gets one free technology Athens knows that the captor lacks (once per city for each rival).', priceIcon: 'ui-trend-down' },
      specialRow('Athens', 'unit-peltast'),
    ],
    counteredBy: 'Capture an Athenian city for a free technology Athens knows.',
  },
  Russia: {
    tier: 'account',
    identity: 'Endless land, endless levies',
    lore: 'Across vast steppe and forest, Russia raised massive conscript armies from its populous heartland and burned the countryside before invaders.',
    ratings: { aggression: 4, economy: 3, complexity: 3 },
    pairs: [
      {
        strength: 'Your land military units cost half as much.',
        strengthDetail: 'Mass Conscription halves the Production and Gold cost of land military units (melee, ranged and mounted; Scouts and Aircraft are unaffected).',
        price: 'Each land military unit costs 1 population.',
        priceDetail: 'A city needs population 2 or more to train or buy a land military unit, which takes 1 population.',
        strengthIcon: 'unit-spearman',
        priceIcon: 'milestone-twenty-population',
      },
      {
        ...russiaFights(RULES.russiaConscriptPenaltyPercent),
        priceIcon: 'title-strongest-army',
      },
      {
        strength: 'Your capital starts at population 2.',
        strengthDetail: 'Your capital starts at population 2, so it can train a land military unit on turn 1. Cities you found later start at population 1.',
        strengthIcon: 'capital',
      },
      {
        strength: 'Zemstvo replaces the Mill and gives +4 Food and +1 Production.',
        strengthIcon: 'building-mill',
        onCard: true,
      },
      specialRow('Russia', 'unit-cavalry'),
    ],
    counteredBy: 'Strike frontier cities of population 1: they cannot conscript defenders. Pillage Farms and Zemstvos; avoid Cossacks near Russian borders.',
  },
  Mali: {
    tier: 'account',
    beta: true,
    identity: 'Gold buys every arm',
    lore: 'The Mali Empire grew rich on the goldfields of Bambuk and Buré, trading bullion across the Sahara for salt, copper, horses and fine goods. In play, your deposits pay Gold instead of strategic materials, so your war machine runs on the World Market and trade.',
    ratings: { aggression: 3, economy: 5, complexity: 4 },
    piecePairs: true,
    pairs: [
      {
        strength: 'Your strategic deposits pay Gold instead: 4 Gold per Iron, 6 per Niter or Coal, 8 per Oil, 10 per Silicon.',
        strengthDetail: 'Each unit dug from a working strategic deposit pays Gold at first market price (4 Gold per Iron, 6 per Niter or Coal, 8 per Oil, 10 per Silicon). Rates scale with Steam Power and Electricity. Shown outside city Gold, unaffected by city modifiers or war weariness. Blocked, pillaged and occupied deposits pay nothing.',
        price: 'Your strategic deposits yield no Iron, Niter, Coal, Oil or Silicon.',
        priceDetail: 'Strategic deposits in Malian land yield 0 materials while still running out as they are dug. Buy materials on the World Market (at the normal 115% price) or trade for them in direct deals.',
        strengthIcon: 'yield-gold',
        priceIcon: 'resource-iron',
      },
      {
        strength: `Sankore Madrasa replaces the University: +4 Science, plus +${RULES.sankoreSciencePerDeposit} Science per working strategic deposit on the city’s land (up to +${RULES.sankoreDepositScienceCap}).`,
        strengthIcon: 'building-university',
        onCard: true,
      },
      specialRow('Mali', 'unit-knight'),
    ],
    counteredBy: 'Raid or capture Mali’s deposits, and attack while its stockpiles are low: market orders arrive next turn, at most 50 of each material a turn.',
  },
};
