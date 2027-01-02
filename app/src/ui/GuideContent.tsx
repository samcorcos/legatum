import type { BuildingKind, Faction, ImprovementKind, Resource, SupplyKind, TechId, UnitKind } from '../types';
import { useMissionTree } from '../missions/catalog';
import { altKeyName } from '../platform/altKey';
import { previewEnabled } from '../platform/mapDisplay';
import { HistoryArticle, HistoryLink } from './WonderHistory';
import { cityHistory, namedPieces, peopleReading } from '../historyLookup';
import { worldWonderHistory } from '../wonderHistory';
import { BUILDING_HISTORY, buildingInGame, buildingsWithHistory } from '../buildingHistory';
import { RESOURCE_HISTORY, resourceInGame } from '../resourceHistory';
import { TECHNOLOGY_HISTORY, techInGame } from '../technologyHistory';
import { PEOPLE_HISTORY, peopleInGame } from '../peopleHistory';
import { UNIT_HISTORY, unitInGame } from '../unitHistory';
import { STRONG_ARMY_RATIO } from './RivalsTable';
import { COALITION_LEAD } from '../rivalWin';
import { treeTechs, specialUnit, factionUnique, ageName, uniquePieceBare, artilleryRule, siegeRule, interceptRule, siegeBonusOf, unitStatsFor, KESHIG_KIND, TANK_MOVES, EARLY_TANK_MOVES, AUTONOMOUS_ARMOUR_MOVES, swissInterestRule, swissTollRule, BUILDING_NAME, BUILDING_STATS, COAST_MOVES, UNIT_STATS, UNIT_NAME, itemKey, CLASS_BONUS_PERCENT, MOUNTED_CITY_PENALTY_PERCENT, ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT, FIRST_GROWTH, MOUNTED_MOVES, START_GOLD, IMPROVEMENT_INFO, FACTIONS, FACTION_INFO, RULES, techName, buildingStatsFor, CAPTURE_RESISTANCE_TURNS, SETTLER_COST_STEP, WORK_RADIUS, TILE_GOLD_BASE, TILE_GOLD_PER_TILE, tileRingPercent, TECH_DIFFUSION_EDUCATION, TECH_DIFFUSION_MAX, TECH_DIFFUSION_PER_EMPIRE, RECURSIVE_AI_PERCENT, GREAT_WORKS, buildingIconName, HOPLITE_PHALANX_STRENGTH, specialUnitName, specialUnitEdge, specialUnitGuideNote, MAX_WALL_UPGRADES, resourceRevealedBy, eraName, eraWords } from '../data';
import { FACTION_SHEETS, sheetPairs } from '../factionSheets';
import { OUTCOME_TURNS } from '../offerStatus';
import { comparedItems, comparisonSentence, pieceComparison } from '../pieceCompare';
import { buildingIndustryCosts, recipeMakes, recipeUses, unitIndustryCosts } from '../industry';
import { MARKET_NEWS_TURNS, MOST_A_TURN } from '../market';
import { MATERIALS, RESOURCE_INFO, RESOURCES, DEPOSIT_HOLDS, DEPOSIT_SITE_VALUE, LOW_DEPOSIT_TURNS, REPLENISH_AMOUNT, SUPPLY_PER_MINE, isStrategic, upgradeCosts } from '../resources';
import { SMALL_COST, costText } from '../stockpile';
import { FactionSeal } from '../brand/ornaments';
import { useGuideContext } from './guideContext';
import { SOUND_MANIFEST } from '../feel';
import { capturePagePosition, useGuide, type GuideSection } from './guideState';
import { TREATY_DEFINITION, TREATY_TERMS, allianceTerms } from '../treaties';
import { GIFT_ARRIVES } from '../deals';
import { BUY_CITY } from '../buyCity';
import { Amount, Amounts } from './Amounts';
import { HOLD_TURNS } from '../victoryHold';
import { FIGHT_RULE } from '../vp';
import { thousands } from '../score';
import { PROMOTION_XP } from '../promotion';
import { Icon, InfoMark, YieldIcon } from './bits';
import { WONDERS, WONDER_INFO, WONDER_PERCENT, wonderArt, wonderRewardText, wonderYieldWord } from '../wonders';
import { slugUrl, improvementArtSlug, buildingArtSlug } from '../unlockArt';
import { TILE_RELEASE_RULE } from './cityTerritoryText';
import { EARLY_WAR_ENEMY_RANGE, EARLY_WAR_OWN_RANGE, EARLY_WAR_TURNS } from './advisorTips';
import { Fragment, useState, type ReactNode } from 'react';
import { useCoarsePointer } from './useCoarsePointer';
import { CONSTANTINOPLE_WALLS_HP, CONSTANTINOPLE_WALLS_QUIET_TURNS, CONSTANTINOPLE_WALLS_RECOVERY_PERCENT, WALLS_BASE_HP, WALLS_HP_PER_LEVEL, WALLS_QUIET_TURNS, WALLS_REPAIR_PER_TURN } from '../combat';


/** Inline cross-link inside Guide prose, tables and lists. Uses `<a href="#">` so prose wraps naturally and exports as plain text for phone.json. */
function GuideLink({ section, heading, className, children }: {
  section: GuideSection;
  heading: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <a
      href="#"
      data-guide-link=""
      data-guide-section={section}
      data-guide-heading={heading}
      className={className ?? 'guide-ref-link'}
      onClick={(e) => {
        e.preventDefault();
        const page = e.currentTarget.closest('.guide-page');
        useGuide.getState().visit({ section, heading }, capturePagePosition(page));
      }}
    >
      {children}
    </a>
  );
}

function RefUnit({ unit, label }: { unit: UnitKind; label?: string }) {
  const text = label ?? UNIT_NAME[unit];
  const article = UNIT_HISTORY[unit];
  return article ? <GuideLink section="history" heading={article.title}>{text}</GuideLink> : <>{text}</>;
}

function RefSpecialUnit({ faction, label }: { faction: Faction; label?: string }) {
  const text = label ?? specialUnitName(faction);
  const unit = specialUnit(faction);
  const piece = namedPieces.find((p) => p.people === faction && p.item.kind === 'Unit' && p.item.unit === unit);
  return piece ? <GuideLink section="history" heading={piece.article.title}>{text}</GuideLink> : <>{text}</>;
}

function RefTech({ tech, industry, label }: { tech: TechId; industry: boolean; label?: string }) {
  const text = label ?? techName(tech, industry);
  const article = treeTechs(industry).includes(tech) ? TECHNOLOGY_HISTORY[tech] : undefined;
  return article ? <GuideLink section="history" heading={article.title}>{text}</GuideLink> : <>{text}</>;
}

function RefBuilding({ building, people, industry, label }: { building: BuildingKind; people?: Faction; industry: boolean; label?: string }) {
  const piece = people
    ? namedPieces.find((p) => p.people === people && p.item.kind === 'Building' && p.item.building === building)
    : undefined;
  const article = piece
    ? piece.article
    : (buildingsWithHistory(industry).includes(building) ? BUILDING_HISTORY[building] : undefined) ?? worldWonderHistory(building);
  const text = label ?? piece?.name ?? BUILDING_NAME[building];
  return article ? <GuideLink section="history" heading={article.title}>{text}</GuideLink> : <>{text}</>;
}

function RefResource({ kind, industry, label }: { kind: SupplyKind; industry: boolean; label?: string }) {
  const text = label ?? kind;
  const article = (industry || isStrategic(kind as Resource)) ? RESOURCE_HISTORY[kind] : undefined;
  return article ? <GuideLink section="history" heading={article.title}>{text}</GuideLink> : <>{text}</>;
}

function UnitList({ units }: { units: readonly UnitKind[] }) {
  return <>{units.map((u, i) => <Fragment key={u}>{i > 0 && ', '}<RefUnit unit={u} /></Fragment>)}</>;
}

/** A row of painted unlock miniatures with their names (only the ones painted so far). */
function GuideArtRow({ label, pieces }: { label: string; pieces: { slug: string; name: string; icon?: string }[] }) {
  const shown = pieces.map((p) => ({ ...p, url: slugUrl(p.slug, 128) }));
  if (!shown.length) return null;
  return <div className="guide-unlock-art" aria-label={label}>{shown.map((p) => <figure key={p.slug}>{p.url ? <img src={p.url} alt="" width={64} height={64} /> : p.icon ? <Icon name={p.icon} size={64} /> : null}<figcaption>{p.name}</figcaption></figure>)}</div>;
}
const IMPROVEMENT_PIECES = (['Farm', 'Pasture', 'Quarry', 'Mine', 'FishingBoats'] as ImprovementKind[]).flatMap((k) => [
  { slug: improvementArtSlug(k), name: IMPROVEMENT_INFO[k].name },
  { slug: improvementArtSlug(k, true), name: IMPROVEMENT_INFO[k].upgradedName },
]);
const GREAT_WORK_PIECES = GREAT_WORKS.map((b) => ({ slug: buildingArtSlug(b), name: RULES.buildingNames[b], icon: buildingIconName(b) }));


export { GUIDE_SECTIONS } from './guideState';

/** The era table: each era, its resource and what uses it (the era's new units and its key building). */
const ERA_USERS: [string, Resource | null, string][] = [
  ['Ancient', null, 'No resource requirements; Markets and Workshops need nothing'],
  ['Classical', 'Iron', 'Phalangites, Composite Archers, Cataphracts and Forges'],
  ['Medieval', 'Iron', 'Pikemen, Crossbowmen, Knights and Universities'],
  ['Renaissance', 'Niter', 'Musketmen, Arquebusiers, Cuirassiers and Banks'],
  ['Industrial', 'Coal', 'Riflemen, Field Cannons, Cavalry and Factories'],
  ['Machine Age', 'Oil', 'Trench Infantry, Howitzers, Early Tanks and Biplanes'],
  ['Electronic Age', 'Oil', 'Infantry, Artillery, Tanks, Fighters, Bombers and Research Labs'],
  ['Modern', 'Oil', 'Mechanised Infantry, Rocket Artillery, Main Battle Tanks, Jet Fighters and Jet Bombers'],
  ['Future', 'Silicon', 'Hunter-Killers, Combat Drones, Autonomous Armour and Stealth aircraft'],
];
/** What an Industry game changes in it, by era (core `industry.rs`, `resources::building_need_with_techs`). */
const INDUSTRY_ERA_USERS: Record<string, [Resource, string]> = {
  Classical: ['Iron', 'Forges, which turn Iron and Coal into Steel. Siege costs Steel. Phalangites, Composite Archers and Cataphracts cost no resource'],
  Medieval: ['Iron', 'Crossbowmen and Knights cost Steel. Pikemen cost no resource'],
  Renaissance: ['Niter', 'Musketmen and Arquebusiers cost Munitions, from a Munitions Works, which turns Niter and Iron into them. Cuirassiers cost Steel'],
  Industrial: ['Coal', 'Factories cost Coal and Steel, and turn them into Machines. Riflemen and Field Cannons cost Munitions. Cavalry cost Steel. Fertilizer Works cost Niter and Coal'],
  'Machine Age': ['Oil', 'Early Tanks and Biplanes cost Machines and Oil. Trench Infantry and Howitzers cost Munitions'],
  'Electronic Age': ['Oil', 'Tanks and Fighters cost Machines and Oil. Infantry and Artillery cost Munitions. Bombers cost all three'],
  Modern: ['Silicon', 'Chip Fabs cost Silicon and Machines, and turn them into Microchips. Mechanised Infantry and Main Battle Tanks cost Machines and Oil. Jets cost Microchips and Oil, and Rocket Artillery costs Microchips. Jet Bombers and Rocket Artillery also cost Munitions'],
  Future: ['Silicon', 'Combat Drones, Autonomous Armour and stealth aircraft cost Microchips. Stealth aircraft also cost Oil, and Stealth Bombers cost Munitions too. Hunter-Killers cost Machines and Oil'],
};

/** How missions play, in the victory rules. */
function MissionGuide() {
  // The Ages are the engine's; every people's tree has the same ones.
  const all = useMissionTree('Rome')?.missions ?? [];
  if (!all.length) return null;
  const first = ageName(all[0]!.age_name), last = ageName(all.at(-1)!.age_name), held = ageName(all.find((m) => m.held)!.age_name), before = ageName(all.at(-3)!.age_name);
  return <section data-testid="guide-missions">
    <h3>Missions · <Amount n={1} unit="VP" /> each</h3>
    <p>Each Age from the {first} to the {last} gives your people two missions, listed on the Missions page once the {first} begins.</p>
    <p><b>Opening.</b> An Age’s missions open when it begins if you finished either mission from the previous Age, or one Age later otherwise. The last two need a {before} mission first. You can still finish skipped missions and score both.</p>
    <p><b>Choosing a mission.</b> When a new pair opens, begin one in a city before ending your turn. If neither can begin, the choice waits. Undoing the order still requires a choice; you can stop it on a later turn without replacing it. After victory, missions are optional.</p>
    <p><b>Fighting.</b> At least seven missions in every tree require combat, except Byzantium (four, since it can buy three target cities). Some ask you to take a city, defeat rival units or win a payment in Peace. No empire wins without fighting.</p>
    <p><b>Mongol missions.</b> For Avenge the envoys, raze occupied rival cities until fire removes 8 population. Pausing keeps the count; Peace or losing an unfinished city clears it. The last loss counts before Peace. Capture and bombardment losses, original capitals and your team’s cities never count. Each destruction adds the usual conquest points.</p>
    <p>For Seize the craftsmen, pick a reachable rival city where you saw a Forge, Ruhr Foundry or Factory (scout if none are known). Only that city counts, even if its buildings change. Take it after the turn you begin, make Peace and bring a unit that held it to or next to your capital.</p>
    <p><b>Named cities.</b> A capture mission shows up to three target cities; taking any one after the turn you begin counts. Select a target to find it on the map. They are the nearest matching cities by army moves from any of your cities, or the nearest of any kind if none fit. You must have explored them and met their owners, and they are never a teammate’s or ally’s.</p>
    <p><b>Getting there.</b> A mission names only cities reachable over explored land, plus water once units can cross it. War opens the enemy’s land; other empires’ land counts only if you may cross it now. The card shows land or water and whose land it crosses, without promising a safe road.</p>
    <p><b>Fixed once begun.</b> Targets can change each turn until you begin, then stay fixed. Each wears the mission’s mark and warns its owner. A city drops off if destroyed, taken in a way that doesn’t count, or if its owner becomes your ally. If too few remain, the mission cancels and its progress is lost; you can start again with new targets. If a closed border cuts off your route, the mission continues and warns you once. One capture or purchase never counts for two missions. Your own army must take the city. Byzantium can also buy it, unless the mission asks you to give the city back.</p>
    <p><b>After the capture.</b> To <i>hold</i> a city, keep control of it for those turns in a row. To <i>keep</i> it, still own it after the War. To <i>give it back</i>, return it in a Peace. To bring a unit <i>home</i>, make Peace and march the unit that held it to your capital.</p>
    <p><b>A payment.</b> Payment missions name a rival and what it must pay: Gold at once, Gold a turn, either, or a resource you lack. These fix when you begin. Take one of that rival’s cities after that turn, then sign a Peace returning a taken city with the payment. Gold a turn scores when Peace is signed; a resource must be paid each turn and scores on the first delivery. Imposed Peace takes at most half a rival’s Gold, but can always ask for Gold a turn. If a Peace falls short, try again in another War. The mission cancels if the rival falls, becomes your ally, or loses the needed deposits. One Peace counts for one mission.</p>
    <p><b>Beginning.</b> Pick a mission and a fitting city of yours. Without a capital, your first capital counts while you hold it, else your largest city. Beginning is free, takes no unit and starts at once. You can run two missions at once in separate cities.</p>
    <p><b>What the city does.</b> The city builds the mission’s items first and keeps its old build next in the queue. A manual build finishes before the city resumes the mission; a manual project runs until you change it. Marching, fighting, treaties, Gold, world wonders and the Yam Relay Station, Imperial Diwan, Walls of Constantinople and Royal Tomb are up to you. You can start any of these on the turn you begin. Cancelling restores the build it replaced.</p>
    <p><b>Deeds.</b> Existing buildings, roads and improvements count, and units count at their level before you pick a perk. Growth, turns, saved Gold and new units count from the start turn. Only current-era or later units trained or bought in the city count, and they still count if they leave or eras advance. Growth, Gold and units stay counted once met. Gold from gifts, deals and prizes raises the target by the same amount. Gifts mean Gold sent outside a deal, minus any Gold that empire’s team gave yours.</p>
    <p><b>Moving and stopping.</b> You can move or stop a mission any time; counts reset, but built items stay. To refresh target cities, stop it and restart next turn. You can’t move a mission to a city that would pick different targets.</p>
    <p><b>Scoring.</b> A mission scores once all deeds finish, never on its start turn. Missions before the {held} are kept for good; from the {held} on, they score only while you hold the city. If you lose it, retake it or redo the mission elsewhere.</p>
    <p><b>Prizes.</b> War missions may award units; others give Gold or a building, once only. Gold and units stay if you lose the city, while a building goes with it. If the building already stands or no tile is free for units, you get their Production cost in Gold (Food for the Inca).</p>
    <p><b>World wonders.</b> Build a mission’s wonder from that city’s build list and choose its tile. You can’t build the same wonder twice while it stands; retake its city if lost. If the mission accepts any wonder, you may build another elsewhere. Rivals building one never stop you.</p>
    <p><b>Fine points.</b> Open Borders or an Alliance with 2 rival teams means all teams if fewer remain. A rival unit counts as destroyed only if your own units or city fought it that turn; barbarians never count. A journey unit must start and return to the mission’s city; if it dies, send another. Peace Gold counts when paid as the War ends.</p>
    <p>Everyone sees rivals’ active and scored missions via their portraits on the Missions page.</p>
  </section>;
}
/** A people's tree. */
function MissionPeople({ faction }: { faction: Faction }) {
  const tree = useMissionTree(faction);
  return tree && <p className="guide-goal">Missions: <b>{tree.title}</b>. {tree.ambition}</p>;
}

/** Show a real example from the same mission tree the player sees. */
export function PeopleReading({ people }: { people: Faction }) {
  const { ruleSwitches: rules } = useGuideContext();
  const tree = useMissionTree(people);
  const fights = tree?.missions.filter(m => m.fights) ?? [];
  // The Swiss campaign in Vaud connects military action with income.
  const example = (people === 'Switzerland' && fights.find(m => m.concession !== undefined)) || fights[0];
  return <HistoryArticle article={peopleReading(people)} icon={<FactionSeal faction={people} size={28} />}>
    <p><b>In the game.</b> {peopleInGame(people, rules)}</p>
    {tree && example && <details data-history-extra>
      <summary>Why fight? {fights.length} of {tree.missions.length} missions require combat</summary>
      <p><b>{example.name}.</b> {example.history}</p>
      <p>{example.why}</p>
    </details>}
  </HistoryArticle>;
}

export function GuideContent({ section }: { section: GuideSection }) {
  const { ruleSwitches, industry, faction, known, unlocks } = useGuideContext();
  const alliance = allianceTerms();
  // A touch screen reads Tap, and a key in brackets after an action is left out (it has no keyboard).
  const touch = useCoarsePointer();
  // A build may have no 3D map.
  const map3d = previewEnabled;
  const key = (k: string) => touch ? null : <> (<kbd>{k}</kbd>)</>;
  const tap = touch ? 'Tap' : 'Click';
  const tapLower = touch ? 'tap' : 'click';
  switch (section) {
    case 'start': return <>
      <p>Lead an empire, explore ruins, found cities and race for victory points (VP): reach your target, then hold it. Everyone’s plans happen together each turn.</p>
      <h3>Choose how you play</h3>
      <div className="guide-modes">
        <section><h4>Single Player</h4><p>You against AI empires, five by default on a Standard map; change seats and teams in setup.</p></section>
        <section><h4>Multiplayer · Host Game</h4><p>Your browser tab runs and lists the game, so play online only with people you know. Anyone on the same version can join. Keep that tab open; closing it ends the game for everyone. Share its listed name (such as Golden Harbour 42) or invite link. Set a private code to lock seats. Remove empties a seat and keeps it closed until you reopen it.</p></section>
        <section><h4>Multiplayer · Join Game</h4><p>Pick a hosted game with an open seat or open its invite link. If this computer remembers your seat, choose Rejoin even if the game is full, with no code needed. Locked games need the host’s private code for new seats. Pick your faction and press Ready. If a player disconnects, the turn can end without them: AI builds, researches, moves and defends until they rejoin (unless removed), without declaring War or handling treaties.</p></section>

      </div>
      <h3>Make the lobby yours</h3>
      <p>Set factions, teams, names, seats and empire count. Teammates share vision and victory and never fight each other. Other teams start at Peace, with closed borders. Open Diplomacy from the Victory race to negotiate or declare War.</p>
      <p><b>AI level.</b> Every level uses the same AI with no bonuses. On Normal, AI empires follow your rules. On Easy, AI cities make {RULES.aiHandicap.Normal.yields}% less Production, Gold and Science, and AI and barbarian units lose {RULES.aiHandicap.Normal.strength}% strength before bonuses. Very Easy cuts {RULES.aiHandicap.Easy.yields}% and {RULES.aiHandicap.Easy.strength}%. Mixed AI levels set barbarians to the hardest one.</p>
      <p>Pick a map size; Advanced settings hold the map seed. Every starting capital gets 8 Food and 8 Production from its centre and neighbouring tiles, so scout farther out for resources. Most games end around turns 140 to 220 when a team holds its VP target.</p>
      <p>At turn {RULES.defaultTurnLimit}, the most VP wins among teams that have fought a rival. After victory, choose One more turn (host only online) to keep playing; the win stays recorded across saves. New games always have barbarians, and the lobby shows each team’s VP target.</p>
      <div className="guide-note">In a waiting room, take an open seat (entering the private code if locked), pick your name and faction, and press Ready. Once everyone is ready, the host starts. If the game is already running, pick an open seat.</div>
      <p>Lockdown Mode on iPad and Mac blocks startup. Turning it off only for Legatum starts the game, but turns can take 30 seconds; turn it off for normal speed. Otherwise use a current Chrome, Safari, Edge or Firefox.</p>
    </>;
    case 'turns': return <>
      <p className="touch-only">Tap any number for its breakdown. Use the <InfoMark /> button beside an action to inspect it, and Close or tap outside to dismiss.</p>
      <ol className="guide-steps">
        <li><h3>Your capital is ready</h3><p>Every empire starts with its capital founded on its starting tile. Choose what it builds on turn 1. Your <RefUnit unit="Scout" /> explores and your <RefUnit unit="Spearman" /> (or <RefUnit unit="Horseman" /> for the Mongols, <RefSpecialUnit faction="Inca" label="Warak’aq" /> for the Inca) protects your start.</p></li>
        <li><h3>Give units destinations</h3>
          {touch
            ? <p>Select a unit, tap a destination for its path and battle forecast, then tap again or Confirm. Hold a tile for actions. Drag to pan, pinch to zoom, and double-tap a selected unit or tile to zoom. Long routes continue across turns.</p>
            : <p>Select a unit, then right-click a destination or drag from the unit to it. Long routes continue across turns. Hold Shift and right-click tiles to add stops: the unit follows that exact route and waits if blocked. A route ending in an attack takes no more stops; right-click without Shift to start a new route.</p>}
          <p>Fortify{key('F')} holds a military unit to heal and build defence; Sleep{key('F')} rests civilians, Scouts and units at sea. Both last until you give a new order or a new enemy military unit comes within movement range (details in <GuideLink section="combat" heading="Rest and make space">Rest and make space</GuideLink>). Heal{key('H')} rests a damaged unit until full health, then returns it to your orders. {touch ? 'Skip this turn skips just this turn' : 'Space skips just this turn'}. Auto-fire{touch ? null : <> (<kbd>V</kbd>, for volley)</>} keeps a ranged unit in your city firing at the best visible enemy each turn, marked by a crosshair. Auto-explore{key('E')} explores on its own for a Scout or land military unit, avoiding known armies and closed borders, resting when hurt, and stopping when nothing remains.</p>
          {touch
            ? <p>On turn 1, Next decision steps through your capital’s build, units and research. Later turns step through units, aircraft, mission choices, idle cities and research, nearest first from the west. When done, End turn finishes the turn. Build advances to the next decision; reopen a city from Cities, or use + Queue to stay open.</p>
            : <p>On turn 1, Return steps through your capital’s build, units and research. Later turns step through units, aircraft, mission choices, idle cities and research, nearest first from the west. When done, Return ends the turn. Build advances to the next decision; reopen a city from Cities, or Shift+click (+ Queue on touch) to stay open.</p>}</li>
        <li><h3>Choose production and research</h3><p>Select your capital to pick a unit or building, then open Research{key('T')} to pick a technology. Food grows cities; Production builds items. A <RefUnit unit="Settler" /> needs population 2. Every empire starts at Peace, so your units can’t attack another empire’s units or cities until one side declares War.</p></li>
        <li><h3>Ready your empire</h3><p>This Turn lists unfinished decisions. If it says “Choose a mission”, pick one before ending your turn or readying up. {touch ? 'Next steps through the list.' : 'Return steps through it; Shift+Return opens it if you end early.'} You can skip other decisions with End turn anyway. In multiplayer, Ready locks your plan, and the turn ends when every human is ready or the host’s timer expires, using your queued orders. Anyone can pause an online game from Menu to stop the timer and hold the turn until Resume; orders still work while paused.</p></li>
        <li><h3>Read what happened</h3><p>Order of events: ranged attacks, movement and melee, founding, city output, research and scoring. Check the turn report for battles, discoveries and failed orders.</p><p>Your team’s fights then replay one by one, losses first; {touch ? 'tap the map or Skip' : 'press Esc, click the map or Skip'} to finish at once. A Losses card lists destroyed units and lost cities, naming the culprit if met (else “an unknown empire”). {tap} a loss there or in the turn report to replay it.</p></li>
      </ol>
      <div className="guide-note">Visible opponents show their current positions, not their orders. A retreating unit can be hit as it leaves, but finishes moving if it survives; a melee attacker then takes its old tile. Armies can collide on an empty tile.</div>
      <h3>The Empire view</h3>
      <p>Five sections in the right-hand panel help run your empire. Before the Industrial Age you see two at a time (Cities with Army, or Diplomacy with Trade); from the Industrial Age, all five open.</p>
      <ul>
        <li><b>Overview</b>: the Victory race, what needs you this turn, missions, Gold and materials.{map3d && ' In the Empire view it replaces This Turn.'}</li>
        <li><b>Cities</b>: every city, those needing a choice first.</li>
        <li><b>Army</b>: units by type. Upgrade a whole type at once, or give its waiting units one order.</li>
        <li><b>Trade</b>: the world market and each empire’s prices.</li>
        <li><b>Diplomacy</b>: every empire you have met.</li>
      </ul>
      <p>{tap} Cities{key('C')} in the top bar for Cities, or a rival in the leader ribbon for Diplomacy and Trade. For one material, {tapLower} it in the top bar, then Buy or Sell: Trade opens beside the map without zooming out. Section counts show what needs you. {touch ? 'Tap ×' : <>Press <kbd>Esc</kbd> or click ×</>} to close a side panel.</p>
      {map3d && <p>On the 3D map, the Industrial Age unlocks the Empire view: a flat map of explored land beside the five sections. Zoom all the way out, {tapLower} Empire{key('M')}, or open Cities, Army or Diplomacy to enter it. Zoom in, {tapLower} Tactical, or {touch ? 'double-tap' : 'double-click'} a tile to return. The 2D map opens the panel beside the map instead.</p>}
      <h3>Diplomacy: Peace, Alliance or War</h3>
      <ol className="guide-ladder" aria-label="Relations between teams">
        {(['Peace', 'Alliance', 'War'] as const).map((kind) => <li key={kind}><b>{kind}</b> {TREATY_DEFINITION[kind]}</li>)}
      </ol>
      <p>At Peace you need an Alliance or Open Borders to cross another empire’s land. If borders close or grow over your unit, it must move closer to an exit each turn (select it to see its default exit route). Blocked units wait and can’t attack, heal or fortify there.</p>
      <p><b>Deals.</b> Peace, Alliance, Open Borders and <b>Trade</b> deals can include Gold now, <b>Gold a turn for 30 turns</b>, <b>Food a turn for 30 turns</b>, and <b>{industry ? 'resources and goods' : 'strategic resources'}</b>. When cities are occupied in War, Peace decides who keeps them and can include payments for returned cities. You can sell surplus Food from connected cities (never reselling imports), though smaller harvests can cut deliveries while payments continue. You can sell Iron, Niter, Coal, Oil or Silicon once both sides reveal it{industry ? ', and Steel, Munitions, Machines or Microchips once both know its technology' : ''}. Both Trade and the deal table compare world market prices. You can’t sell materials reserved by builds or other open offers. Gold now and resources move once when signed; Gold a turn can’t exceed your income. Deals end on War or elimination, and declaring War while owing Gold a turn is a betrayal. Unmet terms at signing cancel the deal.</p>
      <p>Trade needs a road between the empires and never changes diplomatic relations. Treaties without payments or goods need no road, and Gold paid up front for Peace needs no road. If the last route closes, Food and Gold a turn pause and warn you while the 30 turns keep counting; reopen a route to resume.</p>
      <p><b>Make a deal</b> opens the deal table. Pick a treaty or none for Trade, {tapLower} items under each side to add them, and × to remove. Incoming offers show only their terms; <b>Change terms</b> sends a counter-offer. The table shows at once if an AI would accept now, and <b>What would it take?</b> fills its lowest price. An AI answers within 3 turns based on what it holds then, so spending or battles can change its answer. Diplomacy lists the empires you have met, and says what each would agree to now. {tap} an empire and a price to open that deal.</p>
      <p>To buy or sell goods, open Trade and choose a material or Food. Pick Buy or Sell and an amount (Food is per turn for 30 turns; others arrive once). Offers beating the world market come first. Compare Gold now with Gold a turn, then {tapLower} <b>Offer</b> or <b>Change terms</b>.</p>
      <p>You can gift Gold to any met empire not at War from its Diplomacy page if both use Gold (the Inca don’t). {GIFT_ARRIVES}</p>
      <p><b>Answer each call to arms separately.</b> You can answer several calls from one ally in a turn. A call lapses if you leave the Alliance or are already at War with the target; accepting several against one empire joins via the first.</p>
      <p>For other diplomacy, queue one order per empire each turn; a new order replaces the previous one. While your offer awaits an answer, you can’t send another. Sending a new offer to an empire with an open offer to you replaces theirs. Rejected or unanswered offers stay visible for {OUTCOME_TURNS} turns. Unmet empires stay hidden.</p>
      <p><b>Open Borders</b> let both sides cross each other’s land at Peace without sharing sight. Either side can close them free, and War or an Alliance ends them. Units left inside must walk out, and Army’s rest-type button skips them.</p>
      <p>Declaring War while at Peace is a surprise war. It starts at once. Your units can attack this turn if they can reach the target. Until turn end, <b>Cancel War</b> in This Turn (or on the coalition card) reverses it and any moves needing it. Peace after War starts a {TREATY_TERMS.guaranteeTurns}-turn truce blocking War and calls to arms between the two teams. Permanent teammates share vision and victory, and can gift Gold from Your team in Diplomacy (arrives next turn, capped at your turn-start Gold). Alliances never combine VP.</p>
      <p><b>Units inside.</b> You can’t declare War, join a War or coalition, or sign a War-triggering Alliance while you or a teammate have units in the target’s or its defending ally’s land. This includes a guard in a city freed for an ally. Move or disband them first. Units caught by border expansion walking out don’t block War.</p>
      <p>Games start with lobby teams and no Alliances. Older saves with allied AI pairs treat them as ordinary Alliances.</p>
      <p>An Alliance gives shared sight, open borders and transit through allied cities and same-class units (no ending on their tiles). Each empire pays {alliance.upkeep} Gold a turn for each city of the smallest empire in the Alliance, and never less than {alliance.upkeep} Gold in all. For 8 and 4 cities, both pay {4 * alliance.upkeep}; occupied cities don’t count. The Inca pay nothing, but their cities still count toward the other side’s price. Gold breakdowns list this as Treaty upkeep, waived while either ally fights an empire within 2 VP of or holding its victory target.</p>
      <p>To offer an Alliance, you must have met the empire: you saw its units, cities or borders, or Printing Press reached its land. Peace and War need no contact.</p>
      <p>For its first {alliance.protectedTurns} turns an Alliance is protected: leaving inside that window costs {alliance.breachCost} Gold and is a betrayal (the Inca can’t leave early). Leaving later is free and takes effect next turn. For 10 turns after leaving, starting or choosing to join a war against your ex-ally is a betrayal. Calls to arms, a new Alliance and coalition Wars count. Automatic defence of an existing ally is exempt, and they may attack you freely. Declaring War on an ally is always a betrayal. It takes effect next turn and ends the Alliance. A betrayed team won’t ally with the betrayer for {alliance.betrayalTurns} turns, recorded in Diplomacy. While the record lasts, other AI empires ask more for an Alliance and won’t lend the betrayer Gold. They ignore it if they haven’t met the betrayed empire, are at War with it, or it is close to winning or the coalition’s target. They also overlook it when the betrayer is helping to stop a leader.</p>
      <p><b>Allies defend each other, and join wars by choice.</b> If someone declares War on your ally, you join that turn. If your ally declares War, you get a call to arms: join, or decline with no penalty and keep the Alliance. Unanswered calls lapse after two turns as a decline. You can’t sign an Alliance that forces war on another ally or breaks a truce. When signing while either side is at War, the offer lists wars you defend at once and separate calls for wars your partner started.</p>
      <p>A Peace offer is between two teams and ends only their war; wars with allies and both Alliances continue. Making Peace on your own is not a betrayal. Incoming Peace offers open full-screen talks once (Decide later keeps them in Diplomacy under Answer). War declarations also open full-screen, listing who joins or gets called.</p>
      {touch
        ? <p>With a human teammate, tap Ping at the foot of the right panel (or hold a tile for Ping this tile) to mark a tile until turn end. Each ping replaces the last, gives your teammate a jump button, and isn’t saved.</p>
        : <p>With a human teammate, press Ping at the foot of the right panel and click a tile to mark it until turn end. Each ping replaces the last, gives your teammate a jump button, and isn’t saved.</p>}
      <p>Every diplomatic action previews its Gold cost, upkeep, timing and betrayal status before you commit. Open Relations in Diplomacy to see all Wars and Alliances among met empires.</p>
      <h3>Coming from other 4X games</h3>
      <p>No Builders or districts: cities work tiles automatically and build both buildings and improvements. Borders grow with population, tile buying and conquest. Diplomacy is Peace, Alliance or War, with calls to arms. No navy yet, no religion, culture, loyalty, happiness, housing, spies, Great People or city-states. Everyone watches the same VP race.</p>
      <h3>Barbarians</h3>
      <p>From turn {RULES.firstCampTurn}, a camp appears in fog every {RULES.campInterval} turns, at least {RULES.campDistance} tiles from cities and camps and {RULES.campUnitDistance} from empire units, if space exists. Each has a permanent guard and a scout. Barbarians are always hostile without declaring War.</p>
      <p>Camps upgrade units up to Modern era once half the surviving empires know each unit’s technology. Once half know {industry ? 'Indirect Fire' : 'Steel'}, their Howitzers and later guns fire over hills, forests and mountains at units they can see, like yours.</p>
      <ul>
        <li><b>Stop raids:</b> kill scouts before they return home, or the camp sends three raiders at any city they saw.</li>
        <li><b>Raiders want Gold:</b> they capture Settlers, kill exposed units and pillage improvements, carrying Gold home. Surviving a kill earns {RULES.barbarians.killGoldPercent}% of the unit’s Production cost (not taken from you).</li>
        <li><b>Raiders weigh danger:</b> they pick targets worth the risk, teaming up against stronger defenders.</li>
        <li><b>Raiders attack unwalled cities</b> when enough gather to break in. They burn ordinary cities, or loot capitals and original capitals for up to <Amount n={RULES.barbarians.lootGoldPerPop} unit="Gold" /> per population and 1 population, then leave them alone for {RULES.barbarians.lootRespite} turns. Standing Walls keep them pillaging outside.</li>
        <li><b>Camps spend Gold on raiders,</b> up to {RULES.barbarians.armyCap} at once.</li>
        <li><b>Wounded barbarians retreat</b> below {RULES.barbarians.restedHp} health unless an easy prize is close, healing beside camps or by pillaging Farms or Pastures. With no camps left, they fight to the death.</li>
        <li><b>Clear a camp:</b> beat the guard, then move a military unit in for <Amount n={RULES.campClearGold} unit="Gold" /> (Inca: <Amount n={RULES.campClearGold} unit="Food" /> in the nearest city) and free Settlers. As Rome, any military unit except a Scout founds a city there instead, if the site is legal. If a Scout and another of your military units arrive together, the Scout waits. Ranged units can enter too. A Ranged Attack or air strike destroys an empty camp for no reward. So do borders that grow over any camp.</li>
        <li><b>The Celts</b> are never attacked or raided by barbarians (see <GuideLink section="combat" heading="The Celts">The Celts</GuideLink>).</li>
      </ul>
      {!ruleSwitches?.peoples_test && <p>In older saves with barbarians off, Raise the Warbands still raises camps, borders never disperse them, and Celts get no Gold for clearing them.</p>}
    </>;
    case 'cities': return <>
      <h3>Raze a captured city</h3>
      <p>From the turn after capture, turn Raze on in any held city you didn’t found, except original capitals. Occupied cities need your army inside. Razing pauses growth, removes 1 population each turn after combat, and pays 10 Gold per population (Inca: 10 Food in their nearest unoccupied, unrazed city). At 0 population the city is destroyed along with any world wonder, Imperial Diwan or Yam Relay Station, releasing its tiles and losing any mission VP requiring it. Turning Raze off stops further loss. Retaking, freeing or buying the city stops Raze with no loss or reward that turn; Peace stops it after that turn’s loss and reward. Visible cities show a razing countdown. The Celts burn non-original, non-founded cities automatically on capture for a larger sack.</p>
      <h3>Growth and production</h3>
      <p><b>Sharing Food.</b> Road-linked cities automatically share half the Food left after feeding their people. Shared Food gets a 10% bonus. Railways raises it to 20% and Refrigeration to 30%. Hungriest cities eat first, and connected cities split the rest equally for growth. Each city keeps its own reserves, and Food breakdowns list road transfers. A city growing on imports may starve if its road is cut.</p>
      <p>Egypt uses its own Food to build before sharing; imported Food cannot build, and sharing stops during the Royal Tomb.</p>
      <p>Population is territory. A city works every owned tile within {WORK_RADIUS} tiles automatically, and each population above 1 claims one more tile. Military units (not Scouts) and world wonders steer claims toward Production. A Settler in a city below population 2 favours Food, and everything else favours a balance. Egyptian cities always favour Food. Each population eats 2 Food a turn, surplus Food grows the city, and starvation stops at 1 population.</p>
      <p>In the city panel, Food, Production, Gold and Science per turn are always shown under population and strength; select any yield for its breakdown. Compare cities (C) opens the table of your cities. The Growth bar shows stored Food, turns to growth (or starvation in red), unlocks and the next claimed tile. “Next tile” under the bar gives that tile’s yield, or “blocks rivals” beyond {WORK_RADIUS} tiles.</p>
      <p>Walls cost 100 Production (Switzerland’s Alpine Redoubt costs 120) and cannot be bought. Upgrade Walls can be built or bought with Gold. City banners show Food, Production, Walls level (II–IX) and {MAX_WALL_UPGRADES} Upgrade Walls squares. Growth that unlocks something shows a card, and claimed or released tiles show on the map.</p>
      <p>A city’s centre and worked tiles always give at least 3 Production before buildings and faction penalties. Workshops add {BUILDING_STATS.Workshop.yields.production}, Forges {BUILDING_STATS.Forge.yields.production}, Factories {BUILDING_STATS.Factory.yields.production}, and Germany’s Ruhr Foundry replaces the Forge with +{buildingStatsFor('Germany', 'Forge').yields.production} Production.</p>
      <p>Build-list yields show each item’s per-turn gain (nearest tile if several fit), counting faction rules, technologies and natural wonders, before Food sharing, projects or Science conversion. Wonders, locked upgrades, occupied cities and cities during the Royal Tomb show standard yields.</p>
      <h3>Map key</h3>
      <dl className="guide-definitions guide-map-key" aria-label="Map key">
        <div><dt><span className="guide-map-mark claimed-only" aria-hidden="true" /> Blue stripes</dt><dd>Yours, beyond any city’s {WORK_RADIUS}-tile working range: blocks rivals, yields nothing ({touch ? 'tap' : 'hover'} for owner).</dd></div>
        <div><dt><span className="guide-map-mark dashed-border" aria-hidden="true" /> Dashed borders</dt><dd>Grey dashes and “?” mark unmet empires; a dashed outline marks the selected city’s land.</dd></div>
        <div><dt><span className="guide-map-mark siege-ring" aria-hidden="true" /> Red ring</dt><dd>This city is under attack. Its alarm in This Turn says how long it holds. If enemy units nearby would take it sooner, the alarm also says how soon. Those that can reach the city and attack next turn count from next turn. The rest count from the turn after.</dd></div><div><dt><span className="guide-map-mark approach-ring" aria-hidden="true" /> Amber ring</dt><dd>Minimap warning: two or more enemy military units (not Scouts) are within 3 tiles.</dd></div>
        <div><dt><span className="guide-map-mark landmark-tile" aria-hidden="true">◆</span> Landmark</dt><dd>A world wonder built near a city, or a natural wonder on its tile.</dd></div>
      </dl>
      <p>Instead of building, a city can run a project indefinitely: Gold ({RULES.projectGoldPercent}% of Production, Germany {RULES.germanyProjectGoldPercent}%), Science ({RULES.projectSciencePercent}%, Germany {RULES.germanyProjectSciencePercent}%) or Food ({RULES.projectFoodPercent}%). Mission projects stop on their own.</p>
      <p>Egypt uses Grow instead of a Food project: alone it keeps growing, or stops after +1 population if another build is queued. Its Gold and Science projects convert Food-made build progress. Surplus Food goes into builds; a building city stores no new Food, though stored Food can still grow it.</p>
      <p>Cities keep progress per item. Upgrading an active unit build (such as Tank to Main Battle Tank) carries progress into the new unit. Other switches keep the old item’s progress in that city. Unspent and overflow Production joins the next build. Cards show kept progress (such as 38/75 kept). Completed buildings, finished wonders and city capture clear kept progress.</p>
      <p>Card turns assume starting now. {touch ? '+ Queue adds to the end of the queue' : 'Shift+click Build adds to the end of the queue (+ Queue on touch)'}, up to 50 items. Queue all queues every matching free tile (nearest first) or Walls and all upgrades, up to the 50-item cap. Greyed-out researched items can’t be built, queued or bought yet; {touch ? 'tapping' : 'clicking'} shows why.</p>
      <p>Upgrading buildings (such as Bank over Market) keeps the older building’s yields and faction bonuses and adds the new ones.</p>
      <p>Settlers start at {UNIT_STATS.Settler.cost} Production plus {SETTLER_COST_STEP} per additional city or Settler you have (Sparta pays 50% more on every Settler). They require population 2 to choose, queue, continue or buy, and spend 1 population on completion; dropping below 2 pauses and keeps progress. Growing from 1 to 2 costs {FIRST_GROWTH} Food. Enemy military units can capture unescorted Settlers. New cities must be at least four tiles from every existing city, allies’ cities included. India can found them three tiles apart.</p>
      <p>Buying a unit or building costs twice its Production in Gold (Switzerland: 175%; Banking: 10% off), scaled by faction cost modifiers. Purchases complete after Ready without spending stored Production or replacing other builds. Bought units keep build progress; bought buildings move their progress to the current or next build. One purchase per city per turn. Units need population and room to appear and act next turn. A melee unit bought in a garrisoned city still supports it this turn (see <GuideLink section="combat" heading="Supporting a city">Supporting a city</GuideLink>).</p>
      {ruleSwitches?.no_purchase_under_threat && <p><b>No buying under threat (rule experiment).</b> A city can’t buy military units while an at-War enemy stands within 2 tiles, though buildings and Production builds still work.</p>}
      <p>Your first two military units cost no upkeep. Each extra one costs 1 Gold a turn (3 for Switzerland). Scouts and Settlers cost no upkeep and never use a free unit. Every empire starts with {START_GOLD} Gold. Switzerland’s income: {swissTollRule()} {swissInterestRule()} Capturing a Swiss city steals its population’s share of their treasury (doubled for a capital, capped at the treasury). The Inca receive Food in their nearest unoccupied city.</p>
      <p data-testid="guide-disband"><b>Disbanding.</b> A map unit leaves after this turn’s fighting, defending itself until then, and frees no purchase slot this turn. An aircraft leaves its city at once.</p>
      <p><b>Bankruptcy.</b> If a turn would drop your treasury below 0 Gold, it stops at 0 and your most expensive military unit disbands (Scouts and aircraft are safe).</p>
      <h3>Borders</h3>
      <p>Population is territory. A new city owns and works its centre and neighbouring tiles. Each growth claims one unowned tile next to its border, filling each ring before the next and favouring the city’s focus, natural wonders and known strategic deposits. A city only works tiles within {WORK_RADIUS} tiles. At turn end, out-of-reach tiles go to your nearest city that can work them, or stay yours unworked to block rivals.</p>
      <p>Select a city, choose Buy a tile, then {tapLower} a highlighted tile on the map for its Gold price. Cities can buy any explored unowned tile next to their border within {WORK_RADIUS} tiles, in any order; farther tiles come only from growth.</p>
      <p>A tile costs {TILE_GOLD_BASE} Gold, plus {TILE_GOLD_PER_TILE} Gold for each tile the city has gained (by growth or purchase). Tiles in the second ring cost {tileRingPercent(2)}% of that, and tiles in the third ring {tileRingPercent(3)}%. Buying a tile is the city’s one purchase for the turn, shared with buying units and buildings. Bought tiles are never released on population loss, and growth still claims tiles.</p>
      <p>If two empires buy the same tile on one turn, closer city wins, then larger, then older, then higher price, then random draw; the loser keeps its Gold.</p>
      <p>{TILE_RELEASE_RULE} Boxed-in cities catch up when land opens. Resisting cities don’t claim.</p>
      <h3>Buying a city (Byzantium)</h3>
      <p>Byzantium can buy a bordering rival city with Gold while at Peace or in an Alliance (select it and {tapLower} Buy), up to one per turn. Capitals, original capitals and resisting cities aren’t for sale.</p>
      <p>Price: {BUY_CITY.base} Gold plus {BUY_CITY.perPopulation} per population, {BUY_CITY.buildingPercent}% of building Gold prices, +{BUY_CITY.wallsPercent}% per Walls level, and +{BUY_CITY.guardPercent}% per owner-team military unit in or next to it. VP-holding cities cost double, and each city already bought raises future prices by {BUY_CITY.priorPurchasePercent}%. {tap} the price for its breakdown.</p>
      <p>At turn end, the seller gets the Gold and the city joins Byzantium with its population, buildings, progress and land, no resistance and no VP. Its build list keeps only what Byzantium can build. Other empires’ units inside it move to a free city or tile, and are lost only if there is nowhere to go. A same-turn War cancels the sale.</p>
      <p><b>The fall of Constantinople.</b> If a rival still holds Byzantium’s capital after all movement, Byzantium falls that turn. A Byzantine or teammate unit arriving after the rival, or the rival garrison dying unreplaced, saves the capital (allies can’t enter your city). Armies keep the Byzantine cities they hold; all other Byzantine cities become barbarian camps raiding the captor’s nearest city (foreign units move out first). Take other cities first if you want them.</p>
      <p><b>Camps of the fallen cities.</b> Each camp raids the captor for up to {RULES.barbarians.scatterRaidTurns} turns, sending up to three raiders (including the former garrison). It also has enough Gold to hire one raider per former population, up to {RULES.barbarians.armyCap} at once. The raid ends early if all raiders die and Gold runs out, or shifts if the target city falls. Afterwards it becomes an ordinary camp keeping leftover Gold; clearing it pays the usual reward and wipes its Gold.</p>
      <p><b>The anger it causes.</b> Kept Byzantine cities (including the capital) count as Peace conquests toward coalition anger, previewed in the attack forecast. Each empire pays for cities it keeps; nobody pays for barbarian camps.</p>
      <p>Exceptions: a rival’s original capital returns to its founder (or the captor if gone), and occupied cities return to their owners. Barbarians don’t raid the Celts. With barbarians off, cities vanish without camps. If a captor also falls that turn, its captor takes both (or returns the first capital if allied or teamed with it). Circular capital captures return every capital so none falls.</p>
      <h3>Resources: strategic resources begin with Iron</h3>
      <div className="guide-resource-art" aria-label="The ten resource deposits">{RESOURCES.map((resource) => {
        const article = isStrategic(resource) ? RESOURCE_HISTORY[resource] : undefined;
        return article ? (
          <GuideLink key={resource} section="history" heading={article.title} className="guide-resource-chip">
            <Icon name={`resource-${resource.toLowerCase()}`} size={28} label={resource} />
            {resource}
            <small>Strategic</small>
          </GuideLink>
        ) : (
          <span key={resource}><Icon name={`resource-${resource.toLowerCase()}`} size={28} label={resource} />{resource}</span>
        );
      })}</div>
      <p>Tile medallions mark resources, which pay their bonus once improved (see <GuideLink section="cities" heading="Improvements: resources and terrain">Improvements</GuideLink>): Wheat and Cattle +{RESOURCE_INFO.Wheat.bonus.food} Food, Stone +{RESOURCE_INFO.Stone.bonus.production} Production, Copper +{RESOURCE_INFO.Copper.bonus.gold} Gold, Fish +{RESOURCE_INFO.Fish.bonus.food} Food. These five bonus resources are always visible.</p>
      <p>The Ancient era has no resource requirements. {industry ? 'Classical units need none, though Siege costs Steel. From Medieval on, most units cost Steel, Munitions, Machines or Microchips made by Forges, Munitions Works, Factories and Chip Fabs, which themselves cost strategic resources.' : `From Classical on, each era’s new land units and key building cost ${SMALL_COST} of its strategic resource.`}</p>
      <table className="guide-era-table" aria-label="What uses each era’s resource">
        <thead><tr><th>Era</th><th>Resource</th><th>What uses it</th><th>Revealed by</th></tr></thead>
        <tbody>{ERA_USERS.map(([era, ...usual]): typeof ERA_USERS[number] => [era, ...(industry && INDUSTRY_ERA_USERS[era] || usual)]).map(([era, resource, users], i) => <tr key={era}>
          <td>{era}</td>
          <td className="guide-resource-cell">{resource ? <span className="guide-resource-label"><Icon name={`resource-${resource.toLowerCase()}`} size={20} /> <b><RefResource kind={resource} industry={industry} /></b></span> : 'None'}</td>
          <td>{users}</td>
          <td>{resource ? <RefTech tech={resourceRevealedBy(resource, industry)!} industry={industry} /> : '—'}{i > 1 && resource === 'Iron' && ' (Iron continues)'}</td>
        </tr>)}</tbody>
      </table>
      <p>Turn-1 items cost no resource, nor do Walls, the Granary and Mill, Roadworks, world wonders and faction landmarks. One upgrade reaches the furthest affordable researched unit in its line, paying the sum of Gold steps. It also costs the resources the new unit costs beyond the old one. {industry ? `Pikeman to Musketman costs ${costText(upgradeCosts('Pikeman', 'Musketman', true))}; Musketman to Rifleman costs ${costText(upgradeCosts('Musketman', 'Rifleman', true))} more.` : 'With Iron but no Niter, a Phalangite upgrades only to a Pikeman.'}</p>
      <p>{industry ? 'Mining' : 'Iron Working'} reveals Iron; later deposits appear with {industry ? 'Iron Working (Coal), Gunpowder (Niter)' : 'Gunpowder (Niter), Industrialization (Coal)'}, Combustion (Oil) and {industry ? 'Semiconductors' : 'Autonomous Systems'} (Silicon). Once revealed, each improved deposit inside your borders gives {SUPPLY_PER_MINE} of its resource every turn, whether or not you work it. An unimproved deposit gives nothing. Improve them with a {IMPROVEMENT_INFO.Mine.name}, {IMPROVEMENT_INFO.SaltpetreWorks.name}, {IMPROVEMENT_INFO.OilWell.name} or {IMPROVEMENT_INFO.QuartzMine.name}, adding the tile yield too. German deposits give {2 * SUPPLY_PER_MINE}.</p>
      <p><b>Deposits run out.</b> Deposits hold {DEPOSIT_HOLDS.Small} (Small), {DEPOSIT_HOLDS.Medium} (Medium), {DEPOSIT_HOLDS.Large} (Large) or {DEPOSIT_HOLDS.Vast} (Vast). Extraction depletes them (half rate for Germany). Medallion size and ring show remaining life, warning in the report at {LOW_DEPOSIT_TURNS} turns; {tapLower} a top-bar resource for details. Empty deposits become ordinary land.{industry && <> Finishing <RefTech tech="Metallurgy" industry={industry} /> adds {REPLENISH_AMOUNT} to each <RefResource kind="Iron" industry={industry} /> deposit in your borders, and <RefTech tech="SteamPower" industry={industry} /> and <RefTech tech="Electricity" industry={industry} /> add {REPLENISH_AMOUNT} to each <RefResource kind="Iron" industry={industry} /> and <RefResource kind="Coal" industry={industry} /> deposit, even empty ones. An empty deposit on Hills keeps its Mine and pays again at once; one on Forest or Tundra needs a new Mine.</>}</p>
      <p><b>Stockpiles.</b> Stockpiles have no limit. {industry ? `Each thing you build costs its resources once. Only the buildings that make goods go on using them. Units cost ${SMALL_COST} each through the Renaissance, 20 in the Industrial and Machine Age, and 30 later (Oil is always ${SMALL_COST}). The buildings that make goods cost the most.` : `Each unit, building, upgrade or Siege costs ${SMALL_COST} once, then uses no more.`} Losing a deposit stops only its income. Builds set resources aside at start and spend them on completion. Switch the city to something else and you get them back. Buying, upgrading and equipping Siege pay at once. Removing Siege refunds its cost. Disbanding a unit gives nothing back.</p>
      <p>Items you can’t yet pay for show what you have and when you’ll have enough, and can still be queued to start once affordable. Top-bar chips (or Materials) show spendable stock, next-turn income and alerts for waiting builds.</p>
      <p><b>The world market.</b> Open Trade or {tapLower} a material chip to Buy or Sell any material whose technology you know, up to {MOST_A_TURN} per turn. No road or Peace is needed. Deliveries and sale Gold arrive next turn.</p>
      <p>Orders fill at the shown price and pay at once, even if nobody sells. Buying raises next turn’s price; selling lowers it. Buying costs about a third more than selling pays. News in Trade shows trades from the last {MARKET_NEWS_TURNS} turns.</p>
      <p>Auto-trading: <b>Keep a stock</b> buys shortages up to your price cap from free Gold after orders. It leaves Gold for gifts, offers, two turns of upkeep and payments, and two new units per city. Switzerland also pauses while an offer would pay Gold a turn. <b>Sell extra</b> sells stock above your cap for at least 1 Gold each, sparing kept stock. Manual buys pause both rules that turn; manual sales pause buying. Gold per turn forecasts auto-trades. The Inca can’t use the world market.</p>
      <p>Every start has a Copper deposit two tiles away and a Medium Iron deposit three to five tiles away. Niter, Coal, Oil and Silicon gather in a few rich fields (one Vast each), with scattered Small deposits; scout, settle, trade or conquer for them.</p>
      <p>Map lenses offer Default, Settle and Yields (Y). Borders favour known deposits, and Settle adds +{DEPOSIT_SITE_VALUE} for a full Medium deposit within {WORK_RADIUS} tiles (more if larger). Pins{key('N')} marks planned city sites ({tapLower} a green tile to pin or remove). Pins count as taken, turn red if invalid, vanish when settled and show only to you.</p>
      {industry && <>
        <h3>Industry</h3>
        <p><b><RefResource kind="Steel" industry={industry} />, <RefResource kind="Munitions" industry={industry} />, <RefResource kind="Machines" industry={industry} /> and <RefResource kind="Microchips" industry={industry} />.</b> Four buildings cost materials and Production once, then convert two materials into goods each turn. Without enough of both, a building waits. They never spend materials reserved by current or next-in-queue builds, so queue large builds to save for them.</p>
        <p>Processing order each turn: Haber–Bosch Plants, Forges, Munitions Works, Factories, Chip Fabs. Open trade offers don’t reserve materials, so if builds or these buildings spend what you promised, the deal fails.</p>
        <table className="guide-era-table" aria-label="What makes each good"><thead><tr><th>Building</th><th>Costs once</th><th>Uses each turn</th><th>Makes each turn</th></tr></thead><tbody>
          <tr><td><RefBuilding building="Forge" industry={industry} /> (Germany’s <RefBuilding building="Forge" people="Germany" industry={industry} label="Ruhr Foundry" />)</td><td><Amounts text={costText(buildingIndustryCosts('Forge'))!} /></td><td><Amounts text={recipeUses('Steel')} /></td><td><Amounts text={recipeMakes('Steel')} /></td></tr>
          <tr><td><RefBuilding building="MunitionsWorks" industry={industry} label="Munitions Works" /></td><td><Amounts text={costText(buildingIndustryCosts('MunitionsWorks'))!} /></td><td><Amounts text={recipeUses('Munitions')} /></td><td><Amounts text={recipeMakes('Munitions')} /></td></tr>
          <tr><td><RefBuilding building="Factory" industry={industry} /> (upgrades a <RefBuilding building="Forge" industry={industry} />)</td><td><Amounts text={costText(buildingIndustryCosts('Factory'))!} /></td><td><Amounts text={recipeUses('Machines')} /></td><td><Amounts text={recipeMakes('Machines')} /></td></tr>
          <tr><td><RefBuilding building="ChipFab" industry={industry} label="Chip Fab" /></td><td><Amounts text={costText(buildingIndustryCosts('ChipFab'))!} /></td><td><Amounts text={recipeUses('Microchips')} /></td><td><Amounts text={recipeMakes('Microchips')} /></td></tr>
        </tbody></table>
        <p>A Factory keeps its Forge making Steel. Munitions Works need population 4; Chip Fabs need 8. Siege costs {SMALL_COST} Steel. <RefTech tech="SteamPower" industry={industry} /> adds +1 a turn to improved <RefResource kind="Iron" industry={industry} /> and <RefResource kind="Coal" industry={industry} /> deposits, and <RefTech tech="Electricity" industry={industry} /> adds +1 to all improved deposits (Germany: +2 each), depleting them faster. Units costing Machines can only be built or bought in a city with a working Factory; aircraft upgrade at any base.</p>
        <p><b>Egypt.</b> Egypt researches Bronze Working and Assembly Line and builds Workshops, Forges, Munitions Works and Factories with Food. They give 0 Production, but make goods and unlock armour and aircraft.</p>
        <p><b>Niter and fertilizer.</b> After <RefTech tech="Industrialization" industry={industry} />, build <b><RefBuilding building="FertilizerWorks" industry={industry} label="Fertilizer Works" /></b> ({costText(buildingIndustryCosts('FertilizerWorks'))!.replace(' · ', ' and ')}) in a city with a <RefBuilding building="Mill" industry={industry} /> and a worked Farm. Every worked, unpillaged Farm there adds +2 Food a turn, Wheat included.</p>
        <p>With <RefTech tech="MassMobilisation" industry={industry} />, a <b><RefBuilding building="HaberBoschPlant" industry={industry} label="Haber–Bosch Plant" /></b> turns {recipeUses('Niter')} into {recipeMakes('Niter')} each turn, stopping that city’s Steel and road support as soon as construction begins. In the game, Niter covers both natural nitrates and synthetic nitrogen.</p>
        <p><b>Road corridors.</b> A working Factory city that is idle or running a project sends its Production along an open road to speed up a friendly Workshop, Forge or Factory build. An enemy military unit cuts the link unless another open road connects them.</p>
      </>}
      <p id="guide-limited-wars"><b>Occupied cities and Peace.</b> Captured cities are occupied, not yours: they produce nothing, give no VP, can’t build or grow, can’t start missions and don’t count as owned. Taking or holding them still counts for missions. On the map they wear stripes in their owner’s colour. You can raze an occupied city from the turn after capture (see <GuideLink section="cities" heading="Raze a captured city">Raze a captured city</GuideLink>); destroying it counts as a conquest and releases its tiles. Peace names which cities each side keeps and returns the rest. You may also demand uncaptured non-capital cities even when none are occupied, and taking an empire’s last city demands surrender.</p>
      <p><b>Conquests.</b> Each foreign city kept at Peace or destroyed in War normally brings 4 conquest points (8 for an original capital or uncaptured city). At 12 points neighbours may form a coalition, attacking once two or more nearby members together match your strength (an empire near victory comes first). Points fade after 20 turns.</p>
      <p><b>Your position counts.</b> New conquest points scale against the average known team in Power, army and cities after the change (equal weight). Ahead gives up to half as many again; behind gives down to a quarter. Existing points never change.</p>
      <p id="guide-peace-payments"><b>Payments for Peace.</b> Returning a city lets you ask its owner for Gold, one strategic resource both know, or both—at once or per turn for 30 turns. Caps per returned city: 5 Gold a turn, or 4 resource a turn (never above their post-Peace income minus existing debts, counting returned cities and not kept ones). Payments bring 1 conquest point. They bring 2 for over 200 Gold (counting all 30 turns), 3 or more of a resource a turn, over 20 at once, or both Gold and a resource.</p>
      <p>Payments run first each turn before new builds (reserved materials stay safe), with Gold a turn paid after upkeep and before Gold deals starting the next turn. Shortfalls or full stores pay less with notice, and missed amounts aren’t owed later. War ends payments; Peace starts a 10-turn truce. Imposed Peace caps one-time payments per returned city at 100 Gold (never over half their Gold) and 40 of a resource.</p>
      <p><b>The Peace table.</b> Every occupied city starts as Give back except the one you opened the table from. When you impose Peace, you choose Keep or Give back for each city yourself. Switch cities to Keep, set payments, and lock fixed terms. Select “What else can I get in payment?” to fill what they’ll accept without changing cities or crossing 12 conquest points.</p>
      <p><b>War weariness.</b> Each side gains 3 weariness a turn, 4 for each unit it loses and 15 for each of its cities the enemy occupies or destroys, up to 150. Only your highest War counts. Your cities make 1% less Gold for every 2 weariness, up to 75% less; Inca armies eat 1% more Food for every 2 weariness instead. Warnings fire at 50, 100 and 150. Weariness never ends a War on its own.</p>
      <p><b>Imposed Peace.</b> Once every enemy city is occupied, This Turn or Diplomacy offers Impose Peace (Annex if it eliminates the team). Your team needs a free city and at least one occupied enemy city. Choose Keep or Give back for each occupied city (the city you opened from starts as Keep). Third-party occupations stay occupied. They can’t refuse, and War ends that turn; regaining or founding a free city cancels it. Neither side can impose Peace while either holds its victory target.</p>
      <p id="guide-provinces"><b>Provinces.</b> You run your first five cities; later ones join provinces whose governors choose their builds. A city joins the nearest province with room (up to five cities) within six tiles of one of its cities, or starts a new one. Dots or dashes mark province borders on the map. In one of its cities or in Cities, choose what a governor puts first: Food, Industry, Gold, Science or a balance (no Gold for the Inca, no Industry for Egypt). Governor picks gain +10% Production (for Egypt, +10% build progress, or +10% surplus Food on Grow). You can order anything in a province city at normal speed; the governor resumes when your queue empties. Governors build a Factory once you have the Steel. They build Walls within four tiles of land you know another empire owns, unless it is your ally. At War with it, Walls come first. At Peace, cheaper buildings such as a Library usually do. If a Mine, Quarry or other Production build won’t delay the next build, they build it first (never in Egypt, and never delaying Walls under attack). Governors never build units or wonders, never upgrade or reinforce finished Walls, and ask on the build list before building a Forge.</p>
      <p>Missions in a province city build their required items first, at normal speed. If you run five cities and lose one, the game offers a neighbouring province city instead.</p>
      <p>Once you have a province, a city you run can join one too: its button names the province it would join or start. Builds in progress finish first; a project stops so the governor can pick. To run any province city yourself (up to five), select it and choose Run this city yourself; you can hand one away and take another back in the same turn.</p>
      <h3>Improvements: resources and terrain</h3>
      <GuideArtRow label="The improvements and their upgrades" pieces={IMPROVEMENT_PIECES} />
      <p>Cities build <b>improvements</b> directly on owned worked tiles within {WORK_RADIUS} tiles. Build {IMPROVEMENT_INFO.Farm.name} (Wheat), {IMPROVEMENT_INFO.Pasture.name} (Cattle), {IMPROVEMENT_INFO.Quarry.name} (Stone), {IMPROVEMENT_INFO.FishingBoats.name} (Fish), {IMPROVEMENT_INFO.Mine.name} (Copper, Iron, Coal), {IMPROVEMENT_INFO.SaltpetreWorks.name} (Niter), {IMPROVEMENT_INFO.OilWell.name} (Oil) and {IMPROVEMENT_INFO.QuartzMine.name} (Silicon, scarce). Identical tiles share one card (resuming started work or nearest free tile; {tapLower} a tile on the map to pick another). Unimproved resources look faded with dashed rings. Costs run {IMPROVEMENT_INFO.Farm.cost}–{IMPROVEMENT_INFO.Mine.cost} Production and can be bought. Egypt builds with Food and skips Quarries, Lumber Mills and bare-Hill Mines (keeping resource Mines).</p>
      <p>Bare worked tiles can also be improved. Irrigation unlocks Farms on Grassland and Plains (+1 Food). Bronze Working unlocks Mines on bare Hills (+1 Production). Machinery unlocks Lumber Mills on Forest (+1 Production). Green Revolution unlocks Aquaculture on Coast (+1 Food). Bare improvements never upgrade. One {tapLower} picks the nearest open tile (inner ring first{touch ? '' : ', previewed on hover'}). Bare-Hill Mines convert automatically if Iron or Coal appears; other revealed resources keep old terrain yields until replaced.</p>
      <p>Resource improvements upgrade automatically with research. Masonry gives Deep Quarry; Iron Working gives Deep Mine (+{RULES.improvements.forResource.Copper.upgradeYields.gold} Gold on Copper, +{RULES.improvements.forResource.Iron.upgradeYields.production} Production on Iron and +{RULES.improvements.forResource.Coal.upgradeYields.production} Production on Coal). Crop Rotation gives Irrigated Farm and Ranch; Horsemanship adds +1 Production to Pastures and Ranches. Green Revolution upgrades Fishing Boats to Aquaculture (+1 Food). Steam Power adds 1 Production to resource Mines, and Combustion adds Gold to Oil Wells. Captured cities and released tiles keep improvements; razing destroys them.</p>
      <p><b>Pillaging and occupying tiles:</b> An enemy military unit or barbarian on your non-city tile blocks its yields and resources. At-War land military units (not Scouts or locked garrisons) can <b>Pillage</b>{key('Shift+P')} enemy land improvements (not coastal Fishing Boats or Aquaculture). Pillaging spends the turn, clears fortification and happens after combat if the unit survives. Farms and Pastures heal 50 health (up to 100); other improvements pay 25 × era Gold (Inca: Food in nearest city). Pillaged tiles yield no improvement bonus until repaired at half cost.</p>
      <h3>Research with a purpose</h3>
      <p>Your capital makes +2 Production and +2 Science from turn 1. Every city makes 1 Science per 2 population, plus Libraries and upgrades. Capturing a capital removes its bonus without giving a second; if yours falls, your next founded city becomes your capital. Resisting cities produce nothing.</p>
      <h3>Eras and prerequisites</h3>
      <p>Nine eras (Ancient through Future) hold five {industry ? 'to seven' : 'or six'} technologies each. Every technology needs its direct prerequisites plus all technologies two or more eras back; you can push one era ahead along an unlocked branch. Technologies giving your people nothing are known from the start: {industry ? 'Egypt can research Bronze Working and Assembly Line and use its Workshops and Factories for industry.' : 'Egypt has no Production, so it skips Bronze Working and its Workshop.'} Egypt’s Markets give 2 Gold and Banks add 3; Guilds adds +1 Gold per Market and Assembly Line +1 per Bank (upgraded included). Wonders appear only if a mission can ask for them and you can build their required building. The Aztecs skip Chivalry because they have no horses. They still research Horsemanship because it improves Pastures and Ranches. Finishing an era’s last technology enters the next era that turn for all to see.</p>
      {touch
        ? <p>Research shows cards for available or queued technologies, bare icons for later ones, and discs for known ones. Tapping a new technology switches your research path to it across any eras (cheapest prerequisites first); + adds it and its prerequisites to the end of your queue. Tap a queued technology and choose Research now to move it first, or × along the bottom to remove it. The side panel shows requirements.</p>
        : <p>Research shows cards for available or queued technologies, bare icons for later ones, and discs for known ones. Clicking a new technology switches your research path to it; Shift+click or the card’s + button adds it (and anything it needs) to the end of your queue instead. Paths span eras automatically, cheapest prerequisites first. Hover a technology to see effects, requirements and leads; it previews the path a click would switch to, and when it would finish. Hover its + button, or hold Shift, to preview adding it to your queue. Along the bottom, × removes a queued technology and Research now moves a ready one first. Show details opens forecasts in a side panel; drag or scroll to move the tree.</p>}
      <p>Each met empire knowing a technology with an open trade road takes {TECH_DIFFUSION_PER_EMPIRE}% off its Science cost, up to {TECH_DIFFUSION_MAX}% (Alliances need a road; War cuts it). Once you know Education, a technology with this discount costs a further {TECH_DIFFUSION_EDUCATION}% less. Road changes update prices next turn, and queue dates follow your order.</p>
      <dl className="guide-definitions">
        <div><dt>Ancient</dt><dd><Amounts text={`Irrigation (+1 Food in every city, terrain Farms), Bronze Working (Workshops, Hill Mines), ${industry ? 'Mining (reveals Iron), ' : ''}Masonry (Walls, the Marib Dam), Sailing (Coast embarkation), Currency (Markets), Writing (${RULES.buildingNames.Library} for Science). The Granary needs no research.`} /></dd></div>
        <div><dt>Classical</dt><dd>Mathematics unlocks Phalangites (from Spearmen) and Siege. Engineering unlocks Composite Archers (from Archers) and Roadworks. Iron Working {industry ? 'reveals Coal, unlocks Forges' : 'reveals Iron, unlocks Forges'} and improves Mines. Horsemanship unlocks Cataphracts (from Horsemen) and adds 1 Production to Pastures and Ranches. Code of Laws claims every city’s best tile 2 tiles out. Philosophy unlocks the Library of Alexandria and adds 1 Science in every city.</dd></div>
        <div><dt>Medieval</dt><dd>Feudalism unlocks Pikemen (from Phalangites) and Mills. Machinery unlocks Crossbowmen and Lumber Mills, and lets Siege do full damage to Walls up to level II. Guilds unlocks the Grand Canal and adds 1 Production for each Workshop, Forge and Factory. Chivalry unlocks Knights and Sparta’s {RULES.buildingNames.Agoge}. Education unlocks Universities and takes a further {TECH_DIFFUSION_EDUCATION}% off technologies that trade roads make cheaper. Crop Rotation upgrades Farms and Pastures and adds 1 Food per Granary.</dd></div>
        <div><dt>Renaissance</dt><dd>{industry ? 'Gunpowder reveals Niter and unlocks Munitions Works. Pike and Shot unlocks Musketmen and Arquebusiers. Metallurgy unlocks the Venetian Arsenal and lets Siege do full damage to Walls up to level III. Banking unlocks Banks, halves the Gold cost of upgrading units and makes production Gold purchases 10% cheaper. Scientific Method adds 10% Science in cities with a University.' : 'Gunpowder reveals Niter and unlocks Musketmen and Arquebusiers. Metallurgy lets Siege do full damage to Walls up to level III. Military Engineering unlocks the Venetian Arsenal and halves the Gold cost of upgrading units. Banking unlocks Banks and makes production Gold purchases 10% cheaper.'} Printing Press gives 1 Science per Library and 1 Gold per Market, and expands your map.</dd></div>
        <div><dt>Industrial to Future</dt><dd>Rifling unlocks Riflemen. Military Science makes land units cost 10% less Production. Ballistics unlocks Field Cannons and gives ranged land units 1 more experience per shot at a unit. Industrialization {industry ? 'unlocks Factories and Fertilizer Works' : 'reveals Coal and unlocks Factories'}. Steam Power unlocks the Suez Canal and adds 1 Production to resource Mines. Railways gives units starting on roads +{RULES.railwayMoves} moves and extends Roadworks links to 12 tiles. It raises the shared Food bonus from 10% to 20%. Machine Age: Replaceable Parts unlocks Trench Infantry{industry ? '' : ' and heals units 5 more outside your territory'}. Assembly Line unlocks the Highland Park Ford Plant and adds 2 Production per Factory. {industry ? 'Combustion reveals Oil and adds 1 Gold per Oil Well. Automobile unlocks Early Tanks.' : 'Combustion reveals Oil, unlocks Early Tanks and adds 1 Gold per Oil Well.'} {industry ? 'Indirect Fire' : 'Steel'} unlocks Howitzers. Flight unlocks Biplanes and lets cities see 1 tile farther. Electricity unlocks Stock Exchanges and adds 1 Science for each University and Research Lab. Electronic Age: {industry ? `Mass Mobilisation unlocks Infantry and Artillery (range ${RULES.artilleryRange}), and heals aircraft 10 more in their hangar. Penicillin helps resting land units heal 10 more in your territory and 5 more outside it. Armoured Warfare unlocks Tanks.` : `Mass Mobilisation unlocks Infantry and heals units 10 more in your territory. Heavy Ordnance unlocks Artillery (range ${RULES.artilleryRange}) and Armoured Warfare unlocks Tanks.`} Air Power unlocks Fighters and Bombers. Electronics unlocks Research Labs and Bletchley Park. Refrigeration raises the shared Food bonus to 30%. Modern: Mechanised Warfare unlocks Mechanised Infantry ({RULES.mechanisedInfantryMoves} moves) and {industry ? 'Main Battle Tanks. Semiconductors reveals Silicon and unlocks the Chip Fab' : 'Composite Armour Main Battle Tanks'}. Guided Missiles unlocks Rocket Artillery, Air Defence and Kennedy Space Center. Jet Engines unlocks Jet Fighters and Jet Bombers, and Green Revolution unlocks Supermarkets and Aquaculture. Future: Autonomous Systems {industry ? '' : 'reveals Silicon and '}unlocks Combat Drones and Autonomous Armour. Robotics unlocks Hunter-Killers and Fab 18. Stealth Technology unlocks Stealth Fighters and Bombers and lets hangars hold 3 aircraft. Fusion Power adds 5 Production in every city{industry ? '' : ', and Factories, Stock Exchanges and Research Labs no longer need Coal or Oil'}. Recursive AI reveals the map to your team and adds {industry ? RECURSIVE_AI_PERCENT : 20}% Production in every city{industry ? ', and can be researched again after the last technology' : ''}. Egypt has no Production, so it gets none of these Production bonuses{industry ? `, except that Recursive AI makes Food that builds ${RECURSIVE_AI_PERCENT}% more effective` : ''}.</dd></div>
      </dl>
      <p>Stored Science carries over when switching research. Ruins award the first explorer Gold, Science, population or a free Scout (plus 20 Science to Athens).</p>
      <p>After you have researched every technology, convert Science into Gold (empire total to treasury), Food or Production (per city) at 50%, changeable each turn.</p>
      {industry && <p>With {RULES.industry.recursiveAiMicrochips} Microchips (paid on start), you can instead repeat <b>Recursive AI again</b> for {thousands(RULES.techs.RecursiveAi.cost)} Science with no discounts. Each completion adds +{RECURSIVE_AI_PERCENT}% Production per city (Egypt: Food build progress). While running it takes all Science and can’t be stopped; afterwards your earlier conversion resumes.</p>}
      <h3>Amounts shown before you choose</h3>
      <p id="guide-amounts">Forecasts for founding, wonders or research compare the city’s own yields with and without the choice, excluding builds, road sharing, projects, governor boosts and Science conversion. “At first” means a new city’s first turn; uncertain amounts show percentages only.</p>
      <h3>Natural wonders</h3>
      <p>Natural wonders are unimprovable landmarks that can’t hold cities. Owning the tile gives that city +{WONDER_PERCENT}% of one yield each turn automatically, following the tile if it changes hands.</p>
      <p>The first empire whose unit or city sees a natural wonder earns a one-time reward (aircraft and maps don’t). They give no VP. {touch ? 'Tap' : 'Hover'} one for owner, gain and reward; Settle counts unclaimed wonders nearby.</p>
      <dl className="guide-definitions" aria-label="The eight natural wonders">
        {WONDERS.map((w) => (
          <div key={w}>
            <dt><img src={wonderArt(w, 'b', 128)} width={26} height={26} alt="" /> {WONDER_INFO[w].name}</dt>
            <dd><div>+{WONDER_PERCENT}% {wonderYieldWord(w)}<YieldIcon k={WONDER_INFO[w].yield} size={13} /> to the owning city</div><div>Discovery reward: <Amounts text={wonderRewardText(w)} /></div><div className="muted">Found on {WONDER_INFO[w].terrain[0] === 'Coast' ? 'the coast' : WONDER_INFO[w].terrain[0]}</div></dd>
          </div>
        ))}
      </dl>
    </>;
    case 'combat': return <>
      <h3>Fight on your terms</h3>
      <p>Swiss units cross Mountains for 2 moves (1 on roads), and Swiss Roadworks can bridge ranges. Only Swiss units can enter Mountains. Other armies can attack a military unit on a Mountain from next to it (paying Hills cost, staying on their tile if they win). Swiss Settlers there can only be captured by Swiss armies. Nobody can found a city on a Mountain.</p>
      <p>Move a military unit into an enemy unit or city for melee combat. Both sides can take damage, and wounds reduce strength (except for Spartan infantry). Forests and Hills help defenders (except Mongol units); fortification helps everyone. Moving armies meeting head-on get neither terrain nor fortification bonuses.</p>
      <p>Most ranged units fire up to two tiles away (Artillery and Rocket Artillery: three), and the target can’t hit back. {touch ? 'Tap an enemy in range to shoot it, or tap Ranged attack, then the target.' : <>Right-click an enemy in range to shoot it, or choose Ranged attack (<kbd>R</kbd>), then click the target.</>} A unit can move or fire in a turn, not both. Ranged units in your cities can turn on Auto-fire from their card to shoot the best visible enemy each turn. Auto-fire never declares War, spends Gold or enters the {touch ? 'Next' : 'Return'} queue; moving, manual firing or toggling off restores manual control.</p>
      <p>Mongols upgrade Horsemen to Cataphracts with Horsemanship, and Chivalry lets them upgrade Cataphracts to Keshigs. The Keshig replaces the Knight. Each turn it charges or shoots, never both. {touch ? 'Tap an enemy to charge it' : 'To charge, right-click an enemy'}; a charge can capture a city. {touch ? 'To shoot, tap Ranged attack, then a target' : <>To shoot, press <kbd>R</kbd> and click a target</>} {RULES.keshig.range === 1 ? 'next to it' : `within ${RULES.keshig.range} tiles`}: {unitStatsFor('Mongols', KESHIG_KIND).ranged} ranged, with no return fire, no movement and no capture. When both are possible, the forecast shows the charge with the shot below its heading. Shots count as ranged and charges as mounted, so neither melee nor mounted bonuses apply to its arrows. Its next upgrade is a {UNIT_NAME[UNIT_STATS[KESHIG_KIND].upgradesTo!]}, losing the bow.</p>
      <h3>Special units</h3>
      <p>Each empire has one special unit replacing a standard unit with one edge, shown in its strength breakdown.</p>
      <ul data-testid="guide-special-units">
        {FACTIONS.map((f) => <li key={f}><b><RefSpecialUnit faction={f} /></b> ({FACTION_INFO[f].name}) replaces the <RefUnit unit={specialUnit(f)} />: {specialUnitEdge(f)}.{specialUnitGuideNote(f) && ` ${specialUnitGuideNote(f)}`}</li>)}
      </ul>
      <h3>Three classes, one triangle</h3>
      <p>Land military units fall into three classes, one unit per era (oldest first).</p>
      <ul>
        <li><b>Melee line</b> counters mounted: <UnitList units={['Spearman', 'Phalangite', 'Pikeman', 'Musketman', 'Rifleman', 'TrenchInfantry', 'Infantry', 'MechanisedInfantry', 'HunterKiller']} />.</li>
        <li><b>Mounted</b> counters ranged: <UnitList units={['Horseman', 'Cataphract', 'Knight', 'Cuirassier', 'Cavalry', 'EarlyTank', 'Tank', 'MainBattleTank', 'AutonomousArmour']} />. They get {MOUNTED_MOVES} moves, except Early Tank ({EARLY_TANK_MOVES}), Tank and Main Battle Tank ({TANK_MOVES}), and Autonomous Armour ({AUTONOMOUS_ARMOUR_MOVES}).</li>
        <li><b>Ranged</b> strikes melee from afar: <UnitList units={['Archer', 'CompositeArcher', 'Crossbowman', 'Arquebusier', 'FieldCannon', 'Howitzer', 'Artillery', 'RocketArtillery', 'CombatDrone']} />.</li>
      </ul>
      <p>The melee line grows about {RULES.eraCurve.stepPercent[0]}% stronger each era. Cities and Walls scale with their owner’s era. Siege does full damage to Walls up to its level, and aircraft strike from the air.</p>
      <p>While both units are from before the {eraWords(eraName(RULES.triangleEndsAtEraTier))}, the melee line gets +{CLASS_BONUS_PERCENT}% of its strength before bonuses against mounted units. From the {eraWords(eraName(RULES.triangleEndsAtEraTier))} on, that melee bonus ends. Mounted units and armour get +{CLASS_BONUS_PERCENT}% charging ranged units in every era (not when shot at). A newer unit can outweigh a counter’s bonus, so keep your counter units up to date. Ranged has no class bonus.</p>
      <p>Horses (Horseman to Cavalry) are stronger and costlier than their era’s melee line, and take −{MOUNTED_CITY_PENALTY_PERCENT}% strength charging cities. Armour (Early Tank on) costs more and takes −{ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% strength attacking into cities, Hills or Forest (once per attack).</p>
      <p><b>Outrider:</b> a horse (Horseman to Cavalry) that moves escapes a melee attacker that didn’t start beside it; armour can’t. A horse that stays is hit, and melee starting beside it still strikes. Ranged, city and mounted attacks work normally.</p>
      <p><b>Harrying:</b> horses (including charging Keshigs, not armour) pursue a fleeing target that started visible and reachable past normal moves. They chase even into fog until overtaking it or hitting a blocked path. If the target vanishes, it chases the last position; if the target enters a city, it stops beside it. Out-of-reach targets use normal moves only.</p>
      <p><b>Escorts:</b> pursuing a civilian guarded by an enemy military unit attacks the guard instead. Winning and moving in captures the civilian; if the guard survives or stands in a city, the order stops.</p>
      <p>Select or point at a military unit to see its era numeral (I to IX; always shown on the 2D map). When you select one of yours, reachable enemies show a strength-difference chip. A red rising triangle means the enemy is stronger and a green falling triangle means it is weaker, counting the class bonus only; the forecast gives the full numbers.</p>
      <p>Mix classes to answer rivals: Spearmen hold off horse, archers punish spears, and horses catch exposed archers. In your own territory, units upgrade along their line for Gold plus any added resource costs. The Inca upgrade only in their own cities, and pay the resources but no Gold.</p>
      <h3>Aircraft (Machine Age on)</h3>
      <p><RefTech tech="Flight" industry={industry} /> unlocks <RefUnit unit="Biplane" />, <RefTech tech="AirPower" industry={industry} /> unlocks <RefUnit unit="Fighter" /> and <RefUnit unit="Bomber" />, and <RefTech tech="JetEngines" industry={industry} /> unlocks <RefUnit unit="JetFighter" /> and <RefUnit unit="JetBomber" />. {industry ? `${(['Biplane', 'Fighter', 'Bomber', 'JetFighter', 'JetBomber', 'StealthFighter', 'StealthBomber'] as const).map((u) => `A ${UNIT_NAME[u]} costs ${costText(unitIndustryCosts(u))!.replaceAll(' · ', ', ')}.`).join(' ')}` : `Each costs ${SMALL_COST} Oil, or ${SMALL_COST} Silicon for stealth aircraft.`} Aircraft live in city hangars ({RULES.airBaseCap} per city), never garrison or capture, can’t be attacked on tiles and cost no Gold upkeep. If their city is destroyed, they are lost unless rebased to a surviving city with room on that turn. Selecting an aircraft or city rings its range.</p>
      <p><b>Healing.</b> An idle aircraft heals 20 health in its hangar (+10 with Mass Mobilisation); acting or intercepting skips healing. Heal{key('H')} rests it until full health (no guarding or striking) until you give another order.</p>
      <p><b>Disband.</b> Select an aircraft and choose Disband (cancellable before turn end); it leaves at turn end and frees its slot for buying or rebasing that turn.</p>
      <p><b><RefUnit unit="Biplane" />.</b> Strikes a visible enemy within {RULES.biplaneStrikeRange} tiles with no return fire ({RULES.biplaneCityDamagePercent}% damage to cities), or guards and intercepts within {RULES.biplaneStrikeRange} tiles like a Fighter. With Air Power, upgrade each to a Fighter or Bomber.</p>
      <p><b><RefUnit unit="Bomber" />.</b> Strikes any visible enemy within {RULES.bomberRange} tiles with no return fire and +{siegeBonusOf('Bomber')} against city health, ignoring terrain. Idle Bombers appear in your {touch ? 'Next' : 'Return'} queue; order a strike, Wait for target, Rebase or Skip. Striking requires War (same-turn War works except on allies, which starts next turn).</p>
      <p><b>Air superiority.</b> A Fighter {interceptRule()}. Fighters covering a raid fight one-on-one and spend their turn; equal-strength Fighters lose 50 health each. With equal Fighters, Bombers get through unless stopped by city Air Defence. Bombers never fire back.</p>
      <p><b><RefUnit unit="Fighter" />.</b> Guards its strike range, or strikes within {RULES.fighterStrikeRange} tiles with no city bonus (giving up patrol and risking interception). Air superiority{key('F')} patrols until damaged or reordered. The Air lens shows Fighter cover.</p>
      <p><b><RefUnit unit="JetFighter" /> and <RefUnit unit="JetBomber" />.</b> Fighters upgrade to Jet Fighters, which strike and guard {RULES.jetFighterStrikeRange} tiles around their city (strength {RULES.unitStats.JetFighter.ranged} on strikes, {RULES.unitStats.JetFighter.strength} in air combat). Bombers upgrade to Jet Bombers, which strike up to {RULES.jetBomberRange} tiles away with +{siegeBonusOf('JetBomber')} against city health.</p>
      <p><b><RefBuilding building="AirDefence" industry={industry} label="Air Defence" />.</b> Unlocked by <RefTech tech="GuidedMissiles" industry={industry} />, this building stops one air strike per turn on its city (taking no damage and no hangar slot), hitting the aircraft like a Jet Fighter. Stealth Bombers bypass it. Against multiple strikes, it stops the oldest non-stealth aircraft; forecasts show when it will or may stop yours.</p>
      <p><RefTech tech="StealthTechnology" industry={industry} /> upgrades Jet Fighters to <RefUnit unit="StealthFighter" label="Stealth Fighters" /> (range {RULES.unitStats.StealthFighter.range}) and Jet Bombers to <RefUnit unit="StealthBomber" label="Stealth Bombers" />. Stealth Bombers strike and scout map-wide (+{siegeBonusOf('StealthBomber')} against city health), intercepted only by Stealth Fighters. Hangars hold 3 aircraft. {industry ? 'Neither upgrade costs more resources than you have already paid.' : `Each costs ${SMALL_COST} Silicon instead of Oil.`} Aircraft can rebase to any friendly city with room instead of striking.</p>
      <p><b>Sight and Recon.</b> Every aircraft reveals all tiles within {RULES.aircraftSight} tiles of its city regardless of terrain. To strike farther out, pick any tile within that aircraft’s range for Recon ({touch ? 'tap Recon, then a highlighted tile' : 'press A, click a highlighted tile; Esc cancels'}). It reveals {RULES.reconRadius} tiles around the target next turn only. An aircraft that scouts cannot strike that turn, though a Fighter still guards. Strikes reveal the same area next turn.</p>
      <h3>Sight and terrain</h3>
      <p>Units see two tiles, cities three (four with Flight), aircraft {RULES.aircraftSight} around their city; Hills add +1 and Mountains +2. Forest and Hills block low-ground sight, while Hills and Mountains see over both; Mountains block all sight (blocking tiles stay visible, as do neighbouring tiles). Archers, Crossbowmen and Field Cannons need a clear line beyond 1 tile and can’t shoot over Forest or Hills even from Mountains. {artilleryRule(industry)} Aircraft, walled City fire and ranged units inside walled cities shoot over terrain at any team-visible target (unwalled cities still need a clear line). Targeting marks clear shots red and blocked shots grey.</p>
      <p data-testid="guide-printing-press-map"><b>Printing Press map expansion.</b> Reveals 5 tiles past your team’s borders, plus 1 every 5 turns (allies’ land excluded). You meet any empire whose land or city it reaches. Met empires’ city populations and tile improvements stay current in fog. Pillage stays as last seen; units, city health, Walls damage and buildings stay hidden.</p>
      <h3>Roads</h3>
      <p>Entering a road costs 1 move on any terrain, and starting on one gives +1 move (+{RULES.railwayMoves} with <RefTech tech="Railways" industry={industry} />). Extra moves can carry a unit past friendly units of the same class to a free tile beyond. Roadworks link cities within 8 tiles (12 with Railways). Anyone can use roads, though roads never open borders.</p>
      <p>Open trade roads spread tech diffusion, and Food and trade can cross neutral territory without Open Borders. War with either partner cuts routes through its land, and hostile units on a road block it.</p>
      <p>Roads are permanent and come two ways. The Mongol <RefBuilding building="YamRelayStation" industry={industry} label="Yam Relay Station" /> links its city to every city on the map (and future cities next turn). <RefBuilding building="Roadworks" industry={industry} /> ({BUILDING_STATS.Roadworks.cost} Production or Gold, <RefTech tech="Engineering" industry={industry} />) gives +1 Gold and links cities within 8 tiles (and later cities). Inca <RefBuilding building="Roadworks" people="Inca" industry={industry} label="Tambos" /> ({RULES.tambosCost} Production, +1 Food) link within {RULES.tambosRange} tiles ({RULES.railwaysTambosRange} with Railways) and heal resting friendly units +{RULES.tambosHealBonus} faster. New Roadworks and Tambos prefer team or unclaimed land and add a bypass if all routes cross foreign land (not updated if borders shift later).</p>
      <h3>Rivers</h3>
      <p>Passable land tiles beside rivers (not landmarks) get +1 Food, and river cities get +2 Food. Crossing a river costs +1 move without roads on both sides. Melee attacks across a river lose 20% starting strength before bonuses; ranged and aircraft are unaffected.</p>
      <h3>Coast</h3>
      <p>Sailing lets land units enter Coast (Colonies beta adds Ocean with Banking). Moving onto or off water costs 1 move, and starting on water adds +{COAST_MOVES} move. Units on water can’t fire, fortify or get terrain defence, and Settlers can’t found there.</p>
      <h3>Colonies (Beta)</h3>
      <p>Send a Settler (or a full-health Roman level 1 melee veteran) east across the Ocean to found a 2-population colony on the new continent. Normal Settler costs apply, deposits feed your stockpile, and the colony always picks its own builds even if captured; you can’t buy units, buildings or tiles there.</p>
      <h3>The Celts</h3>
      <p><b>Barbarians don't attack the Celts.</b> No camp, scout or raider attacks, raids, wakes or alarms Celtic units, cities or Settlers (including raised camps; teammates and allies aren’t protected). In return, Celtic walled cities and Auto-fire never shoot barbarians, though Celts can still attack or clear camps manually (camp tiles still yield nothing).</p>
      {!ruleSwitches?.peoples_test && <p><b>Feeding the warbands.</b> Celts pay {RULES.celtsWarbandFeedGold} Gold a turn per barbarian camp within {RULES.celtsWarbandFeedRadius} tiles of their cities (paid once if near two, ended by clearing; listed as Feeding the warbands).</p>}
      {ruleSwitches?.peoples_test && <p><b>Hiring soldiers (test rule).</b> Select one of your camps or a soldier in a city’s build list to hire one soldier per camp per turn, appearing beside it after combat (refunded if cleared or blocked). Clearing camps in your land pays nothing; rivals still earn Gold.</p>}
      <p>Celts automatically sack and burn captured cities for {RULES.celtsSackGoldPerPopulation} Gold per population, except original capitals (occupied as normal) and cities they founded (returned intact).</p>
      <p>Each sack raises a Celtic warband camp on a free unowned or Celtic tile within 3 tiles of the ruins. A Celtic city’s territory with no camp yet comes first{ruleSwitches?.peoples_test ? <> (hiring out soldiers if in your land or within {RULES.celtsHireRange} tiles)</> : <>, which can finish <b>Raise the Warbands</b> for that city</>}. If no tile fits, no camp rises.</p>
      
      <p>Combat has no luck: the same matchup always deals the same damage. Forecasts show the visible outcome, damage and strength breakdown, assuming fortified defenders stay fortified (firing clears fortification). Winning melee attacks also list reachable enemies and walled cities waiting on that tile next turn (Safe, Exposed, Likely lost). Equal-length routes avoid known enemy strikes when possible, or warn you.</p>
      <h3>Veterans</h3>
      <p>Surviving fights earns experience: more for melee than ranged, attacking and stronger foes. A kill earns extra experience. Barbarians give full experience until the first promotion, at {PROMOTION_XP[0]} experience, and half experience after that. Levels trigger automatically at {PROMOTION_XP.join(', ')} experience (up to level {RULES.promotion.maxLevel}), healing up to {RULES.promotion.healHp} health and adding +{RULES.promotion.strengthPercent}% starting strength per level. At levels 1–3, land military units pick a free permanent perk without spending their turn. Chevrons and rockers show the level. Every land and sea military unit keeps a battle record of battles fought, enemies destroyed and cities taken. Its third perk earns it a name from that record, editable from its unit card and shown on a map ribbon when zoomed in. Upgrades keep levels, perks, battle records and names. Spartan units start at level 1, earn experience {RULES.promotion.spartaXpPercent - 100}% faster, and reach level {RULES.promotion.spartaMaxLevel} (Spartan Veteran).</p>
      <p>Unit-fight experience scales with relative enemy strength (doubled on kill), plus {RULES.promotion.meleeXp} for melee or {RULES.promotion.rangedXp} for ranged, and {RULES.promotion.initiatorXp} for attacking, capped at {RULES.promotion.unitFightCap} (Sparta: +50%). Once you know Ballistics, a ranged land unit earns 1 more experience for each shot at a unit. Hitting a city with health left gives {RULES.promotion.cityAttackXp} (or {RULES.promotion.cityDefeatedXp} to surviving attackers that drop it to 0); 0-health cities and bombardment give none. Aircraft earn experience from strikes and interceptions and keep it on rebase.</p>
      <p data-testid="guide-air-promotions"><b>Air promotions.</b> At levels 1–3, aircraft pick a free air perk: Dogfighter or Dive Bomber, Precision Bombing or Ground Crew, Ace or Pathfinder. Dogfighter and Ace boost interceptions. Dive Bomber, Precision Bombing and Pathfinder boost strikes, and Ground Crew speeds hangar repair. Perk 3 adds a historical nose name (propeller or jet by type, editable on the card); perks and name survive upgrades.</p>
      <p><b>Sparta.</b> Capturing a city fully heals Spartan melee units within two tiles. Settlers and non-military buildings cost 50% more Production (except Walls, Walls upgrades and Agoge). Units trained at an Agoge start one level higher. Hoplites gain +{HOPLITE_PHALANX_STRENGTH} strength beside another Hoplite (lost on upgrade).</p>
      <h3>Take cities with the melee line</h3>
      <p>Before movement each turn, every city with completed Walls (including Alpine Redoubt) fires once at the visible enemy military unit with the least health within two tiles, ignoring terrain. The city takes no damage, neither side earns experience, and broken Walls stop firing.</p>
      <h3>Walls levels</h3>
      <p>Walls are a grey health bar in front of city health that adds city strength and scales with your era. Level I has {WALLS_BASE_HP}, level V {WALLS_BASE_HP + 4 * WALLS_HP_PER_LEVEL}, and level IX {WALLS_BASE_HP + 8 * WALLS_HP_PER_LEVEL}; era-ups don’t heal damage.</p>
      <p>Upgrade Walls adds +10% to the city’s era-scaled Walls bar (up to +50%) and repairs damaged Walls at once. Costs start at 240 Production, rising by 80 per stack, and can be queued.</p>
      <p>Land attacks hit Walls first for {RULES.walls.damagePercent === 50 ? 'half damage' : `${RULES.walls.damagePercent}% damage`}; overflow from breaking Walls hits city health in full. At 0, Walls break, ending city fire and Walls strength. Air strikes hit Walls first for full damage.</p>
      <p>Half-built Walls absorb hits and grant half their strength bonus, but can’t fire until finished; hits destroy progress even if you switch builds. Work completes after combat. Choose Reinforce Walls before an attack to repair with city output after combat (breached Walls restart without upgrades; Upgrade Walls and Walls of Constantinople wait).</p>
      <p>Standing Walls recover {WALLS_REPAIR_PER_TURN} health a turn after {WALLS_QUIET_TURNS} quiet turns with no enemy military unit next to the city. Broken Walls must be rebuilt. Attack forecasts show expected city fire when starting in range.</p>
      <p>Equip <b>Siege</b> on a land military unit after Mathematics (no Gold; unit rests that turn). {siegeRule(industry)} Siege removes Walls’ city-strength bonus and deals full damage up to its level ({RULES.walls.siegePartialPercent}% above it), though cities still fire back. Riflemen, Cavalry, Field Cannons and every later land military unit have Siege built in. In the Future era it does full damage up to level VIII, and upgrading into one keeps the effect. Pre-Industrial Siege units show visible siege gear on the map.</p>
      <p>Mongols start with a Horseman instead of a Spearman. Mongol horse-mounted units cost 33% less Production and Gold. The Mongols never build or upgrade Walls, in any era, and a walled city they capture loses its Walls.</p>
      <p>A defender fights back once per turn. Multiple melee attackers in the same round split its counterattack equally (strongest takes any remainder); later attackers that turn take none, and ranged fire draws none. Attackers from fog become visible on your next turn.</p>
      <p>City strength is 10 plus 2 per population plus 10 with standing Walls (Alpine Redoubt: 15), scaled by era and reduced by damage. Hits land one at a time on Walls, then city health, then the garrison (shown as separate forecast bars). Overflow from emptying city health carries to the garrison, and later hits strike it in full. Killing the garrison lets the strongest melee attacker that round capture at once; ranged overflow can kill a garrison but never captures. A garrison stepping out that round escapes damage. Pooled attack forecasts break down each hit; stopped air strikes deal nothing. If teammates enter an emptied city together, most health wins, then strength, then age.</p>
      <p data-testid="guide-support"><b>Supporting a city.</b> Order a military unit into your own city; once beside it, it supports the garrison against attacks that round and later that turn. Melee units bought in a garrisoned city appear beside it and support automatically. Garrison and supporters share overflow damage and each fights back once per turn. Attacking a supporter cuts its support that round. If the garrison dies or leaves, the best-fit supporter replaces it (head-on garrison fights happen alone). Enemies can’t take a 0-health city while supporters remain. The order ends after two turns in a row in which the unit gives no support. Ranged fire against a garrisoned city does not count as support. Neither does a turn when attacks on the unit cut off all its support. Stop-on-block routes still ask for orders at once.</p>
      <p>Once a city starts a round at 0 health, attacks hit its garrison directly, and melee can walk into an ungarrisoned city. A garrison attacking out and winning leaves the city open behind it. Cities have 200 health and heal 20 per turn (10 turns empty to full) when undamaged and with no enemy military unit next to them.</p>
      <p data-testid="guide-bombard"><b>Bombardment.</b> On a 0-health ungarrisoned city, each ranged shot or air strike kills 1 population, down to 1. Hits earn no experience; banner ticks show remaining population. Any garrison takes hits first. Without Walls, an air strike killing the garrison with overflow also kills 1 population, as do later strikes that turn (refused at 1 population). Ranged shots wait until after movement to hit an entering enemy (friendly entry captures first), while air strikes land before movement.</p>
      <p>A city loses half its population the first time it falls in a War, but never drops below 1. A city its founder takes back keeps its people. It is occupied and makes nothing until Peace decides whose it is. A city of your own that you retake is yours at once, but resists for {CAPTURE_RESISTANCE_TURNS} turns and makes nothing until then.</p>
      <p data-testid="guide-elimination"><b>Elimination.</b> An empire is eliminated when it owns no city, even if it still has Settlers. Occupied cities still count as owned, so it falls when a Peace gives its last city away, or that city is razed, sacked or burned. Non-combat units, units in cities and units sharing a tile with an ally’s unit disband. Other military units turn barbarian, keeping health and promotions and raiding their nearest former city. When barbarians are off, every remaining unit disbands.</p>
      <p data-testid="guide-occupation-lock"><b>Occupation lock.</b> The unit that captures a city stays as its garrison: it cannot move, shoot, or disband, and it fortifies by itself (later units stepping in lock too). The city makes nothing, builds nothing and buys nothing. Both end as soon as you make Peace with the empire that owns the city. A padlock marks locked garrisons.</p>
      <p><b>Losing the garrison.</b> If combat kills an occupying garrison, replace it with your own military unit by movement’s end, or the city returns to its owner. Scouts and Archers count; teammates, civilians and aircraft don’t. Returning loses no population, but aircraft based there are lost.</p>
      <p data-testid="guide-freed-city"><b>Freeing a city.</b> Retaking an ally’s or teammate’s city returns it at once with all people and buildings and no capture reward. Your freeing unit may stay on guard in an ally’s city (once it leaves, no unit of yours can re-enter; your ally can swap with a neighbouring soldier). The guard leaves at once if an empire you’re at Peace with attacks, Open Borders is signed, or War begins with the owner while boxed in. If the Alliance ends, it walks out next turn. Teammates move freely.</p>
      <h3>Rest and make space</h3>
      <p>Units that neither move nor fight heal 10 health a turn (20 in own territory). {industry ? 'Penicillin helps resting land units heal 10 more in your territory and 5 more outside it.' : 'Replaceable Parts adds 5 outside your territory, and Mass Mobilisation adds 10 inside it.'} Stationary military units gain +3 fortification per turn (up to +6), cleared on move or attack, without leaving the order cycle.</p>
      <p>Skip (Space) skips one turn. Land military units Fortify (F), while civilians, Scouts and sea units Sleep (F). Damaged units Heal (H) until full health, waking with a notice (taking damage skips healing that turn). All three wake once when a new enemy military unit comes into sight within full movement range (team sight counts, not fog). Enemies already that close don’t re-wake them unless they leave and return. Heal also wakes if closed borders stop healing. Waiting ranged units don’t fire, any new order replaces rest, and un-ordered units stay put unless leaving closed land.</p>
      <p>Each tile holds one military and one civilian unit; teammates contesting the same tile both stop. A departing unit attacked on exit fights without fortification and finishes moving if it survives; a melee attacker takes its old tile. Each attack order is one attack, and blocked attackers stop instead of routing away.</p>
      <p>When non-at-War empires contest an empty tile, the higher total strength enters (adding teammates, reduced by wounds; civilians count 0). Equal strength is random. Units already on a tile are never pushed off.</p>
    </>;
    case 'victory': return <>
      <div className="guide-targets"><div><b>10</b><span>VP · one-empire team</span></div><div><b>20</b><span>VP · two-empire team</span></div><div><b>+10</b><span>target per extra teammate</span></div></div>
      <p>Open Rivals in the leader ribbon to see teams ranked by VP progress, treaties, Gold, army points, cities and Science per turn. Army points sum each military unit and aircraft’s strength squared divided by {RULES.armyStrengthReference}, scaled by health (red at {STRONG_ARMY_RATIO}× yours or more). Unmet empires show only VP unless at War (queued War hides identity; 0-VP unmet teams group by target and combat status). Select a met rival for Diplomacy, or open Charts for turn-by-turn graphs.{map3d && ' Switch back to Tactical to open Rivals.'}</p>
      <p>A strip marks any rival leading by {COALITION_LEAD} or more VP, holding 3 or more conquests, or close to winning (the leader). Joining enters the coalition against it. If others already fight it, <b>Declare War and join</b> declares War and offers each fighter without a pending offer an Alliance at usual cost. Otherwise you join next turn without War. The leader sees its coalition on its race panel.</p>
      <h3>The coalition</h3>
      <p>Joining a coalition is free and not an Alliance; AI empires join more readily as they fear the leader. The strip shows members and nearby pledged army points ({touch ? 'tap' : 'hover'} for breakdown; unmet members are omitted, and unmet leaders hide the total). Army points count in full within 8 tiles of a leader’s city, tapering to 0 at 16 tiles.</p>
      <p>Every able member declares War before movement when one of three things happens. Two or more members at War with or able to declare War on the leader together have as many army points near it as the leader has in all. The leader starts holding its victory target. Or the leader declares War on a member. If you join after the coalition has gone to War, you declare War when your next turn ends, if you can. If you’re still at Peace at the end of that turn, you leave the coalition. Members may make Peace and leave; coalitions dissolve when the target changes or empties.</p>
      <p>Teammates combine VP, checked each turn. Open Score ledger from the Victory race to see every team’s rank, target and scoring rules (unmet empires show as Unknown with VP only).</p>
      <h3>Winning · hold the target</h3>
      <p>A team wins by VP only after it <b>holds</b> its target at the end of {HOLD_TURNS} turns in a row. The first turn counts if the team has fought a rival. An alarm and countdown alert everyone; falling below target goes back to zero. The Score ledger shows permanent versus losable points. The game also ends when one team survives or at turn {RULES.defaultTurnLimit} (most VP wins among teams that have fought a rival).</p>
      <h3>Winning · fight a rival</h3>
      <p>A team that has never fought a rival cannot win. {FIGHT_RULE} One member’s battle counts for the team even if that member falls. Unopposed captures, freeing cities, razing, trades and Peace transfers don’t count.</p>
      <p>A lock marks teams that haven’t fought: they can’t start a VP hold, win by last capital or win on turn {RULES.defaultTurnLimit}. If none fought, or the lone survivor never fought, the game draws.</p>
      <h3>Winning · hold the last capital</h3>
      <p>The first city an empire founds is its original capital. A team <b>holds its own</b> while any member’s original capital remains owned by that team (occupied still counts). Peace transfers it, retaking restores it, and original capitals can’t be razed. A team that has fought a rival wins at turn end when it is the only team holding its own. Losing your capital still allows a VP win; if no team holds its own, play continues.</p>
      <MissionGuide />
      <h3>Original capitals · <Amount sign="+" n={1} unit="VP" /> each while it is yours</h3>
      <p>The first city an empire founds is its original capital. Keep a rival’s original capital at Peace for 1 VP while you hold it (occupied scores nothing; founders never score their own). Losing or having it occupied drops the VP that turn and can break a hold; retaking restores it. A star in the founder’s colour marks every original capital (hollow if you hold it); replacement capitals have no star and score nothing.{touch ? '' : ' Hover a starred city for the rule.'}</p>
      <h3>World wonders</h3>
      <GuideArtRow label="The nine world wonders" pieces={GREAT_WORK_PIECES} />
      <p>Each era unlocks one world wonder, adding its yield to its city:</p>
      <ul data-testid="guide-wonder-list">
        <li>Ancient: the <RefBuilding building="MaribDam" industry={industry} /> (<RefTech tech="Masonry" industry={industry} />, +1 Food).</li>
        <li>Classical: the <RefBuilding building="GreatLibrary" industry={industry} /> (<RefTech tech="Philosophy" industry={industry} />, +1 Science).</li>
        <li>Medieval: the <RefBuilding building="GrandCanal" industry={industry} /> (<RefTech tech="Guilds" industry={industry} />, +2 Gold, or +2 Food for the Inca).</li>
        <li>Renaissance: the <RefBuilding building="VenetianArsenal" industry={industry} /> (<RefTech tech={industry ? 'Metallurgy' : 'MilitaryEngineering'} industry={industry} label={industry ? 'Metallurgy' : 'Military Engineering'} />, +2 Production).</li>
        <li>Industrial: the <RefBuilding building="SuezCanal" industry={industry} /> (<RefTech tech="SteamPower" industry={industry} />, +2 Gold).</li>
        <li>Machine Age: the <RefBuilding building="HighlandParkFordPlant" industry={industry} /> (<RefTech tech="AssemblyLine" industry={industry} />, +3 Production).</li>
        <li>Electronic Age: <RefBuilding building="BletchleyPark" industry={industry} /> (<RefTech tech="Electronics" industry={industry} />, +3 Science).</li>
        <li>Modern: <RefBuilding building="KennedySpaceCenter" industry={industry} /> (<RefTech tech="GuidedMissiles" industry={industry} />, +3 Science).</li>
        <li>Future: <RefBuilding building="Fab18" industry={industry} /> (<RefTech tech="Robotics" industry={industry} />, +4 Production).</li>
      </ul>
        <p>The <RefBuilding building="GreatLibrary" industry={industry} /> needs a <RefBuilding building="Library" industry={industry} />, the <RefBuilding building="HighlandParkFordPlant" industry={industry} /> a <RefBuilding building="Factory" industry={industry} />, and the <RefBuilding building="SuezCanal" industry={industry} /> needs two owned <RefBuilding building="Bank" industry={industry} label="Banks" /> (built in one of them).</p>
        <p>Build a world wonder in its mission’s city with Production (Egypt: surplus Food) on an owned land tile within three tiles, replacing that tile’s yield and improvement. Its mission awards the VP, not the wonder itself.</p>
      <h3>Great deeds</h3>
      <p>Most peoples have one mission calling for a unique great deed, which must be done while that mission is active.</p>
      <p><b>Colonia Victrix (Rome):</b> found a city with a level {RULES.coloniaLevel} melee veteran within {RULES.coloniaBorderReach} tiles of rival (not teammate) land. Borders are judged on the founding turn; only one stands at once, and Settle rings valid sites in gilt.</p>
      <p><b>The Royal Tomb (Egypt):</b> {RULES.tombTurns} turns of work from the Victory race (G). While active, cities make no build progress and grow only from stored Food (finished builds still complete; Gold, Science, Gold purchases and starvation continue). Pause any time; if razed or sacked, start again.</p>
      <p><b><RefBuilding building="ImperialDiwan" industry={industry} label="The Imperial Diwan" /> (India):</b> build a <RefBuilding building="Market" people="India" industry={industry} label="Revenue Office" /> in every owned city to unlock it.</p>
      <p><b>Honour the Veterans (Sparta):</b> build an <RefBuilding building="Agoge" industry={industry} /> and retire {RULES.factionGoals.Sparta.target} veterans of level {RULES.spartaRetireLevel} or higher there (marked on the map); each leaves your army for good.</p>
      {!ruleSwitches?.peoples_test && <p><b>Raise the Warbands (Celts):</b> raise a warband camp (costing {RULES.celtsWarbandFeedGold} Gold a turn, {RULES.wildCooldownTurns}-turn cooldown) on the farthest free tile of each Celtic city with none. It raids rivals only, resists border dispersal, yields nothing, and pays rivals Gold if cleared.</p>}
      <p><b>Ruhr Foundries (Germany):</b> build a <RefBuilding building="Forge" people="Germany" industry={industry} label="Ruhr Foundry" /> in every owned city, with at least {RULES.factionGoals.Germany.target} cities.</p>
      <p><b><RefBuilding building="WallsOfConstantinople" industry={industry} label="The Walls of Constantinople" /> (Byzantium):</b> built only in your first capital ({BUILDING_STATS.WallsOfConstantinople.cost} Production, <RefTech tech="Engineering" industry={industry} />, can’t be bought). Replaces Walls and fires like them, with an era-scaling bar ({CONSTANTINOPLE_WALLS_HP[1]} Classical, {CONSTANTINOPLE_WALLS_HP[4]} Industrial, {CONSTANTINOPLE_WALLS_HP[8]} Future; damage stays on era-up).</p>
      <p>After {CONSTANTINOPLE_WALLS_QUIET_TURNS} quiet turns without a hit, it mends {CONSTANTINOPLE_WALLS_RECOVERY_PERCENT}% of full health per turn—even rebuilding from breach at {CONSTANTINOPLE_WALLS_RECOVERY_PERCENT}%. Capture destroys them.</p>
      <p><b>The Yam Network (Mongols):</b> build <RefBuilding building="YamRelayStation" industry={industry} label="Yam Relay Station" /> ({BUILDING_STATS.YamRelayStation.cost} Production or Gold) on an owned land tile within three tiles. It replaces the tile’s yield and improvement and lays roads to every city on the map (see <GuideLink section="combat" heading="Roads">Roads</GuideLink>). Capture transfers it; a Celtic sack destroys it.</p>
      <div className="guide-note">Your team score is the sum of its members’ scored missions and held rival original capitals. You lose points when you lose the city of a held mission or a held capital.</div>
      <h3>When the race ends</h3>
      <p>Tied same-turn holds break by higher VP, then population, then draw. Unfinished holds at the turn limit don’t win early: most VP among teams that have fought wins (ties draw). The last surviving team also wins, if it has fought a rival.</p>
    </>;
    case 'factions': return <>
      <p>Every faction is playable, with a rule it bends and a weakness that pays for it.</p>
      <p>Every team must fight a rival to win. You can build your strategy around trade or banking, but you still have to defend what you earn or fight for what you need. Defending your city counts as soon as either side takes damage. You don’t have to declare War first.</p>
      <p>Production and Gold figures below are the listed prices.</p>
      <div className="guide-heirs">
        {FACTIONS.map((faction) => {
          const info = FACTION_INFO[faction];
          return <section key={faction} className="guide-heir">
            <div className="guide-heir-head"><FactionSeal faction={faction} size={44} /><h3>{info.name}</h3></div>
            <blockquote>“{info.motto}”</blockquote>
            <p>{FACTION_SHEETS[faction].lore} <HistoryLink article={PEOPLE_HISTORY[faction]} /></p>
            {sheetPairs(faction, ruleSwitches).map((pair, i) => <Fragment key={i}>{pair.strength && <p><b>Strength:</b> <Amounts text={pair.strengthDetail ?? pair.strength} /></p>}{pair.price && <p><b>Price:</b> <Amounts text={pair.priceDetail ?? pair.price} /></p>}</Fragment>)}
            {/* A sheet whose pair lines already carry the piece's numbers and its comparison (Germany's Foundry) says them once. */}
            {info.unique && <p><Amounts text={FACTION_SHEETS[faction].piecePairs ? uniquePieceBare(faction, industry) : factionUnique(faction)} /></p>}
            {!FACTION_SHEETS[faction].piecePairs && comparedItems(faction).map((item) => {
              const c = pieceComparison(faction, item);
              return c && <p key={itemKey(item)} className="guide-piece-vs"><Amounts text={comparisonSentence(c)} /></p>;
            })}
            <MissionPeople faction={faction} />
          </section>;
        })}
      </div>
    </>;
    case 'history': return <>
      <p>What the things in the game were in real history, and what each one does here. Browse resources, technologies, buildings, units, peoples, cities and world wonders.</p>
      {MATERIALS.filter((kind) => industry || isStrategic(kind as Resource)).map((kind) => <HistoryArticle key={kind} article={RESOURCE_HISTORY[kind]!} icon={<Icon name={`resource-${kind.toLowerCase()}`} size={28} />}>
        <p><b>In the game.</b> {resourceInGame(kind, faction, industry, known)}</p>
      </HistoryArticle>)}
      {treeTechs(industry).filter((tech) => TECHNOLOGY_HISTORY[tech]).map((tech) => <HistoryArticle key={tech} article={TECHNOLOGY_HISTORY[tech]!}>
        <p><b>In the game.</b> {techInGame(tech, faction, industry, unlocks)}</p>
      </HistoryArticle>)}
      {buildingsWithHistory(industry).map((building) => <HistoryArticle key={building} article={BUILDING_HISTORY[building]!}>
        <p><b>In the game.</b> {buildingInGame(building, faction, industry)}</p>
      </HistoryArticle>)}
      {(Object.keys(UNIT_HISTORY) as UnitKind[]).map((unit) => <HistoryArticle key={unit} article={UNIT_HISTORY[unit]!}>
        <p><b>In the game.</b> {unitInGame(unit, faction, industry)}</p>
      </HistoryArticle>)}
      {(Object.keys(PEOPLE_HISTORY) as Faction[]).map(people => <PeopleReading key={people} people={people} />)}
      {namedPieces.filter(({ people, item }) => item.kind !== 'Unit' || item.unit === specialUnit(people)).map(({ name, people, item, article }) => <HistoryArticle key={name} article={article}>
        <p><b>In the game.</b> {FACTION_INFO[people].name}. {item.kind === 'Unit'
          ? <>{name} replaces the {UNIT_NAME[item.unit]}. {specialUnitEdge(people)}.</>
          : buildingInGame(item.building, people, industry)}</p>
      </HistoryArticle>)}
      {[...cityHistory].map(([name, article]) => <HistoryArticle key={name} article={article}>
        <p><b>In the game.</b> {name} is one of the city names for {FACTION_INFO[article.people].name}.</p>
      </HistoryArticle>)}
      {GREAT_WORKS.map(kind => <HistoryArticle key={kind} article={worldWonderHistory(kind)!}>
        <p><b>In the game.</b> {buildingInGame(kind, faction, industry)}</p>
      </HistoryArticle>)}
    </>;
    case 'controls': return <>
      <dl className="guide-definitions guide-controls">
        <div className="touch-only"><dt>Tap, then tap again</dt><dd>Select a unit, tap a destination for path and forecast, then tap again or Confirm.</dd></div>
        <div className="touch-only"><dt>Drag / pinch / double-tap</dt><dd>Pan with one finger, pinch to zoom, double-tap a selected unit or tile to zoom in.</dd></div>
        <div className="touch-only"><dt>Hold a tile</dt><dd>Open context actions. Use Select here to switch selection.</dd></div>
        <div className="touch-only"><dt>Tap a number / <InfoMark /> button</dt><dd>Read a breakdown without acting. Close or tap outside to dismiss.</dd></div>
        {touch && <>
          <div><dt>Research</dt><dd>Tap a technology to switch your path (queuing prerequisites), or + to add to your queue. Show details brings back the side panel.</dd></div>
          <div><dt>Cities</dt><dd>Sort your cities by column heading, or tap a city to open it. All columns adds Food, Science and strength when space allows.</dd></div>
          <div><dt>Next decision and End turn</dt><dd>Next decision steps through units, aircraft, idle cities and research, nearest first. End turn finishes or lists what waits.</dd></div>
        </>}
        {touch && <div><dt>Whole map button (under the minimap)</dt><dd>Show all explored land; tap Go back to return.{map3d && ' On 3D from the Industrial Age, Empire replaces it.'}</dd></div>}
        {touch && <div><dt>AI vs AI observer</dt><dd>Switch Seat 1 to AI in setup to watch an AI-only match. Use the playback bar to step, play/pause and switch between God view and empire views; the advisor stays off.</dd></div>}
        {/* Keys and the mouse: nothing here applies to a touch screen. */}
        {!touch && <>
        <div><dt>Click</dt><dd>Select a unit or city (click the same tile again to cycle; click the tile, not its banner).</dd></div>
        <div><dt>Right-click / drag from unit</dt><dd>Set destination or melee target for the selected unit.</dd></div>
        <div><dt>Shift+right-click</dt><dd>Add a route stop (unit waits if blocked). On trackpads, Shift plus two-finger click.</dd></div>
        <div><dt>Drag map / WASD / arrows</dt><dd>Pan the map. Scroll or pinch to zoom (trackpad pinch won’t zoom the page).</dd></div>
        {map3d && <div><dt>{altKeyName()}+drag</dt><dd>Turn and tilt the 3D map.</dd></div>}
        <div><dt>Ctrl+plus / Ctrl+minus</dt><dd>Zoom the page for larger text (Cmd on Mac).</dd></div>
        <div><dt>Space</dt><dd>Skip the selected unit or aircraft this turn (Fighters still guard). Plays or pauses in AI vs AI mode.</dd></div>
        <div><dt>AI vs AI observer</dt><dd><>Switch Seat 1 to AI in setup to watch an AI-only match. Playback bar steps turns; <kbd>Space</kbd> plays/pauses, <kbd>F</kbd> fits the map, <kbd>H</kbd> hides panels, 8× skips animations, Rec saves video, <kbd>C</kbd> opens Cities and <kbd>L</kbd> opens the Turn report. Switch God view or empire views from the bar or rivals list; the advisor stays off.</></dd></div>
        <div><dt>Ask, ⌘K or Ctrl+K</dt><dd>Opens the command bar in a game, or searches How to Play from the title screen. Ask opens a chat beside the advisor (or the command bar). Type a question, an action (end turn, save, fortify) or any name (city, unit, technology, setting, rule); use arrows, Enter and Escape.</dd></div>
        <div><dt>Tab / Shift+Tab</dt><dd>Move focus between controls. “Cities seen” in This Turn selects any known city.</dd></div>
        <div><dt>Research</dt><dd>Click a technology to switch your research path to it, with anything it needs queued ahead of it. Shift+click or click + to add it to your queue. Show details opens the side panel.</dd></div>
        <div><dt>E</dt><dd>Toggle Auto-explore (A badge) for a Scout or land military unit; manual orders take over.</dd></div>
        <div><dt>H</dt><dd>Heal the selected damaged unit or aircraft until full health (ground units also wake for new enemies or closed borders).</dd></div>
        <div><dt>B / F / R / U</dt><dd>Units: Found city / Fortify or Sleep / Ranged attack / Upgrade. Aircraft: S Strike, A Recon, R Rebase, H Heal, F Air superiority (Fighter) or Wait for target (Bomber). Space skips this turn.</dd></div>
        <div><dt>G</dt><dd>Use your people’s one-time action when available.</dd></div>
        <div><dt>V</dt><dd>Toggle Auto-fire for a ranged unit in your city.</dd></div>
        <div><dt>T</dt><dd>Open Research.</dd></div>
        <div><dt>Y</dt><dd>Toggle the Yields overlay over Default or Settle (remembered locally; city tiles unmarked).</dd></div>
        <div><dt>C</dt><dd>Open or close Cities: sort by heading, click a city to open, All columns for Food, Science and strength. Wonders and costly buildings name your fastest city.</dd></div>
        <div><dt>L</dt><dd>Toggle the Turn report; <kbd>[</kbd> and <kbd>]</kbd> (or ◀ ▶) browse the last 20 turns (▲ good, ▼ bad). Click combat lines to centre on the fight with an attack arrow.</dd></div>
        <div><dt>Return</dt><dd>Closes overlays (Turn report, Research, How to Play), then steps through units, aircraft, mission choices, idle cities and research, nearest first. When done, it closes side panels and ends the turn. Build advances; reopen via Cities (<kbd>C</kbd>) or Shift+click (+ Queue on touch) to stay open.</dd></div>
        <div><dt>Shift+Return</dt><dd>End turn or Ready (pick any required mission first; other decisions can be skipped).</dd></div>
        <div><dt>Backspace / Delete</dt><dd>Cancel the selected unit’s pending order.</dd></div>
        <div><dt>M</dt><dd>Toggle Whole map (same as the button under the minimap).{map3d && ' On 3D from the Industrial Age, toggles Empire view instead.'}</dd></div>
        <div><dt>N</dt><dd>Pins: click green tiles to pin planned city sites, or click pins to remove; N or Escape finishes.</dd></div>
        <div><dt>P</dt><dd>Ping a tile for your human teammate (Escape cancels).</dd></div>
        <div><dt>Shift+P</dt><dd>Pillage the enemy improvement under the selected military unit.</dd></div>
        <div><dt>Shift + X</dt><dd>Disband the selected unit.</dd></div>
        <div><dt>Escape</dt><dd>Close a panel, cancel targeting, deselect or return focus to the map.</dd></div>
        <div><dt>A / D</dt><dd>Accept or decline an open offer or call to arms.</dd></div>
        <div><dt>Z</dt><dd>Undo your last answer while its notice shows (Ctrl+Z or ⌘Z too); later cancel it in Diplomacy or This Turn.</dd></div>
        <div><dt>D (Declare War?)</dt><dd>Keep the Peace on the declaration screen (like Escape or Return); press its button to declare.</dd></div>
        <div><dt>?</dt><dd>Toggle How to Play (Escape also closes it).</dd></div>
        </>}
      </dl>
      {!touch && <p>Shortcuts work from the map or background; dialogs pause them except the turn report (first Return/Escape closes it, or skips playing fights). Each empire has its own colour; unmet empires are grey with dashed borders. On 2D, military units are square and civilians round.</p>}
      <h3>Save and resume</h3>
      <p>Local games autosave every turn, keeping the last 10 turns (watched AI vs AI games don’t overwrite your save). Continue loads your newest turn (or the previous one if damaged), keeping entered orders, and offers newer synced games when signed in. Resume returns to an open game. Starting a new game or opening a saved file asks before replacing your saved game.</p>
      <p>If a turn keeps crashing, Reload on the previous turn rolls Continue back one turn. Use Menu → Save to file and Load Game for file copies. Menu → Load an earlier turn rewinds local games (losing later turns; unavailable online or in AI vs AI). Menu → Exit to title pauses; Menu → End game (host only online) shows the final report while preserving any win.</p>
      <p>Online, the host’s tab holds the game (reloading keeps it; closing ends it unless saved). Hosts can Save to file and later Host a saved game so players rejoin their seats. Opening How to Play keeps your plans, though others can still end the turn.</p>
      {map3d && <><h3>The 3D map</h3>
        <p>To play on 2D, choose 2D beside Map view in Settings, or choose Low under Graphics quality in Settings for speed (both are remembered). You can turn on 3D unit squads (Beta) in Settings to draw soldiers and riders as squads that shrink when hurt. If 3D fails, the map goes back to 2D and says so.</p>
        <p>Unit banners use empire colours (grey for empires you haven’t met, and dark with a red edge for barbarians). Hurt units show a health bar, gold stitches show level, the right cloth shows orders or warnings, and a left padlock marks locked units.</p>
        <p>{touch ? 'The' : <>Hold {altKeyName()} and drag to turn or tilt the map. The</>} buttons under the minimap {touch ? 'turn the map and tilt it' : 'do the same'}; {tapLower} Reset view above them to reset.</p></>}
      <h3>Help when you need it</h3>
      <p>Open How to Play from the main menu{touch ? ' or Menu in a game' : <>, Menu in a game, or <kbd>?</kbd></>}. The advisor is on by default, suggesting one action at a time without issuing orders. Cards may offer a question button (such as “Why settle here?”), or {tapLower} the advisor’s face to ask questions beside it. When idle it waits behind the turn button, speaking up for War declarations, threatened cities or close victory races (at most once per 30 turns per warning). Its routine recommendations draw on a strong AI empire’s plan; other tips react to what is happening on your map. Not now moves to the next decision.</p>
      <p>Choose Only important tips (or change it in Settings) to keep the advisor small. It then speaks only for missed problems like starving cities or nearby enemies; Show all tips restores everything. After you repeat a routine step on 3 turns (moving, Fortify, Sleep, Skip, Auto-explore, End turn, Close Research), the advisor stops pointing at it. Show every step again in Settings resets this. It still advises on builds, research, cities, attacks and (once) the research queue.</p>
      <p>New-era advice shows once per era. Situational tips warn of war, wounded units, starving cities, stronger neighbours, missing resources, saved Gold (not Switzerland) and occupied garrisons. When cities are threatened, it suggests city support each turn. If the problem is still there, the same advice can come back later, with a longer wait each time. Got it or Not now dismisses a tip.</p>
      <p>If someone declares War on you in the first {EARLY_WAR_TURNS} turns, one card names your closest city and forecasts how long it holds against enemies within {EARLY_WAR_ENEMY_RANGE} tiles. It counts your military units within {EARLY_WAR_OWN_RANGE} tiles and suggests moves, a defender or Walls.</p>
      <h3>Fill the screen</h3>
      <p>Settings offers Full screen and Install Legatum (standalone window) where your browser supports them.</p>
    </>;
    case 'credits': return <Credits />;
  }
}

/** Art licence and the music and sound credits (app/public/audio/manifest.json). */
function Credits() {
  const zeroAd = (e: (typeof SOUND_MANIFEST)[number]) => e.license === 'CC-BY-SA-3.0' && e.author === 'Wildfire Games';
  const title = SOUND_MANIFEST.find((e) => e.file === 'music/atlas.m4a')!;
  const peopleMusic = SOUND_MANIFEST.filter((e) => e.file.startsWith('music/') && zeroAd(e));
  const by = (author: RegExp, license: string) => SOUND_MANIFEST.filter((e) => e.file.startsWith('music/') && e.license === license && author.test(e.author));
  const freecol = by(/Grenborgen/, 'CC-BY-4.0'), horizons = by(/Escher|Unknown Horizons/, 'CC-BY-SA-3.0'), warzone = by(/LupusMechanicus/, 'CC-BY-SA-3.0');
  const orchestral = SOUND_MANIFEST.filter((e) => e.file.startsWith('music/') && e.eras?.[0] === 6 && (e.license === 'Public-Domain' || e.license === 'CC0-1.0'));
  const aztec = SOUND_MANIFEST.filter((e) => e.file.startsWith('music/') && e.author === 'Alexandr Zhelanov');
  // CC BY asks for the author's name and a link to the licence.
  const credited = SOUND_MANIFEST.filter((e) => !e.file.startsWith('music/') && /^CC-BY-\d/.test(e.license))
    .filter((e, i, all) => all.findIndex((o) => o.attribution === e.attribution) === i);
  const ccBy = (license: string) => `https://creativecommons.org/licenses/by/${license.slice(-3)}/`;
  const packs = [...new Set(SOUND_MANIFEST.filter((e) => e.author === 'Kenney').map((e) => e.title.split(':')[0]))];
  // One line per credited sound: two stings cut from the same recording share one attribution.
  const others = SOUND_MANIFEST.filter((e) => !e.file.startsWith('music/') && e.license === 'CC0-1.0' && e.author !== 'Kenney')
    .filter((e, i, all) => all.findIndex((o) => o.attribution === e.attribution) === i);
  // CC BY-SA asks for the author's name, a link to the author and a link to the licence.
  const wildfire = <>0 A.D. by <a href="https://www.wildfiregames.com/" target="_blank" rel="noreferrer">Wildfire Games</a>, <a href="https://creativecommons.org/licenses/by-sa/3.0/" target="_blank" rel="noreferrer">CC BY-SA 3.0</a></>;
  return <>
    <h3>Artwork</h3>
    <p>Legatum’s original artwork, cinematics, writing and branding are All Rights Reserved (to the extent rights exist; see LICENSE-ART). The Niter, Oil, Silicon, Steel, Munitions and Machines resource medallions (and the Munitions Works unlock miniature) were generated with an OpenAI image model, selected and resized for the game. Their prompts and provenance are in the resource art README and asset provenance table.</p>
    {previewEnabled && <p>On the 3D map, the way units on foot walk, and the way the Spearman, Archer and Rifleman stand, are based on animations by <a href="https://quaternius.com/" target="_blank" rel="noreferrer">Quaternius</a> (CC0). The figures and their other movements were made for Legatum.</p>}
    {previewEnabled && <p>The 3D map’s War Elephant is adapted from “<a href="https://sketchfab.com/3d-models/elephant-e0755e38063b4de0b152be78c6da99b5" target="_blank" rel="noreferrer">Elephant</a>” by SDPM Esare, <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a>. Its shape, stance and colours were changed for Legatum.</p>}
    {previewEnabled && <p>The 3D map’s cattle are adapted from “<a href="https://sketchfab.com/3d-models/cow-99d333e3b4e4470a8d7d38436489c001" target="_blank" rel="noreferrer">Cow</a>” by Josué Boisvert, <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a>. Their shape, poses and colours were changed for Legatum.</p>}
    <h3>Music</h3>
    <p>{title.attribution}. The full piece plays on the title screen and during peaceful play; an intense excerpt plays during an empire war. <a href={title.source} target="_blank" rel="noreferrer">Source</a></p>
    <p>The peoples’ music and the war drums are from {wildfire}, edited for Legatum.</p>
    <ul className="guide-credit-tracks">{peopleMusic.map((e) => <li key={e.file}>{e.title}</li>)}</ul>
    <p>From the Renaissance on, and for the Aztecs, much of the music is by Alexander Zhelanov and Stian Grenborgen, from <a href="https://www.freecol.org/" target="_blank" rel="noreferrer">FreeCol</a>, <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a>, edited for Legatum.</p>
    <ul className="guide-credit-tracks">{freecol.map((e) => <li key={e.file}>{e.title}</li>)}</ul>
    <p>The Aztecs’ own music is by <a href="https://soundcloud.com/alexandr-zhelanov" target="_blank" rel="noreferrer">Alexandr Zhelanov</a>, edited for Legatum.</p>
    <ul className="guide-credit-tracks">{aztec.map((e) => <li key={e.file}>{e.title}, <a href={ccBy(e.license)} target="_blank" rel="noreferrer">CC BY {e.license.slice(-3)}</a>. <a href={e.source.split(' ')[0]} target="_blank" rel="noreferrer">Source</a></li>)}</ul>
    <p>More of the later music is by Tobias Escher and the <a href="https://unknown-horizons.org/" target="_blank" rel="noreferrer">Unknown Horizons</a> team, <a href="https://creativecommons.org/licenses/by-sa/3.0/" target="_blank" rel="noreferrer">CC BY-SA 3.0</a>, edited for Legatum.</p>
    <ul className="guide-credit-tracks">{horizons.map((e) => <li key={e.file}>{e.title}</li>)}</ul>
    <p>Machine Age and Electronic Age music uses Public Domain and CC0 orchestral recordings from <a href="https://musopen.org/" target="_blank" rel="noreferrer">Musopen</a> and the Peabody Symphony Orchestra (<a href="https://commons.wikimedia.org/" target="_blank" rel="noreferrer">Wikimedia Commons</a>), edited for Legatum.</p>
    <ul className="guide-credit-tracks">{orchestral.map((e) => <li key={e.file}>{e.title}, by {e.author}</li>)}</ul>
    <p>The music of the Modern and Future eras is by LupusMechanicus, from the <a href="https://wz2100.net/" target="_blank" rel="noreferrer">Warzone 2100</a> soundtracks, <a href="https://creativecommons.org/licenses/by-sa/3.0/" target="_blank" rel="noreferrer">CC BY-SA 3.0</a>, edited for Legatum.</p>
    <ul className="guide-credit-tracks">{warzone.map((e) => <li key={e.file}>{e.title}</li>)}</ul>
    <h3>Sound effects</h3>
    <ul>
      <li>Kenney (kenney.nl), CC0: {packs.join(', ')}.</li>
      {others.map((e) => <li key={e.file}>{e.attribution}.</li>)}
      {credited.map((e) => <li key={e.file}>“{e.title}” by {e.author} (freesound.org), <a href={ccBy(e.license)} target="_blank" rel="noreferrer">CC BY {e.license.slice(-3)}</a>, edited for Legatum. <a href={e.source.match(/https:\/\/freesound[^)]*/)?.[0]} target="_blank" rel="noreferrer">Source</a></li>)}
      <li>Battle sounds and the sounds of birds, wind and snow are from {wildfire}, edited for Legatum.</li>
    </ul>
    <p>Sounds were trimmed, loudness-matched and re-encoded. The edited 0 A.D., Unknown Horizons and Warzone 2100 music stays under CC BY-SA 3.0.</p>
    <details><summary>Full sound credits</summary><ul>{SOUND_MANIFEST.map((e) => <li key={e.file}>
      {e.title} — {e.attribution} ({e.license}). {/^https?:\/\//.test(e.source) ? <a href={e.source} target="_blank" rel="noreferrer">Source</a> : <span>{e.source}</span>}
    </li>)}</ul></details>
    <h3>Software and licence</h3>
    <p>Legatum’s code is public on GitHub under the PolyForm Noncommercial License 1.0.0 (free for personal and non-commercial use; commercial use requires a licence). The game is built on open-source software and bundles the Cormorant and Libre Franklin typefaces under the SIL Open Font License.</p>
    <OpenSourceLicences />
  </>;
}

/** Where a distributed build carries its licence notices (tools/release/third-party-licenses.mjs). */
const LICENCES_URL = `${import.meta.env.BASE_URL ?? './'}THIRD_PARTY_LICENSES.txt`;

/** The third-party licence notices, read when first opened: they are long, and only release builds carry them. */
function OpenSourceLicences() {
  const [text, setText] = useState<string | null>(null);
  const load = async () => {
    if (text !== null) return;
    try {
      const response = await fetch(LICENCES_URL);
      // A development server answers a missing file with the app's own page.
      const found = response.ok && (response.headers.get('content-type') ?? '').startsWith('text/plain');
      setText(found ? await response.text() : '');
    } catch {
      setText('');
    }
  };
  return <details className="guide-licences" onToggle={(e) => { if (e.currentTarget.open) void load(); }}>
    <summary>Open-source licences</summary>
    {text === null ? <p>Loading…</p>
      : text ? <pre tabIndex={0}>{text}</pre>
      : <p>This build does not carry the licence notices. They ship with the release builds and are listed in THIRD_PARTY_NOTICES.md in the source code.</p>}
  </details>;
}
