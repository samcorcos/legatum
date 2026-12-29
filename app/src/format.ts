import { thousands } from './score';
import { victorySuffix } from './victoryReason';
import { continuingWars } from './peaceScope';
import { treatyNoun } from './deals';
import { RESOURCE_INFO, fixClause, idleCountText, idleEntries, levyClause, levyUntil, withThe } from './resources';
import { WONDER_INFO, wonderBonusSentence } from './wonders';
import { diplomaticTeams, offerLabel } from './diplomacy';
import { COUNTERED } from './offerStatus';
import { ALLIANCE_SHARES, allianceTerms } from './treaties';
import { ruinText, TILE_BUY_LOST_NEXT, tileBuyLostReason } from './celebrate/moments';
import { STOP_REASON } from './automation';
// Turn report: events -> human-readable lines, grouped and filterable. Battles are explained
// with the numbers that decided them (pillar 5: no hidden math).
import { improvementName, improvementTitle } from './improvements';
import type { Breakdown, CityView, Event, Faction, Hex, MissionPrize, PlayerId, PlayerView, ProductionItem, Resource, TechId, UnitKind, UpkeepPreview } from './types';
import { techCardUnlocks, techUnlockSummary } from './ui/techCardUnlocks';
import { eraName } from './ui/eraResearch';
import { cardName, nextPriceLine } from './ageCards';
import { CITY_HEAL, CITY_HP, CONSTANTINOPLE_WALLS_RECOVERY_PERCENT, WALLS_REPAIR_PER_TURN, cityCanFire } from './combat';
import { ageName, BUILDING_NAME, UNIT_STATS, unitIconName, FACTION_GOAL, RULES, CAPTURE_RESISTANCE_TURNS, eraScaled, factionGoalTarget, UNIT_NAME, itemName, pluralUnit, techName, wallsUpgradeName, WALL_UPGRADE_BONUS_PERCENT, MAX_WALL_UPGRADES, wallLevelLabel, theName, isNoGoldPlayer, resourceRevealedBy } from './data';
import { isIndustryMode } from './industry';
import { newlyPayable, priceForVp } from './eraObjectives';
import { unseated } from './capitalMark';
import { bearing, empireIfMet, empireNameOf, empireOfPlayer, empireTitle, placeName, possessiveOf, UNKNOWN_EMPIRE, unmetFaction, unmetPlayer, unmetTeam } from './empires';
import { CAMP_CLEAR_GOLD, isBarbarian } from './barbarians';
import { STRENGTH_PERCENT, perkName, perkSummary } from './promotion';
import { distance, hexEq } from './hex';
import { releasedGarrison } from './releasedGarrison';
import { sakokuTarget } from './sakoku';
import { GOAL_CITY_ICON, GOAL_CITY_TITLE, goalCityKindOf } from './goalCities';
import { allocateCityDamage, cityHits, forceText, fromText, type CityStrikeAllocation } from './siege';
import { foundCityBlocker } from './settlement';
import { claimedTile, growthUnlocks } from './milestones';
import { eventIcon } from './reportIcons';
import { HOLD_TURNS, holdRule, turnsWord } from './victoryHold';
import { isAircraft, isDogfight, isFighter, readyNotice } from './airText';
import { wonderLostLine } from './wonderRace';
import { renameSeats } from './buyCity';
import { pluralName, pluralPeople, upperFirst, verbFor } from './plural';
import { missionText, prizeGiven } from './missions/catalog';
import { missionsOn } from './missions/model';

/** Core `MOVE_STOPPED_PREFIX`: the MoveBlocked reason that stops a move after repeated blocked turns. */
export const MOVE_STOPPED_PREFIX = 'move stopped after 2 blocked turns: ';
/** Core `movement::CITY_HELD`: a supporter of an attacked city stayed on its own tile while the garrison held. */
export const CITY_HELD_REASON = 'another of your units holds the city';
/** Core `FRIEND_BLOCK_PREFIX`: a step into a friend's tile that the friend did not leave; the rest names it. */
export const FRIEND_BLOCK_PREFIX = 'blocked by ';
/** Core `movement::ENEMIES_IN_THE_WAY`: an attacker held because going round the enemies in front of it would walk it away from its target. */
export const ENEMIES_IN_THE_WAY = 'enemies block the way to its target';
/** Core `PEACE_BLOCK_PREFIX`: a move onto a unit of a team at Peace; the rest names that unit. */
export const PEACE_BLOCK_PREFIX = 'at Peace: ';
/** Core's reason for a move onto a city of a team at Peace. */
export const PEACE_CITY_REASON = `${PEACE_BLOCK_PREFIX}foreign city occupied`;
/** Core `OUTMATCHED_PREFIX`: a stronger unit of a team not at War took the tile this unit also stepped onto; the rest names it and both strengths. */
export const OUTMATCHED_PREFIX = 'outmatched: ';

export type EventCategory = 'losses' | 'attack' | 'combat' | 'cities' | 'movement' | 'science' | 'victory' | 'economy' | 'orders' | 'diplomacy' | 'discoveries';

export const CATEGORY_LABEL: Record<EventCategory, string> = {
  losses: 'Losses',
  attack: 'Under attack',
  diplomacy: 'Diplomacy',
  discoveries: 'Discoveries',
  victory: 'Victory race',
  combat: 'Combat',
  cities: 'Cities',
  science: 'Research',
  economy: 'Economy',
  movement: 'Movement',
  orders: 'Orders',
};

export const CATEGORY_ORDER: EventCategory[] = ['losses', 'attack', 'diplomacy', 'victory', 'discoveries', 'combat', 'cities', 'science', 'economy', 'movement', 'orders'];

export interface ReportLine {
  category: EventCategory;
  text: string;
  /** Extra lines (battle math, reasons). */
  details: string[];
  at: Hex | null;
  /** Players this line concerns (for the Mine / Team / All filter). */
  players: PlayerId[];
  /** 0 = routine, 1 = notable, 2 = major. */
  weight: 0 | 1 | 2;
  /** From the viewer's side: bad (red), good (green) or neutral. Always shown with an icon too. */
  tone: Tone;
  openInboxTeam?: number;
  /** Opens Quick deals → Buy pre-filtered to this strategic resource (e.g. Find Oil). */
  findResource?: Resource;
  /** Opens the Deal Table pre-filled to renew an expiring strategic resource lease. */
  renewLease?: { from: PlayerId; resource: Resource; amount: number };
  /** Your own finished technology: clicking the line shows its unlock card again. */
  reopenTech?: TechId;
  /** Your own era-up: clicking the line shows the takeover again (`era` is the 1-based `EraEntered.era`). */
  reopenEra?: { era: number; first: boolean; age?: PlayerId };
  /** A World Age began: the line opens the score ledger, where its card is. */
  openLedger?: boolean;
  /** A team that reached its VP target: clicking the line shows the alarm card again. */
  reopenHold?: HoldCard;
  /** The other empire (team) a diplomacy line is about, for its color mark. */
  empire?: number;
  /**
   * Combat: where the attacker stood, as far as the viewer saw it ("from where?"). The report
   * draws an arrow from here to `at` when the line is clicked.
   */
  from?: Hex | null;
  /** Signed HP changes written in `text`, in order, each coloured from the viewer's side. */
  hp?: HpMark[];
  /** Optional player-authored literal prefix in `text` (e.g. a veteran unit name) that must not be rewritten by `<Amounts>`. */
  literalPrefix?: string;
  /** The line's own medallion icon; the report falls back to its category's. */
  icon?: string;
  /** A treaty line wears that treaty's emblem in place of the medallion (Open Borders, deals). */
  treaty?: 'OpenBorders';
  /** A newly earned promotion, shown with the same insignia as its unit. */
  promotion?: { level: number; faction?: Faction };
}

/** What the victory-hold card needs about one team's hold: the event's own numbers. */
export interface HoldCard { team: number; vp: number; target: number; turnsNeeded: number; /** True for the near-victory warning (two VP short) rather than a started countdown. */ near?: boolean }

export type Tone = 'good' | 'bad' | 'neutral';
/** A signed HP change as it appears in a line's text ("−35 HP"). */
interface HpMark {
  text: string;
  tone: Tone;
}

/** Names the formatter needs; built from the views before and after the turn. */
export interface ReportContext {
  me: PlayerId;
  /** The reader only watches (`watcherContext`): lines written to a unit's or city's own player name that player instead. */
  watching?: boolean;
  team: PlayerId[];
  playerName(id: PlayerId | null): string;
  playerFaction?(id: PlayerId): Faction | undefined;
  /** Mission trees: an Age has no card to open. */
  missions?: boolean;
  /** Industry (Beta) composable material chains mode. */
  industry?: boolean;
  /** The viewer uses no Gold (the Inca's Mit'a): rewards are paid as Food. */
  noGold?: boolean;
  /** An era's name from the core ("Consolidation"), for the era events. */
  eraName?(era: number): string | undefined;
  /** World Ages: the rule behind one of an Age's cards (undefined in a game without them). */
  ageCard?(era: number, slot: number): { kind: string; [field: string]: unknown } | undefined;
  /** The buildings and units your own finished technology unlocked, in your faction's names. */
  techUnlocks?(tech: TechId): string[];
  teamName?(team: number): string;
  teamId?: number;
  teamPlayers?(team: number): PlayerId[];
  /** The empire's name as everywhere else in the UI (`empireTitle`). */
  empireName?(team: number): string;
  /** True while the seat has met no empire of this people, though one plays. */
  unmetFaction?(faction: Faction): boolean;
  /** One player's empire as everywhere else in the UI (`empireOfPlayer`); falls back to `playerName`. */
  empireOf?(id: PlayerId): string;
  /** Rewrites raw player names inside core's text ("AI 3's Scout") the same way. */
  renamePlayers?(text: string): string;
  /** Rewrites every raw player name in a core reason to its empire ("War between AI 1 and AI 2"). */
  renameSeats?(text: string): string;
  /** Rewrites a leading raw player subject in core reasons ("Player 1 was eliminated"). */
  renameSubject?(text: string): string;
  /** A tile by the nearest known city ("2 tiles NE of Brasslock"), or null when none is near. */
  place?(hex: Hex): string | null;
  treatyKind?(id: number): 'Alliance' | null;
  /** Whether the viewer's team has an Alliance with this team (before or after the turn). */
  allied?(team: number): boolean;
  /** Wars still open after a pair signs Peace. */
  peaceContinuing?(a: number, b: number): [number, number][];
  events?: Event[];
  unitKind(id: number): UnitKind | null;
  /** The turn these events resolved (a War that starts in it was a surprise declaration, G20). */
  turn?: number;
  /** Whether the viewer knows a barbarian camp on this tile. */
  campAt?(hex: Hex): boolean;
  /** Where the viewer last saw one of its units (before or after the turn), for naming it by place. */
  unitPos?(id: number): Hex | null;
  cityName(id: number): string;
  cityPos(id: number): Hex | null;
  /** The empire that founded a known city (`CityView::founder`), when known. */
  cityFounder?(id: number): PlayerId | null;
  /** The name of the viewer's own city on this tile after the turn, or null: a move into it was support. */
  ownCityAt?(hex: Hex): string | null;
  /** A city's HP at the start of the turn that resolved, when the view before it is known. */
  cityHpBefore?(id: number): number | null;
  /** A city's Walls HP at the start of the turn that resolved, when the view before it is known. */
  cityWallsBefore?(id: number): number | null;
  /** A unit's HP at the start of the turn that resolved, when the view before it is known. */
  unitHpBefore?(id: number): number | null;
  /** A city's Walls level before and after the turn that resolved, when the views are known. */
  cityWallsLevel?(id: number, when: 'before' | 'after'): number | null;
  /** A city's Walls upgrade count (0..5) before and after the turn that resolved, when the views are known. */
  cityWallsUpgrades?(id: number, when: 'before' | 'after'): number | null;
  /** A known city's tile by its name, for core reasons that name the city ("Hymnal can no longer…"). */
  cityNamed?(name: string): Hex | null;
  /** Where one of your idle buildings or units short of this resource is (the first in the supply's list), for "Show on map". */
  idleSupplyAt?(resource: Resource): Hex | null;
  /** A unit's or aircraft's kind in the view before the turn that resolved (an upgrade's source), when known. */
  unitKindBefore?(id: number): UnitKind | null;
  /** Names of the idle users, including aircraft in hangars, for the shortage report. */
  idleSupplyNames?(resource: Resource): string[];
  /** While your Levy takes this resource, the turn it stops (the shortage report blames the Levy, not a missing deposit). */
  levyUntil?(resource: Resource): number | null;
  /** What a city's new population unlocked ("Settler"), from the post-turn view's forecasts. */
  growthUnlocks?(city: number, population: number): string | null;
  /** Whether the viewer's Machines supply in Industry is limited by Oil (gates the Find Oil action on MachinesShortage). */
  oilLimitedForMachines?: boolean;
  /** A claimed border tile's terrain and yields as its owner works it, when the viewer knows it. */
  claimedTile?(tile: Hex, owner: PlayerId): { terrain: string; yields: string | null } | null;
}

export function contextFromViews(before: PlayerView | null, after: PlayerView): ReportContext {
  const players = new Map(after.players.map((p) => [p.id, p]));
  const units = new Map<number, UnitKind>();
  const unitPos = new Map<number, Hex>();
  const cities = new Map<number, { name: string; pos: Hex }>();
  const treaties = new Map<number, 'Alliance'>();
  for (const v of [before, after]) {
    if (!v) continue;
    for (const u of v.units) { units.set(u.id, u.kind); unitPos.set(u.id, u.pos); }
    for (const a of v.aircraft ?? []) units.set(a.id, a.kind);
    for (const c of v.cities) cities.set(c.id, { name: c.name, pos: c.pos });
    for (const r of v.diplomacy?.relations ?? []) {
      if (r.security && r.state === 'Alliance') treaties.set(r.security.id, r.state);
    }
  }
  const kindsBefore = new Map<number, UnitKind>();
  for (const u of before?.units ?? []) kindsBefore.set(u.id, u.kind);
  for (const a of before?.aircraft ?? []) kindsBefore.set(a.id, a.kind);
  const team = after.players.filter((p) => p.team === after.team).map((p) => p.id);
  return {
    me: after.me,
    unitKindBefore: (id) => kindsBefore.get(id) ?? null,
    // An unmet empire's faction stays hidden: its units and buildings take their generic names.
    missions: missionsOn(after),
    industry: isIndustryMode(after),
    oilLimitedForMachines: (() => {
      const ind = after.industry;
      if (!ind) return undefined;
      const oil = after.supply?.find((s) => s.resource === 'Oil');
      const oilSupplied = oil?.revealed ? (typeof oil.supplied === 'number' ? oil.supplied : oil.supplied.total) : 0;
      const oilSupply = ind.oil_available ?? oilSupplied;
      const factories = ind.factory_cities?.length ?? 0;
      const steelAvail = ind.steel_for_machines ?? ind.steel_supply;
      return oilSupply === 0 || (factories > 0 && oilSupply < factories && oilSupply <= steelAvail);
    })(),
    playerFaction: (id) => (unmetPlayer(after, id) ? undefined : players.get(id)?.faction),
    unmetFaction: (faction) => unmetFaction(after, faction),
    noGold: isNoGoldPlayer(after),
    eraName: (era) => after.eras?.find((x) => x.era === era)?.name,
    ageCard: (era, slot) => after.eras?.find((x) => x.era === era)?.objectives.find((o) => o.slot === slot)?.objective,
    techUnlocks: (tech) => techCardUnlocks(after.research, tech, players.get(after.me)?.faction ?? 'India').filter((u) => u.kind !== 'Effect').map(techUnlockSummary),
    team,
    teamId: after.team,
    teamPlayers: (team) => after.players.filter((p) => p.team === team).map((p) => p.id),
    // An empire this seat has not met is "an unknown empire" in every line, as in Civ (`unmetTeam`).
    empireName: (team) => (unmetTeam(after, team) ? UNKNOWN_EMPIRE : empireTitle(after, team)),
    treatyKind: (id) => treaties.get(id) ?? null,
    ownCityAt: (hex) => after.cities.find((c) => c.owner === after.me && hexEq(c.pos, hex))?.name ?? null,
    allied: (t) => [before, after].some((v) => v?.diplomacy?.relations.some((r) =>
      r.state === 'Alliance' && ((r.a === after.team && r.b === t) || (r.b === after.team && r.a === t)))),
    peaceContinuing: (a, b) => continuingWars(after, a, b)
      .map((r): [number, number] => [r.a, r.b]),
    teamName: (team) => (team === after.team ? 'you' : unmetTeam(after, team) ? UNKNOWN_EMPIRE : empireTitle(after, team)),
    playerName: (id) => (id === null ? 'nobody' : isBarbarian(id) ? 'Barbarians' : unmetPlayer(after, id) ? UNKNOWN_EMPIRE : (players.get(id)?.name ?? `Empire ${id}`)),
    empireOf: (id) => (isBarbarian(id) ? 'Barbarians' : unmetPlayer(after, id) ? UNKNOWN_EMPIRE : empireOfPlayer(after, id)),
    renamePlayers: (text) => renamePlayers(after, text),
    renameSubject: (text) => renameSubject(after, text),
    renameSeats: (text) => renameSeats(after, text),
    place: (hex) => placeName(after, hex, Infinity),
    unitKind: (id) => units.get(id) ?? null,
    turn: before?.turn ?? after.turn - 1,
    campAt: (hex) => [before, after].some((v) => v?.barbarian_camps?.some((c) => hexEq(c.pos, hex))),
    unitPos: (id) => unitPos.get(id) ?? null,
    cityName: (id) => cities.get(id)?.name ?? `a city`,
    cityPos: (id) => cities.get(id)?.pos ?? null,
    cityFounder: (id) => (after.cities.find((c) => c.id === id) ?? before?.cities.find((c) => c.id === id))?.founder ?? null,
    cityHpBefore: (id) => before?.cities.find((c) => c.id === id)?.hp ?? null,
    cityWallsBefore: (id) => {
      const c = before?.cities.find((x) => x.id === id);
      return c && c.visible !== false ? (c.walls_hp ?? 0) : null;
    },
    unitHpBefore: (id) => before?.units.find((u) => u.id === id)?.hp ?? null,
    cityWallsLevel: (id, when) => {
      const c = (when === 'before' ? before : after)?.cities.find((x) => x.id === id);
      return c ? c.walls_level ?? Number(c.walls) : null;
    },
    cityWallsUpgrades: (id, when) => {
      const c = (when === 'before' ? before : after)?.cities.find((x) => x.id === id);
      return c ? c.walls_upgrades ?? 0 : null;
    },
    cityNamed: (name) => [...cities.values()].find((c) => c.name === name)?.pos ?? null,
    idleSupplyAt: (resource) => {
      const supply = after.supply?.find((x) => x.resource === resource);
      return supply ? idleEntries(after, supply).find((x) => x.hex)?.hex ?? null : null;
    },
    idleSupplyNames: (resource) => {
      const supply = after.supply?.find((x) => x.resource === resource);
      return supply ? idleEntries(after, supply).map((x) => x.label) : [];
    },
    levyUntil: (resource) => {
      const supply = after.supply?.find((x) => x.resource === resource);
      return supply ? levyUntil(after, supply) : null;
    },
    growthUnlocks: (city, population) => growthUnlocks(after, city, population),
    claimedTile: (tile, owner) => claimedTile(after, tile, players.get(owner)?.faction),
  };
}

/** The same names for someone who only watches: they own nothing and take no side, so every empire goes by its name. */
export function watcherContext(before: PlayerView | null, after: PlayerView): ReportContext {
  const ctx = contextFromViews(before, after);
  const reader = unseated(after);
  return {
    ...ctx, watching: true, me: reader.me, team: [], teamId: reader.team, noGold: false, teamName: ctx.empireName,
    allied: () => false, ownCityAt: () => null,
    renamePlayers: (text) => renamePlayers(reader, text, empireOfPlayer), renameSubject: (text) => renameSubject(reader, text, empireOfPlayer),
  };
}

export function formatBreakdown(b: Breakdown): string {
  // A true minus for a negative total (a wounded Scout can fight at -1).
  const total = b.total < 0 ? `−${Math.abs(b.total)}` : String(b.total);
  if (!b.parts.length) return total;
  const parts = b.parts.map(([l, v], i) => (i === 0 ? `${l} ${v}` : `${l} ${v >= 0 ? '+' : '−'}${Math.abs(v)}`));
  return `${total} (${parts.join(', ')})`;
}

/** "Rome is", "Mongols are": the verb after an empire's name. */
const isOrAre = (name: string) => (pluralName(name) ? 'are' : 'is');
/** A player as a sentence names them: "You", or their empire ("the Celts", "Sparta"), never a raw seat name. */
const who = (ctx: ReportContext, id: PlayerId | null) =>
  id === null ? 'nobody' : id === ctx.me ? 'You' : withThe(ctx.empireOf?.(id) ?? ctx.playerName(id));
/** The same, as an object ("from you"). */
const whom = (ctx: ReportContext, id: PlayerId | null) => (id === ctx.me ? 'you' : who(ctx, id));
const possessive = (ctx: ReportContext, id: PlayerId) => (isBarbarian(id) ? 'Barbarian' : id === ctx.me ? 'Your' : possessiveOf(who(ctx, id)));
const cap = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
/** A line that opens with an empire's name starts with a capital: "The Celts", "An unknown empire". */
const capEmpire = (text: string) => (/^an unknown empire/.test(text) || (text.startsWith('the ') && pluralPeople(text)) ? cap(text) : text);
/** Where it happened, by the nearest known city, or the map target when none is known. */
const at = (ctx: ReportContext, hex: Hex) => {
  const place = ctx.place?.(hex);
  return place ? (place.includes(' of ') ? place : `at ${place}`) : 'at this tile';
};
/** The tile itself, as something to enter: "Bern", "the tile 2 tiles W of Bern". */
const location = (ctx: ReportContext, hex: Hex) => {
  const place = ctx.place?.(hex) ?? 'this tile';
  return place.includes(' of ') ? `the tile ${place}` : place;
};
const escapeRegExp = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Core writes unit owners by player name ("blocked by AI 3's Scout"); say "your" or the empire instead. */
function renamePlayers(view: PlayerView, text: string, nameOf = empireIfMet): string {
  return [...view.players].sort((a, b) => b.name.length - a.name.length).reduce((out, p) => out.replace(
    new RegExp(`(^|[^\\w])${escapeRegExp(p.name)}'s `, 'g'),
    (_, before: string) => `${before}${p.id === view.me ? 'your' : possessiveOf(withThe(nameOf(view, p.id)))} `,
  ), text);
}

/** Use the viewer's empire names only when a core reason's subject uniquely identifies a player. */
function renameSubject(view: PlayerView, text: string, nameOf = empireIfMet): string {
  for (const p of [...view.players].sort((a, b) => b.name.length - a.name.length)) {
    const subject = new RegExp(`^${escapeRegExp(p.name)} (was|were|could not|brought|took) `);
    if (!subject.test(text)) continue;
    if (view.players.filter((other) => other.name === p.name).length !== 1) return text;
    const name = p.id === view.me ? 'you' : withThe(nameOf(view, p.id));
    return text.replace(subject, (_, verb: string) => `${name} ${verb === 'was' && (name === 'you' || pluralPeople(name)) ? 'were' : verb} `);
  }
  return text;
}

function unitName(ctx: ReportContext, id: number, owner: PlayerId, kind?: UnitKind | null) {
  const k = kind ?? ctx.unitKind(id);
  return k ? itemName({ kind: 'Unit', unit: k }, ctx.playerFaction?.(owner)) : 'unit';
}

function unitLabel(ctx: ReportContext, id: number, owner: PlayerId, kind?: UnitKind | null) {
  return `${possessive(ctx, owner)} ${unitName(ctx, id, owner, kind)}`;
}

function line(
  category: EventCategory,
  text: string,
  opts: Partial<Omit<ReportLine, 'category' | 'text'>> = {},
): ReportLine {
  // A player-authored literal prefix (e.g. a veteran unit name) stays as written.
  const displayText = opts.literalPrefix ? text : capEmpire(text);
  return { category, text: displayText, details: [], at: null, players: [], weight: 0, tone: 'neutral', ...opts };
}

/** Detail for pursuit lines: attack orders last one turn (G18). */
const ONE_TURN_ATTACK = 'An attack order lasts one turn and makes one attack. Order it again to attack next turn.';

/** Where a battle happened, naming a known barbarian camp on the tile. */
function battleWhere(ctx: ReportContext, hex: Hex): string {
  if (!ctx.campAt?.(hex)) return at(ctx, hex);
  const place = ctx.place?.(hex);
  return place ? `at the camp ${place.includes(' of ') ? place : `near ${place}`}` : 'at this camp';
}

/** Where a fight was, after its target's name. A city's name already says it: never "your city Tara at Tara". */
function targetWhere(ctx: ReportContext, target: Battle['defender'], hex: Hex): string {
  const where = battleWhere(ctx, hex);
  return target.kind === 'City' && where === `at ${ctx.cityName(target.city)}` ? '' : ` ${where}`;
}

type Battle = Extract<Event, { type: 'Battle' }>;
type Mine = (p: PlayerId) => boolean;

/** A city owner's name for its Walls in report lines ("Alpine Redoubt"; #2183). */
const wallsOf = (ctx: ReportContext, owner: PlayerId): string => itemName({ kind: 'Building', building: 'Walls' }, ctx.playerFaction?.(owner));

/** A signed HP loss as written in a line ("−35 health"): bad when it is the viewer's, good when the viewer dealt it. */
function hpLoss(amount: number, owner: PlayerId, other: PlayerId, mine: Mine): HpMark {
  return { text: `−${amount} health`, tone: mine(owner) ? 'bad' : mine(other) ? 'good' : 'neutral' };
}

/** A signed Walls loss as written in a line ("−10 Walls", "−10 Alpine Redoubt"): bad when it is the viewer's, good when the viewer dealt it. */
function wallsLoss(amount: number, owner: PlayerId, other: PlayerId, mine: Mine, walls = 'Walls'): HpMark {
  return { text: `−${amount} ${walls}`, tone: mine(owner) ? 'bad' : mine(other) ? 'good' : 'neutral' };
}

/**
 * Allocates a city battle's `damage_to_defender` into Walls vs city health vs past-zero carry
 * via the shared `allocateCityDamage` routine in `siege.ts`.
 */
function cityBattleAllocation(e: Battle, ctx: ReportContext): { splitKnown: boolean; strike: CityStrikeAllocation } | null {
  if (e.defender.kind !== 'City' || e.damage_to_defender <= 0) return null;
  const cityId = e.defender.city;
  const cityBattles = (ctx.events ?? [e]).filter((x): x is Battle =>
    x.type === 'Battle' && x.defender.kind === 'City' && x.defender.city === cityId
    && typeof x.attacker === 'number' && x.damage_to_defender > 0);
  const idx = cityBattles.indexOf(e);
  const list = idx >= 0 ? cityBattles : [e];
  const alloc = allocateCityDamage(
    list.map((x) => x.damage_to_defender),
    Math.min(...list.map((x) => x.defender_hp_after)),
    ctx.cityHpBefore?.(cityId) ?? null,
    ctx.cityWallsBefore?.(cityId) ?? null,
  );
  return { splitKnown: alloc.splitKnown, strike: alloc.strikes[idx >= 0 ? idx : 0] };
}

/**
 * "From where?": the attacker's tile relative to its target ("from 2 tiles NE"). A city is named
 * by the line itself. An enemy that fired from tiles the viewer never saw is "out of sight".
 */
function battleFrom(e: Battle, mine: Mine): string {
  if (typeof e.attacker !== 'number') return '';
  if (!e.attacker_at) return mine(e.attacker_owner) ? '' : ' from out of sight';
  const n = distance(e.at, e.attacker_at);
  return n === 0 ? '' : ` from ${n} tile${n === 1 ? '' : 's'} ${bearing(e.at, e.attacker_at)}`;
}

/**
 * A battle from the viewer's side. Your attack that hurt or killed is good; your unit or city hurt
 * is bad; a death decides it whoever started; in a meeting both were moving, so the bigger loss
 * decides. Other empires' battles are neutral.
 */
/** Melee battles grouped by defender, kept only where several attackers hit it this turn (split counterattack). */
function combinedAssaults(events: Event[]): Map<string, Battle[]> {
  const groups = new Map<string, Battle[]>();
  for (const e of events) if (e.type === 'Battle' && !e.ranged && !e.meeting && typeof e.attacker === 'number') {
    const key = assaultKey(e.defender);
    groups.set(key, [...(groups.get(key) ?? []), e]);
  }
  for (const [key, group] of groups) if (group.length < 2) groups.delete(key);
  return groups;
}
/** Ranged battles grouped by defender, kept only for simultaneous multi-attacker volleys (distinct attackers sharing final defender HP). */
function rangedVolleys(events: Event[]): Map<string, Battle[]> {
  const groups = new Map<string, Battle[]>();
  for (const e of events) if (e.type === 'Battle' && e.ranged && typeof e.attacker === 'number') {
    const key = assaultKey(e.defender);
    groups.set(key, [...(groups.get(key) ?? []), e]);
  }
  for (const [key, group] of groups) {
    const distinctAttackers = new Set(group.map((b) => b.attacker)).size;
    if (distinctAttackers < 2 || group.some((b) => b.defender_hp_after !== group[0].defender_hp_after)) {
      groups.delete(key);
    }
  }
  return groups;
}
const assaultKey = (d: Battle['defender']) => (d.kind === 'City' ? `City:${d.city}` : `Unit:${d.unit}`);

/** "your 3 Spartan Hoplites", "Switzerland' 2 Spearmen and Pikeman": who joined a combined assault. */
function assaultForce(ctx: ReportContext, fights: Battle[]): string {
  const counts = new Map<string, number>();
  for (const b of fights) {
    const name = b.air_strike && !ctx.unitKind(b.attacker as number)
      ? 'air strike'
      : unitName(ctx, b.attacker as number, b.attacker_owner);
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const parts = [...counts].map(([name, n]) => (n === 1 ? name : name === 'air strike' ? `${n} air strikes` : `${n} ${pluralUnit(name)}`));
  const kinds = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`;
  const owners = new Set(fights.map((b) => b.attacker_owner));
  const owner = owners.size === 1 ? fights[0].attacker_owner : null;
  const whose = owner === null ? '' : owner === ctx.me ? 'your ' : isBarbarian(owner) ? 'barbarian ' : `${possessiveOf(who(ctx, owner))} `;
  return `${whose}${kinds}`;
}

/** "−7 each", or "−8, −7, −7" when the strongest took the remainder. */
function counterSplit(fights: Battle[]): string {
  const taken = fights.map((b) => b.damage_to_attacker).sort((a, b) => b - a);
  return taken.every((n) => n === taken[0]) ? `−${taken[0]} each` : taken.map((n) => `−${n}`).join(', ');
}

function battleTone(e: Battle, mine: Mine): Tone {
  const atkMine = mine(e.attacker_owner), defMine = mine(e.defender.owner);
  if (atkMine === defMine) return 'neutral';
  const [mineHp, theirHp] = atkMine ? [e.attacker_hp_after, e.defender_hp_after] : [e.defender_hp_after, e.attacker_hp_after];
  if (mineHp <= 0) return 'bad';
  if (theirHp <= 0) return 'good';
  if (e.meeting) {
    const [lost, dealt] = atkMine ? [e.damage_to_attacker, e.damage_to_defender] : [e.damage_to_defender, e.damage_to_attacker];
    return dealt >= lost ? 'good' : 'bad';
  }
  return atkMine ? 'good' : 'bad';
}

/** How a city's automatic shot works, for its report line and the forecast. */
export const CITY_STRIKE_RULE = 'Once a turn, before anyone moves, each walled city fires at the enemy military unit with the least health within 2 tiles.';

/** How a city's HP comes back, for its health tooltip, the Guide and the attack forecast. */
/** The rule behind a city's strength number, with the walls it has (one wording for the city panel and the Cities overview). */
export function cityStrengthRule(city: Pick<CityView, 'walls'>, faction?: Faction, era = 0): string {
  const at = (design: number) => eraScaled(design, era);
  // The owner's own name for its Walls in every sentence ("+ 10 Castrum", "the Castrum bonus"; #2183).
  const walls = itemName({ kind: 'Building', building: 'Walls' }, faction);
  return `City strength: ${at(10)} + ${at(2)} × population${city.walls ? ` + ${at(wallsStrength(faction))} ${walls}` : ''}, less damage. These numbers grow with its owner's era.`;
}
/** The design-era strength a city's Walls add: Switzerland's Alpine Redoubt 15, every other Walls 10. */
const wallsStrength = (faction?: Faction): number => (faction === 'Switzerland' ? 15 : 10);
/**
 * The phone city page's defence tip, board-game short (#2183): the Walls bar under its owner's name, where hits land,
 * strength and healing. "Hits land on the Alpine Redoubt first. The city heals 20 health a turn, unless an enemy is next to it or
 * hit it." The strength sum, the Walls level and the carry-over to the garrison are in the Guide.
 */
export function cityDefenceTip(city: CityView, faction?: Faction): string {
  const walls = itemName({ kind: 'Building', building: 'Walls' }, faction);
  const bar = (city.walls_max_hp ?? 0) > 0 ? `Hits land on the ${walls} first. ` : '';
  return `${bar}The city heals ${CITY_HEAL} health a turn, unless an enemy is next to it or hit it.`;
}

export const CITY_HEAL_RULE = `A city regains ${CITY_HEAL} health at the end of each turn, unless it took damage that turn or an enemy military unit is next to it. Empty to full takes ${CITY_HP / CITY_HEAL} turns.`;
/**
 * The Walls tip's rule and live repair status: at most two short sentences, so the tip with its level line stays
 * within three (plain-language review of #2103). How repair works lives in the Guide.
 */
export function wallsBarRule(city?: CityView, walls = 'Walls'): string {
  // A damaged city's live repair status replaces the rule, so the tip stays at two sentences
  // with the level line in front (#2103); the Guide and the Walls build card keep the rule.
  // It follows the level line, which names the bar ("Alpine Redoubt 100 of 120 (…). Hits land on it first."); `walls`
  // is the owner's name for them, so the pronoun agrees.
  return wallsRepairStatus(city) ?? `Hits land on ${walls === 'Walls' ? 'them' : 'it'} first.`;
}
function wallsRepairStatus(city?: CityView): string | null {
  const constantinople = Boolean(city?.constantinople_walls);
  const d = city?.detail;
  const breachedConstantinople = constantinople && (city?.walls_max_hp ?? 0) === 0;
  const damaged = city && (city.walls_max_hp ?? 0) > 0 && (city.walls_hp ?? 0) < (city.walls_max_hp ?? 0);
  if (!city || !d || (!damaged && !breachedConstantinople)) return null;
  if (d.walls_repair_blocked) return 'Repair paused: an enemy military unit is next to the city.';
  if (d.walls_repair_in === 0) {
    if (breachedConstantinople) return `Rebuilding at ${CONSTANTINOPLE_WALLS_RECOVERY_PERCENT}% this turn.`;
    const rate = constantinople
      ? Math.floor(((city.walls_max_hp ?? 0) * CONSTANTINOPLE_WALLS_RECOVERY_PERCENT) / 100)
      : WALLS_REPAIR_PER_TURN;
    return `${constantinople ? 'Mending' : 'Repairing'} +${rate} a turn.`;
  }
  if (typeof d.walls_repair_in === 'number' && d.walls_repair_in > 0) {
    const verb = breachedConstantinople ? 'Rebuild' : 'Repair';
    return `${verb} starts ${d.walls_repair_in === 1 ? 'next turn' : `in ${d.walls_repair_in} turns`}.`;
  }
  return null;
}
/**
 * The Walls tip's first sentence, bar first: "Walls 130 of 180 (level II, 2 of 5 upgrades)." The level and upgrades
 * qualify the number in brackets, never "qualifier: number" (UI review of PR 2118). `walls` is the faction's name for
 * them (Rome's "Castrum"). Empty without a standing Walls bar.
 */
export function wallsBarLine(city: Pick<CityView, 'walls' | 'walls_level' | 'walls_upgrades' | 'walls_hp' | 'walls_max_hp'>, walls = 'Walls'): string {
  if ((city.walls_max_hp ?? 0) <= 0) return '';
  const bar = `${walls} ${city.walls_hp ?? 0} of ${city.walls_max_hp}`;
  if (!city.walls) return `${bar}.`;
  const level = wallLevelLabel(Math.max(1, city.walls_level ?? 1));
  const n = Math.min(city.walls_upgrades ?? 0, MAX_WALL_UPGRADES);
  return `${bar} (level ${level}, ${n} of ${MAX_WALL_UPGRADES} upgrades).`;
}
export const WALLS_UNDER_ATTACK_NOTE = "Not while the city is under attack. The build waits.";

/**
 * Your own damaged city's healing, for the city card: how much it regains and how soon it is
 * full, or why it will not heal this turn (core `CityDetail.heal_blocked`). Null at full HP or
 * without detail (a rival's city shows only the rule).
 */
export function cityHealStatus(city: CityView): { blocked: boolean; text: string } | null {
  const d = city.detail;
  if (!d || city.hp >= city.max_hp) return null;
  if (d.heal_blocked) return { blocked: true, text: 'Not healing: an enemy military unit is next to it' };
  const turns = d.turns_to_heal ?? Math.ceil((city.max_hp - city.hp) / CITY_HEAL);
  return { blocked: false, text: `Heals +${CITY_HEAL} a turn · full ${turns <= 1 ? 'next turn' : `in ${turns} turns`}` };
}

/**
 * Whether a known city fires (core `forecast::city_fires`: Walls and health left), in words for the
 * city panel, tile card and attack forecast.
 */
export function cityFireStatus(view: PlayerView, city: CityView): { fires: boolean; text: string } {
  // Before you meet its owner, the city's Walls go by their plain name and its people's own rule stays unsaid.
  const faction = unmetPlayer(view, city.owner) ? undefined : view.players.find((p) => p.id === city.owner)?.faction;
  const wall = itemName({ kind: 'Building', building: 'Walls' }, faction);
  // Core `data::never_walls`: a Mongol city never has Walls, so the status names the rule, not a fix.
  if (!city.walls) return { fires: false, text: faction === 'Mongols' ? "Can't fire: the Mongols never build Walls" : `No ${wall}: can't fire` };
  if (!cityCanFire(city.walls, city.hp)) return { fires: false, text: "0 health: can't fire" };
  return { fires: true, text: `${wall}: fires at units within 2 tiles` };
}

/** Each empire's first 2 military units are free (core `FREE_MILITARY_UNITS`); every extra costs 1 Gold/turn, 3 for Switzerland. Scouts and civilians never cost upkeep.
 * A production card's upkeep line, for a unit not yet built (legatum-ui: "every build card
 * shows its ongoing cost"). Undefined `upkeep` means a Scout or civilian (Settlers included): no upkeep. */
export function upkeepText(upkeep?: UpkeepPreview | null): string {
  if (!upkeep) return 'No upkeep';
  if (upkeep.free) return `Upkeep: free (${upkeep.free_slots_left === 1 ? '1 more free unit' : `${upkeep.free_slots_left} more free units`})`;
  return `Upkeep: −${upkeep.rate} Gold/turn`;
}

/** A city's automatic shot (cities fire back): "Levy Reach fired on Switzerland' Spearman at …: −14 HP". */
function cityShotLine(e: Battle, city: number, ctx: ReportContext, mine: Mine): ReportLine {
  const name = ctx.cityName(city);
  const shooter = e.attacker_owner === ctx.me ? name : `${possessiveOf(who(ctx, e.attacker_owner))} city ${name}`;
  const d = e.defender;
  const target = d.kind === 'Unit'
    ? unitLabel(ctx, d.unit, d.owner, d.unit_kind).replace(/^Your /, 'your ')
    : `city ${ctx.cityName(d.city)}`;
  const where = ctx.place?.(e.at) ? ` ${at(ctx, e.at)}` : '';
  const hp = [hpLoss(e.damage_to_defender, d.owner, e.attacker_owner, mine)];
  const text = e.defender_hp_after <= 0
    ? `${shooter} fired on ${target}${where}: ${hp[0].text}, destroyed`
    : `${shooter} fired on ${target}${where}: ${hp[0].text} (${e.defender_hp_after} left)`;
  return line('combat', cap(text), {
    at: e.at,
    from: e.attacker_at ?? ctx.cityPos(city),
    hp,
    players: [e.attacker_owner, d.owner],
    details: [
      `Strength ${formatBreakdown(e.attacker_strength)} vs ${formatBreakdown(e.defender_strength)}`,
      `Dealt ${e.damage_to_defender} damage. The target couldn't hit back.`,
      CITY_STRIKE_RULE,
    ],
    weight: mine(e.attacker_owner) || mine(d.owner) ? 2 : 1,
    tone: battleTone(e, mine),
  });
}

/**
 * One battle as a report line that answers "who hit what, where, from where, and what it cost":
 * "Hollow Crown's Archer bombarded your Archer at Beacon from 2 tiles NE: −35 HP (65 left)".
 * Melee lines also carry what happens next (G18, G21): an attack whose defender survived ends the
 * attacker's order ("Needs orders"), and a unit hit while pulling back either got away (the attacker takes its tile) or was stopped.
 */
/**
 * Only a Fighter duel trades damage. A Bomber caught by a free Fighter cannot fire back. A rival's
 * hangar is hidden, so the striker's kind may be unknown ("an air strike").
 */
function interceptionLine(e: Battle, ctx: ReportContext, mine: Mine): ReportLine {
  const d = e.defender as Extract<Battle['defender'], { kind: 'Unit' }>;
  const attacker = e.attacker as number;
  const fighterOwner = d.owner, strikerOwner = e.attacker_owner;
  const city = ctx.place?.(e.at);
  const home = !e.meeting && city && !city.includes(' of ') ? ` from ${city}` : '';
  const kind = ctx.unitKind(attacker);
  const striker = (owner: PlayerId) => (kind ? `${unitLabel(ctx, attacker, owner, kind)}` : `${possessive(ctx, owner)} air strike`);
  const lowerStriker = (owner: PlayerId) => striker(owner).replace(/^Your /, 'your ');
  const fighter = (owner: PlayerId) => `${owner === ctx.me ? 'your' : possessiveOf(who(ctx, owner))} ${UNIT_NAME[d.unit_kind]}${home}`;
  const toFighter = hpLoss(e.damage_to_defender, fighterOwner, strikerOwner, mine);
  const toStriker = hpLoss(e.damage_to_attacker, strikerOwner, fighterOwner, mine);
  const lost = e.defender_hp_after <= 0 && e.attacker_hp_after <= 0 ? ' Both aircraft were shot down.'
    : e.defender_hp_after <= 0 ? ` The ${UNIT_NAME[d.unit_kind]} was shot down.` : e.attacker_hp_after <= 0 ? ` The ${kind ? UNIT_NAME[kind] : 'aircraft'} was shot down.` : '';
  const dogfight = isDogfight(e);
  const text = dogfight
    ? `${kind ? cap(lowerStriker(strikerOwner)) : cap(possessive(ctx, strikerOwner)) + ' Fighter'} fought ${fighter(fighterOwner)} in a dogfight.${lost}`
    : mine(fighterOwner)
    ? `${cap(fighter(fighterOwner))} intercepted ${lowerStriker(strikerOwner).replace(/^your /, '')}: the strike did not land.${lost}`
    : mine(strikerOwner)
      ? `${cap(lowerStriker(strikerOwner))} was intercepted by ${fighter(fighterOwner)}: the strike did not land.${lost}`
      : `${cap(lowerStriker(strikerOwner))} was intercepted by ${fighter(fighterOwner)}.${lost}`;
  const evenDuel = dogfight && (e.defender_hp_after <= 0) === (e.attacker_hp_after <= 0);
  const defenderWon = !dogfight || e.attacker_hp_after <= 0;
  const tone: Tone = evenDuel || mine(fighterOwner) === mine(strikerOwner) ? 'neutral' : mine(fighterOwner) === defenderWon ? 'good' : 'bad';
  return line('combat', text, {
    at: e.at, players: [strikerOwner, fighterOwner], weight: mine(fighterOwner) || mine(strikerOwner) ? 2 : 1, tone, hp: e.damage_to_defender ? [toFighter, toStriker] : [toStriker],
    details: [dogfight ? `Both Fighters spent their turn. ${UNIT_NAME[d.unit_kind]} ${toFighter.text}, opponent ${toStriker.text}.`
      : `The intercepted aircraft lost ${e.damage_to_attacker} health.${e.meeting ? ' Bombers cannot fire back.' : ''}`,
      `Strength ${formatBreakdown(e.attacker_strength)} vs ${formatBreakdown(e.defender_strength)}`,
      'Fighters duel first. Each free Fighter can stop one Bomber. Only Stealth Fighters can stop Stealth Bombers.'],
  });
}

function unitHpBeforeBattle(e: Battle, unitId: number, ctx: ReportContext): number | null {
  const events = ctx.events ?? [];
  if (events.some((x) => x.type === 'UnitUpgraded' && x.unit === unitId)) return null;
  const idx = events.indexOf(e);
  if (idx > 0) {
    for (let i = idx - 1; i >= 0; i--) {
      const prev = events[i];
      if (prev.type !== 'Battle') continue;
      if (prev.defender.kind === 'Unit' && prev.defender.unit === unitId) return prev.defender_hp_after;
      if (typeof prev.attacker === 'number' && prev.attacker === unitId) return prev.attacker_hp_after;
    }
  }
  return ctx.unitHpBefore?.(unitId) ?? null;
}

/** "your city Tara", or "Sparta's city" when you have not seen it to know its name. */
function attackedCity(ctx: ReportContext, owner: PlayerId, city: number): string {
  return `${owner === ctx.me ? 'your' : possessiveOf(who(ctx, owner))} city ${ctx.cityName(city)}`.replace(/ a city$/, '');
}

/**
 * How the losses name each side, attacker first: "your Archer" and "the Scout", or a city by its name. Two units with
 * one name are told apart by their owners.
 */
function battleSides(ctx: ReportContext, e: Battle, attacker: number): [string, string] {
  const d = e.defender;
  const short = (owner: PlayerId, name: string) => `${owner === ctx.me ? 'your' : 'the'} ${name}`;
  const atkName = unitName(ctx, attacker, e.attacker_owner);
  if (d.kind === 'City') return [short(e.attacker_owner, atkName), ctx.cityName(d.city).replace(/^a city$/, 'the city')];
  const defName = unitName(ctx, d.unit, d.owner, d.unit_kind);
  if (atkName !== defName) return [short(e.attacker_owner, atkName), short(d.owner, defName)];
  const full = (owner: PlayerId) => (isBarbarian(owner) ? `the Barbarian ${atkName}` : `${possessive(ctx, owner)} ${atkName}`.replace(/^Your /, 'your '));
  return [full(e.attacker_owner), full(d.owner)];
}

function battleLine(e: Battle, ctx: ReportContext, mine: Mine): ReportLine {
  if (typeof e.attacker !== 'number') return cityShotLine(e, e.attacker.city, ctx, mine);
  if (e.defender.kind === 'Unit' && isFighter(e.defender.unit_kind)) return interceptionLine(e, ctx, mine);
  const d = e.defender;
  const wallsWord = wallsOf(ctx, d.owner);
  const atk = e.air_strike && !ctx.unitKind(e.attacker)
    ? `${possessive(ctx, e.attacker_owner)} air strike`
    : unitLabel(ctx, e.attacker, e.attacker_owner);
  const lower = (s: string) => s.replace(/^Your /, 'your ');
  const defName = d.kind === 'Unit'
    ? lower(unitLabel(ctx, d.unit, d.owner, d.unit_kind))
    : attackedCity(ctx, d.owner, d.city);
  const def = d.kind === 'Unit' && isBarbarian(d.owner) ? `the ${defName}` : defName;
  const from = battleFrom(e, mine);
  const where = targetWhere(ctx, d, e.at);
  const defBeforeHp = d.kind === 'Unit' ? unitHpBeforeBattle(e, d.unit, ctx) : null;
  const omitDefDebit = d.kind === 'Unit' && e.defender_hp_after <= 0 && defBeforeHp === null;
  const shownDefDamage = defBeforeHp !== null && e.defender_hp_after <= 0
    ? Math.min(e.damage_to_defender, Math.max(0, defBeforeHp))
    : e.damage_to_defender;
  const atkBeforeHp = !e.ranged ? unitHpBeforeBattle(e, e.attacker, ctx) : null;
  const omitAtkDebit = !e.ranged && e.attacker_hp_after <= 0 && atkBeforeHp === null;
  const shownAtkDamage = atkBeforeHp !== null && e.attacker_hp_after <= 0
    ? Math.min(e.damage_to_attacker, Math.max(0, atkBeforeHp))
    : e.damage_to_attacker;
  const cityAlloc = cityBattleAllocation(e, ctx);
  const s = cityAlloc?.strike ?? null;
  const totalOnly = cityAlloc !== null && (!cityAlloc.splitKnown || (s!.walls === 0 && s!.hp === 0));
  const wallsHit = !totalOnly && s !== null && s.walls > 0;
  const toDefWalls = wallsHit ? wallsLoss(s!.walls, d.owner, e.attacker_owner, mine, wallsWord) : null;
  const toDefHp = !totalOnly && !omitDefDebit && (s ? s.hp > 0 : true)
    ? hpLoss(s ? s.hp : shownDefDamage, d.owner, e.attacker_owner, mine)
    : null;
  const defMarks = totalOnly || omitDefDebit ? [] : [toDefWalls, toDefHp].filter((m): m is HpMark => m !== null);
  const defLossText = totalOnly
    ? `${e.damage_to_defender} damage`
    : defMarks.map((m) => m.text).join(' and ');
  const toDef = toDefHp ?? toDefWalls ?? hpLoss(shownDefDamage, d.owner, e.attacker_owner, mine);
  const toAtk = hpLoss(shownAtkDamage, e.attacker_owner, d.owner, mine);
  const tail = e.ranged ? ". A ranged attack, so the target couldn't hit back." : `, took ${e.damage_to_attacker}.`;
  const carryNote = s && s.past > 0 ? ` (${s.past} carried past 0 health)` : '';
  const damageDetail = totalOnly
    ? `Dealt ${e.damage_to_defender} damage${cityAlloc!.splitKnown ? ' (city already at 0 health)' : ''}${tail}`
    : wallsHit && s!.hp > 0
      ? `Dealt ${s!.walls} to Walls (breached) and ${s!.hp} to city health${carryNote}${tail}`
      : wallsHit
        ? `Dealt ${s!.walls} to Walls${s!.wallsBefore !== null && s!.wallsAfter !== null ? ` (${s!.wallsBefore} → ${s!.wallsAfter})` : ''}, no health lost${carryNote}${tail}`
        : s && s.past > 0
          ? `Dealt ${s.hp} to city health${carryNote}${tail}`
          : e.ranged
            ? `Dealt ${e.damage_to_defender} damage. A ranged attack, so the target couldn't hit back.`
            : `Dealt ${e.damage_to_defender}, took ${e.damage_to_attacker}.`;
  const details = [`Strength ${formatBreakdown(e.attacker_strength)} vs ${formatBreakdown(e.defender_strength)}`, damageDetail];
  if (e.meeting) details.push('Both units were moving and met head-on, so neither got a terrain or fortify bonus.');
  const involved = mine(e.attacker_owner) || mine(d.owner);
  const base = {
    at: e.at, from: e.attacker_at ?? null, players: [e.attacker_owner, d.owner],
    weight: involved ? 2 as const : 1 as const, tone: battleTone(e, mine), details,
  };
  const both = e.attacker_hp_after > 0 && e.defender_hp_after > 0;
  // Your unit destroyed by a rival (defending, or attacking and falling): the one line for that loss, under Losses (#2097).
  const lostDefender = d.kind === 'Unit' && e.defender_hp_after <= 0 && mine(d.owner) && !mine(e.attacker_owner);
  const lostAttacker = !e.ranged && e.attacker_hp_after <= 0 && mine(e.attacker_owner) && !mine(d.owner);
  const cat: EventCategory = lostDefender || lostAttacker ? 'losses' : 'combat';

  if (e.ranged) {
    if (lostDefender) {
      // "Switzerland's air strike destroyed your Scout 1 tile W of Agra (from out of sight)." No health on a destroyed line (UI review of #2116).
      return line(cat, `${atk} destroyed ${def}${where}${from ? ` (${from.trim()})` : ''}.`, base);
    }
    if (omitDefDebit) {
      return line('combat', `${atk} bombarded ${def}${where}${from && `,${from}`}: destroyed`, base);
    }
    let rangedOutcome: string;
    if (totalOnly && cityAlloc!.splitKnown) {
      rangedOutcome = `${defLossText} (already at 0 health)`;
    } else if (e.defender_hp_after <= 0) {
      rangedOutcome = `${defLossText}, ${d.kind === 'City' ? 'the city fell to 0 health' : 'destroyed'}`;
    } else if (wallsHit && s!.hp === 0) {
      const leftText = s!.wallsAfter === null
        ? 'no health lost'
        : s!.wallsAfter > 0
          ? `${s!.wallsAfter} ${wallsWord} left`
          : `${wallsWord} breached, ${e.defender_hp_after} health left`;
      rangedOutcome = `${defLossText} (${leftText})`;
    } else if (wallsHit && s!.hp > 0) {
      rangedOutcome = `${defLossText} (${e.defender_hp_after} health left)`;
    } else {
      rangedOutcome = `${defLossText} (${e.defender_hp_after} left)`;
    }
    const text = `${atk} bombarded ${def}${where}${from && `,${from}`}: ${rangedOutcome}`;
    return line('combat', text, { ...base, ...(defMarks.length ? { hp: defMarks } : {}) });
  }

  // G21: a melee hit on a unit pulling back. A survivor completes its move, and its attacker takes the tile it left.
  if (both && e.defender_leaving && d.kind === 'Unit' && involved) {
    const events = ctx.events ?? [];
    const reached = events.slice(events.indexOf(e) + 1)
      .flatMap((x) => (x.type === 'UnitMoved' && x.unit === d.unit && x.to ? [x.to] : [])).at(-1) ?? null;
    const place = reached ? location(ctx, reached) : null;
    const advanced = events.slice(events.indexOf(e) + 1)
      .some((x) => x.type === 'UnitMoved' && x.unit === e.attacker && x.to?.q === e.at.q && x.to?.r === e.at.r);
    details.push(reached
      ? `Hit while pulling back: no fortification bonus. It finished its move${advanced ? ', and the attacker took its old tile' : ''}.`
      : 'Hit while pulling back: no fortification bonus. Its way was blocked, so it kept its tile.');
    if (mine(d.owner)) {
      return line('combat', `${cap(defName)} was hit by ${lower(atk)}${from} while pulling back (${toDef.text}) and ${place ? `reached ${place}` : 'was stopped'}`, {
        ...base, at: reached ?? e.at, hp: [toDef],
      });
    }
    const name = unitName(ctx, d.unit, d.owner, d.unit_kind);
    return line('combat', `${atk} hit the retreating ${name}${from} (${toDef.text})${advanced ? ' and took its tile' : ''}. The ${name} ${reached ? `got away with ${e.defender_hp_after} health` : `was stopped and has ${e.defender_hp_after} health left`}.`, {
      ...base, hp: [toDef],
    });
  }

  const verb = e.meeting ? 'clashed with' : 'attacked';
  const showDefLoss = !omitDefDebit;
  const showAtkLoss = e.damage_to_attacker > 0 && !omitAtkDebit;
  const [atkSide, defSide] = battleSides(ctx, e, e.attacker);
  // Your own loss comes last, next to the health you have left.
  const sides = [
    ...(showAtkLoss ? [{ text: `${atkSide} ${toAtk.text}`, hp: [toAtk] }] : []),
    ...(showDefLoss ? [{ text: totalOnly ? `${defLossText} to ${defSide}` : `${defSide} ${defLossText}`, hp: defMarks }] : []),
  ];
  if (mine(e.attacker_owner)) sides.reverse();
  const losses = sides.map((x) => x.text).join(', ');
  const hp = sides.flatMap((x) => x.hp);
  if (both) {
    // One attack per order (G18): whoever attacked and left its opponent standing needs orders.
    const next = mine(e.attacker_owner) || (e.meeting && mine(d.owner)) ? ' Needs orders.' : '';
    let left: string;
    if (involved && !mine(e.attacker_owner) && wallsHit && s!.hp === 0) {
      left = s!.wallsAfter === null
        ? ' (no health lost)'
        : s!.wallsAfter > 0
          ? ` (${s!.wallsAfter} ${wallsWord} left)`
          : ` (${wallsWord} breached, ${e.defender_hp_after} health left)`;
    } else if (!involved && wallsHit && s!.hp === 0 && s!.wallsAfter !== null && s!.wallsAfter > 0) {
      left = ` (${e.attacker_hp_after} health vs ${s!.wallsAfter} ${wallsWord} left)`;
    } else {
      const mineLeft = mine(e.attacker_owner) ? e.attacker_hp_after : e.defender_hp_after;
      left = involved ? ` (${mineLeft} health left)` : ` (${e.attacker_hp_after} vs ${e.defender_hp_after} health left)`;
    }
    return line(cat, `${atk} ${verb} ${def}${where}${from && `,${from}`}: ${losses}${left}.${next}`, { ...base, hp });
  }
  // When a UnitDestroyed line follows for the same unit (a named veteran or a rival unit), it carries the death so
  // the battle line does not say it twice (#2153).
  const dyingUnit = e.defender_hp_after <= 0
    ? (d.kind === 'Unit' ? d.unit : null)
    : (typeof e.attacker === 'number' ? e.attacker : null);
  const destroyedFollows = dyingUnit !== null && (ctx.events ?? []).some(
    (x) => x.type === 'UnitDestroyed' && x.unit === dyingUnit && (!mine(x.owner) || !!x.unit_name),
  );
  const outcome = destroyedFollows
    ? ''
    : e.defender_hp_after <= 0
      ? d.kind === 'City' ? 'The city fell to 0 health.' : `${cap(defSide)} was destroyed.`
      : `${cap(atkSide)} was destroyed.`;
  const body = losses
    ? (outcome ? `: ${losses}. ${outcome}` : `: ${losses}.`)
    : (outcome ? `. ${outcome}` : '.');
  return line(cat, `${atk} ${verb} ${def}${where}${from && `,${from}`}${body}`, {
    ...base, ...(hp.length ? { hp } : {}),
  });
}

/** A mission's line in parts: ": its name" from the engine's catalog, and its city. An empire not met has neither, since both tell which people it is; a city you do not know comes without a name. */
function missionParts(e: { player: PlayerId; chapter: number; route: number; name: string; prize?: MissionPrize }, ctx: ReportContext): { met: boolean; title: string; place: string; lost: string; gave: string | null } {
  const people = ctx.playerFaction?.(e.player), met = people !== undefined;
  const text = missionText(people, e.chapter, e.route), name = text?.name;
  return { met, gave: prizeGiven(text, e.prize), title: name ? `: ${name}` : '', place: met && e.name ? ` in ${e.name}` : '', lost: met && e.name ? e.name : 'a city' };
}

type GoalEvent = Extract<Event, { type: 'FactionGoalCompleted' | 'FactionGoalLost' }>;

/** The Byzantium's live goal: the Walls of Constantinople stand in its first capital, and fall with it. */
function wallsGoalLine(e: GoalEvent, ctx: ReportContext): ReportLine {
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  const base = { players: [e.player], weight: 2 as const, icon: 'building-wallsofconstantinople' };
  if (e.type === 'FactionGoalLost') {
    return line('victory', `${who(ctx, e.player)} lost the Walls of Constantinople (−${e.vp} VP): they were destroyed when the city fell${mine(e.player) ? '. Retake it and rebuild them to score again' : ''}`, {
      ...base, tone: mine(e.player) ? 'bad' : 'good',
    });
  }
  return line('victory', `${who(ctx, e.player)} ${e.again ? 'rebuilt' : 'built'} the Walls of Constantinople (+${e.vp} VP while they stand)`, {
    ...base, tone: mine(e.player) ? 'good' : 'neutral',
  });
}

/**
 * Mongols's held goal: the Yam Relay Station. A capture is one line from the new holder's gain, with the
 * old holder's loss folded in (see `formatEvents`); a Station built has no loss beside it; a loss with
 * no new holder is its city sacked (or taken by barbarians). The city's name comes from the capture
 * or completion event when the viewer saw one.
 */
function hallGoalLine(e: GoalEvent, ctx: ReportContext): ReportLine {
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  const subject = (p: PlayerId) => (p === ctx.me ? 'You' : who(ctx, p));
  const events = ctx.events ?? [];
  const built = (p: PlayerId) => events.find((x): x is Extract<Event, { type: 'ProductionCompleted' }> => x.type === 'ProductionCompleted' && x.owner === p && (x.item.kind === 'Building' || x.item.kind === 'Wonder') && x.item.building === 'YamRelayStation');
  const base = { weight: 2, icon: 'building-yamrelaystation' } as const;
  if (e.type === 'FactionGoalLost') {
    const razed = events.find((x): x is Extract<Event, { type: 'CityRazed' }> => x.type === 'CityRazed' && x.from === e.player);
    const lost = mine(e.player) ? ` (−${e.vp} VP)` : '';
    const text = razed
      ? `${e.player === ctx.me ? 'Your' : `${possessiveOf(who(ctx, e.player))}`} Yam Relay Station is gone: its city was sacked${mine(e.player) ? ', and the open road with it. It can be built again' : ''}`
      : `${subject(e.player)} lost the Yam Relay Station: nobody scores until its city is retaken`;
    return line('victory', `${text}${lost}`, { ...base, players: [e.player], at: razed?.at, tone: mine(e.player) ? 'bad' : 'neutral' });
  }
  const taker = e.player;
  const gain = mine(taker) ? ` (+${e.vp} VP)` : '';
  const cap = events.find((x): x is Extract<Event, { type: 'CityCaptured' }> => x.type === 'CityCaptured' && x.to === taker);
  const city = cap?.city ?? built(taker)?.city;
  const where = city === undefined ? '' : ` in ${ctx.cityName(city)}`;
  const opts = { ...base, players: cap ? [taker, cap.from] : [taker], ...(city === undefined ? {} : { at: ctx.cityPos(city) }) };
  if (!cap) {
    if (taker === ctx.me) return line('victory', `You built the Yam Relay Station${where}: every empire may cross your land at Peace now${gain}`, { ...opts, tone: 'good' });
    return line('victory', `${who(ctx, taker)} built the Yam Relay Station${where}: their land is open to every empire at Peace`, { ...opts, tone: mine(taker) ? 'good' : 'neutral' });
  }
  const from = cap.from;
  if (isBarbarian(from)) return line('victory', `${subject(taker)} took the Yam Relay Station back from the barbarians${where}${gain}`, { ...opts, tone: mine(taker) ? 'good' : 'neutral' });
  if (mine(taker)) return line('victory', `${subject(taker)} took the Yam Relay Station${where} from ${whom(ctx, from)}: the open road is ${taker === ctx.me ? 'yours' : 'your team’s'} now, and every empire crosses ${taker === ctx.me ? 'your' : 'its'} land at Peace${gain}`, { ...opts, tone: 'good' });
  if (mine(from)) return line('victory', `${subject(taker)} took the Yam Relay Station${where} from ${from === ctx.me ? 'you' : whom(ctx, from)}: the open road and the points went with the city. Retake it to get them back${from === ctx.me ? ' (−' + e.vp + ' VP)' : ''}`, { ...opts, tone: 'bad' });
  return line('victory', `${who(ctx, taker)} took the Yam Relay Station${where}: every empire may now cross ${possessiveOf(who(ctx, taker))} land at Peace`, { ...opts, tone: 'neutral' });
}

/**
 * Rome's Colonia Victrix and Egypt's Royal Tomb: held goals in a city. A capture is one line from
 * the new holder's gain, with the old holder's loss folded in (see `formatEvents`); a founding is
 * the Colonia's first line (the tomb's `TombRaised` folds into this one); a loss with no new
 * holder is its city razed.
 */
function goalCityGoalLine(e: GoalEvent, ctx: ReportContext): ReportLine {
  const kind = goalCityKindOf(e.faction)!;
  const title = GOAL_CITY_TITLE[kind];
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  const ours = ctx.playerFaction?.(ctx.me) === e.faction;
  const unmet = !ours && !!ctx.unmetFaction?.(e.faction);
  // "your Colonia Victrix" for Rome itself, "Rome's Colonia Victrix" for everyone else, "the Colonia Victrix" before you have met Rome.
  const whose = ours ? `your ${title}` : unmet ? `the ${title}` : `${possessiveOf(e.faction)} ${title}`;
  const events = ctx.events ?? [];
  const base = { weight: 2, icon: GOAL_CITY_ICON[kind] } as const;
  if (e.type === 'FactionGoalLost') {
    const razed = events.find((x): x is Extract<Event, { type: 'CityRazed' }> => x.type === 'CityRazed' && x.from === e.player);
    const lost = mine(e.player) ? ` (−${e.vp} VP)` : '';
    const verb = kind === 'colonia' ? 'found' : 'build';
    const again = ours ? `${cap(verb)} another` : `${unmet ? 'Its empire' : e.faction} may ${verb} another`;
    const text = razed
      ? `${cap(whose)} is gone: ${ctx.cityName(razed.city)} was razed. ${again}`
      : `${who(ctx, e.player)} lost ${whose}: nobody scores until its city is retaken`;
    return line('victory', `${text}${lost}`, { ...base, players: [e.player], ...(razed ? { at: razed.at } : {}), tone: mine(e.player) ? 'bad' : 'neutral' });
  }
  const taker = e.player;
  const gain = mine(taker) ? ` (+${e.vp} VP while you hold it)` : '';
  const captured = events.find((x): x is Extract<Event, { type: 'CityCaptured' }> => x.type === 'CityCaptured' && x.to === taker);
  if (!captured) {
    const founded = kind === 'colonia' ? events.find((x): x is Extract<Event, { type: 'CityFounded' }> => x.type === 'CityFounded' && x.owner === taker) : undefined;
    const raised = kind === 'tomb' ? events.find((x): x is Extract<Event, { type: 'TombRaised' }> => x.type === 'TombRaised' && x.player === taker) : undefined;
    const name = founded?.name ?? raised?.name;
    const where = founded?.at ?? raised?.at;
    const text = kind === 'colonia'
      ? (taker === ctx.me ? `You founded ${name ?? 'a city'}: it is your Colonia Victrix${gain}` : `${who(ctx, taker)} founded its Colonia Victrix${name ? ` at ${name}` : ''}: ${e.vp} VP to whoever holds it`)
      : (taker === ctx.me ? `The Royal Tomb stands in ${name ?? 'your capital'}: your cities build and grow again${gain}` : `${possessiveOf(who(ctx, taker))} Royal Tomb stands${name ? ` in ${name}` : ''}: ${e.vp} VP to whoever holds it`);
    // The tomb standing wears its engraved reward emblem, like its card; the progress lines keep the goal mark.
    return line('victory', text, { ...base, ...(kind === 'tomb' ? { icon: 'emblem-tomb' } : {}), players: [taker], ...(where ? { at: where } : {}), tone: mine(taker) ? 'good' : 'neutral' });
  }
  const from = captured.from;
  const city = ctx.cityName(captured.city);
  const opts = { ...base, players: [taker, from], at: ctx.cityPos(captured.city) };
  if (mine(taker)) {
    const text = ours && taker === ctx.me ? `You retook your ${title}, ${city}` : `${who(ctx, taker)} took ${whose}, ${city}, from ${whom(ctx, from)}`;
    return line('victory', `${text}${gain}`, { ...opts, tone: 'good' });
  }
  if (mine(from)) return line('victory', `${who(ctx, taker)} took ${whose}, ${city}: retake the city to score again${from === ctx.me ? ` (−${e.vp} VP)` : ''}`, { ...opts, tone: 'bad' });
  return line('victory', `${who(ctx, taker)} took ${whose}, ${city}, from ${whom(ctx, from)}: ${who(ctx, taker)} now scores the ${e.vp} VP`, { ...opts, tone: 'neutral' });
}

/** Format one event, with its report icon. UnitMoved steps are collapsed by `formatEvents`. */
type ByzantineEvent = Extract<Event, { type: 'CityBought' | 'CapitalFell' }>;

/** Byzantium's Buy a city and the fall of Constantinople (core `buy_city`): the offer, its end, and a fallen capital. */
function buyCityLine(e: ByzantineEvent, ctx: ReportContext, mine: (p: PlayerId) => boolean): ReportLine {
  const city = (id: number) => ctx.cityName(id);
  switch (e.type) {
    case 'CityBought': {
      const opts = { at: ctx.cityPos(e.city), players: [e.buyer, e.seller], weight: 2 as const, icon: 'emblem-captured' };
      return line('cities', mine(e.buyer) ? `${who(ctx, e.buyer)} bought ${city(e.city)} from ${whom(ctx, e.seller)} for ${e.paid} Gold`
        : mine(e.seller) ? `${who(ctx, e.buyer)} bought ${city(e.city)} from ${whom(ctx, e.seller)}: ${e.seller === ctx.me ? 'you get' : `${who(ctx, e.seller)} ${verbFor(who(ctx, e.seller), 'get')}`} ${e.paid} Gold`
        : `${who(ctx, e.buyer)} bought ${city(e.city)} from ${whom(ctx, e.seller)} for ${e.paid} Gold`, {
        ...opts, tone: mine(e.buyer) ? 'good' : mine(e.seller) ? 'bad' : 'neutral',
        details: ['A bought city keeps its population, buildings and land. Units of other empires inside it moved out.'],
      });
    }
    case 'CapitalFell': {
      const n = e.cities.length;
      const names = e.cities.map(city);
      return line('combat', `${who(ctx, e.captor)} took ${city(e.capital)} and with it every city of ${whom(ctx, e.player)}${n ? `: ${n} more ${n === 1 ? 'city' : 'cities'}` : ''}`, {
        at: ctx.cityPos(e.capital), players: [e.player, e.captor], weight: 2, icon: 'emblem-captured',
        tone: mine(e.captor) ? 'good' : mine(e.player) ? 'bad' : 'neutral',
        // The rule names Byzantium, so it waits until this seat has met it (`capitalFallLine`).
        details: [...(n ? [`Also taken: ${names.join(', ')}.`] : []), ...(ctx.unmetFaction?.('Byzantium') ? [] : ['Taking a Byzantine capital takes every Byzantine city.'])],
      });
    }
  }
}

/** What a one-time act scored: nothing in a missions game, where it is only a deed. */
const actVp = (ctx: ReportContext): string => (ctx.missions ? '' : ' (+2 VP, kept for good)');

/** Rules and reasons that end in advice to a player, without the advice. */
const plainFor = (text: string) => text
  .replace('declaring war on an empire you owe Gold a turn to is', 'declaring war on an empire while paying it Gold each turn is')
  .replace(' Order it again to attack next turn.', '').replace('; move a melee unit in', '')
  .replace(/: retake its city to score again$/, ': nobody scores until its city is retaken')
  .replace('Kill it before it reaches its camp, or raiders will follow.', 'If it reaches its camp, raiders will follow.')
  .replace(/Destroy its guard, then move a military unit onto the camp for (.+?)\. /, 'A military unit that moves onto the camp after its guard falls earns $1. ')
  .replace('Clear the camp to stop future raids.', 'Clearing the camp stops future raids.')
  .replace(' Capture it for its 2 VP.', ' Whoever holds it scores its 2 VP.')
  .replace(/^at Peace: foreign city occupied$/, 'A city is in the way, and its owner is at Peace with this unit’s empire')
  .replace(/^at Peace: (.+)$/, '$1 is in the way, and the two are at Peace');

/** Some lines speak to the player they are about ("You have no Iron", "Needs orders."): for a watcher they name that empire and ask for nothing. */
function watcherLine(e: Event, l: ReportLine, ctx: ReportContext): ReportLine {
  const owner = 'owner' in e ? e.owner : 'player' in e ? e.player : 'by' in e ? e.by : undefined;
  if (typeof owner !== 'number') return { ...l, details: l.details.map((d) => plainFor(d)) };
  const name = who(ctx, owner), whose = possessive(ctx, owner);
  const plain = (text: string) => plainFor(text)
    .replace(/\.? Needs orders\.?$/, '').replace(/ and needs orders(?=:|$)/, '')
    .replace('your own rite', 'its own rite').replace('another of your units', 'another of its units').replace('enemy unit you can see', 'enemy unit in sight')
    .replace(/\bYou got\b/, `${cap(name)} got`).replace(/\byour\b/g, whose);
  let text = plain(l.text);
  if (e.type === 'ResourcesRevealed' && e.city === null) text = `${text.slice(0, text.indexOf(':'))}: no deposit inside ${whose} borders yet`;
  if (e.type === 'ResearchQueueAdvanced' && !e.next) text = `${whose} research queue is finished`;
  if (e.type === 'SupplyShortage') {
    const resource = RESOURCE_INFO[e.resource].name;
    text = e.idle > 0 ? `${name} ${isOrAre(name)} short of ${resource}: ${idleCountText(e.idle)}`
      : e.used > 0 ? `${whose} ${resource} supply is restored` : `${whose} buildings and units no longer use ${resource}`;
  }
  if (e.type === 'SteelShortage') {
    const unitWord = e.idle === 1 ? 'unit is' : 'units are';
    text = e.idle > 0 ? `${name} ${isOrAre(name)} short of Steel: ${e.idle} ${unitWord} idle`
      : e.used > 0 ? `${whose} Steel supply is restored` : `${whose} units no longer use Steel`;
  }
  if (e.type === 'MunitionsShortage') {
    const unitWord = e.idle === 1 ? 'unit is' : 'units are';
    text = e.idle > 0 ? `${name} ${isOrAre(name)} short of Munitions: ${e.idle} ${unitWord} idle`
      : e.used > 0 ? `${whose} Munitions supply is restored` : `${whose} units no longer use Munitions`;
  }
  if (e.type === 'MachinesShortage') {
    const unitWord = e.idle === 1 ? 'unit is' : 'units are';
    text = e.idle > 0 ? `${name} ${isOrAre(name)} short of Machines: ${e.idle} ${unitWord} idle`
      : e.used > 0 ? `${whose} Machines supply is restored` : `${whose} units no longer use Machines`;
  }
  if (e.type === 'ResourceLeaseExpiring') {
    const rname = RESOURCE_INFO[e.resource].name;
    const turnWord = e.turns_left === 1 ? 'turn' : 'turns';
    text = `${whose} ${e.amount} ${rname} lease from ${who(ctx, e.from)} ends in ${e.turns_left} ${turnWord}`;
  }
  return { ...l, text: capEmpire(text), details: l.details.filter((d) => d !== 'Banked for your next Buy order.').map((d) => capEmpire(plain(d))) };
}

export function formatEvent(e: Event, ctx: ReportContext): ReportLine {
  const l = ctx.watching ? watcherLine(e, formatEventLine(e, ctx), ctx) : formatEventLine(e, ctx);
  // Some goal lines supply their own emblem, so mask it before falling back to eventIcon.
  if ((e.type === 'FactionGoalCompleted' || e.type === 'FactionGoalLost') && ctx.playerFaction && !ctx.playerFaction(e.player)) {
    return { ...l, icon: 'vp' };
  }
  return l.icon ? l : { ...l, icon: eventIcon(e, (p) => ctx.playerFaction?.(p), (p) => ctx.team.includes(p)) };
}

function empireLabel(ctx: ReportContext, team: number): string {
  return ctx.empireName?.(team) ?? ((ctx.teamPlayers?.(team) ?? []).map((id) => {
    const f = ctx.playerFaction?.(id);
    return f ? empireNameOf([{ id, team, faction: f, name: ctx.playerName(id) }]) : ctx.playerName(id);
  }).join(' & ') || `Team ${team}`);
}

/** A team two VP short of its target: the turn report's line for the near-victory alarm (UI only; no event stands behind it). Red for rivals, green for your own team, neutral for allies. */
export function victoryNearLine(near: HoldCard, ctx: ReportContext): ReportLine {
  const own = near.team === ctx.teamId, ally = !own && !!ctx.allied?.(near.team);
  const label = empireLabel(ctx, near.team), named = upperFirst(withThe(label));
  const subject = own ? ((ctx.teamPlayers?.(near.team).length ?? 1) > 1 ? 'Your team is' : 'You are') : `${named} ${pluralName(label) ? 'are' : 'is'}`;
  return line('victory', `${subject} ${near.target - near.vp} VP from victory: ${near.vp} of ${near.target}`, {
    weight: 2, tone: own ? 'good' : ally ? 'neutral' : 'bad', icon: 'vp', empire: near.team,
    details: [nearRule(own ? 'self' : ally ? 'ally' : 'rival', ctx.missions)],
    reopenHold: { ...near, near: true },
  });
}

/** What stops a team near its target, from rules that exist: some of its VP are held, and held VP moves with the city that holds it; a captured wonder only denies its builder's point. */
const NEAR_RULE = 'Rival capitals and some faction goals score for whoever holds them. Capture a city to take or deny the VP it holds.';

/** The same in a missions game, where no goal scores. */
const NEAR_RULE_MISSIONS = 'Rival capitals and later missions score only while held. Capture a city to take or deny the VP it holds.';

/** `NEAR_RULE` for a rival; for your own team or an ally, what they stand to lose, since neither is yours to attack. */
export function nearRule(stance: 'self' | 'ally' | 'rival', missions = false): string {
  if (stance === 'rival') return missions ? NEAR_RULE_MISSIONS : NEAR_RULE;
  const who = stance === 'self' ? 'you' : 'they';
  return `If ${who} lose a city that holds VP, ${who} lose that VP.`;
}

function formatEventLine(e: Event, ctx: ReportContext): ReportLine {
  // The other side of a diplomacy line that involves the viewer's team: named and marked in its color.
  const other = diplomaticTeams(e).length === 2 && diplomaticTeams(e).includes(ctx.teamId ?? -1)
    ? diplomaticTeams(e).find((t) => t !== ctx.teamId) : undefined;
  // An empire as a sentence names it ("the Celts"); `label` is its bare name, for the verb that follows.
  const label = (team: number) => empireLabel(ctx, team);
  const empire = (team: number) => withThe(label(team));
  // Two sides of a war or treaty: a team of two ("the Mongols and Rome") takes a comma before the other side.
  const both = (a: string, b: string) => `${a}${`${a}${b}`.includes(' and ') ? ',' : ''} and ${b}`;
  const diplomacyLine = (text: string, opts: Partial<ReportLine> = {}) => line('diplomacy', cap(text), {
    players: diplomaticTeams(e).flatMap((t) => ctx.teamPlayers?.(t) ?? []), ...(other === undefined ? {} : { empire: other }), ...opts,
  });
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  const toneFor = (p: PlayerId, good = true) => (mine(p) ? (good ? 'good' : 'bad') : 'neutral');
  const treaty = (id: number) => ctx.treatyKind?.(id) ?? 'Treaty';
  // Treaties and offers are named by the empires involved, never by their internal ids.
  const between = (a: number, b: number) => a === ctx.teamId ? `with ${empire(b)}` : b === ctx.teamId ? `with ${empire(a)}` : `between ${both(empire(a), empire(b))}`;
  const offer = (p: { kind?: Parameters<typeof offerLabel>[0]['kind']; from: number; to: number; required_teams?: number[] }) => {
    if ((p.kind ?? 'Peace') === 'Peace' && ctx.teamId !== undefined && [p.from, p.to].includes(ctx.teamId))
      return `Peace with ${empire(p.from === ctx.teamId ? p.to : p.from)}`;
    return offerFrom(p);
  };
  // An offer still waiting for its answer: "Peace offer from the Mongols".
  const offerFrom = (p: Parameters<typeof offer>[0]) =>
    `${offerLabel(p)} offer ${ctx.teamId === p.to ? `from ${empire(p.from)}` : ctx.teamId === p.from ? `to ${empire(p.to)}` : `from ${empire(p.from)} to ${empire(p.to)}`}`;
  // Deals: an offer's Gold, from the viewer's side ("they offer 40 Gold", "you ask 40 Gold"). Between two other
  // empires "they" could be either one, so the sender is named ("Sparta asks 40 Gold").
  const dealGold = (p: { gold?: number; from: number; to: number }) => {
    const g = p.gold ?? 0;
    if (!g) return '';
    const from = ctx.teamId === p.from ? 'you' : ctx.teamId === p.to ? 'they' : empire(p.from);
    const s = from === 'you' || from === 'they' || pluralName(label(p.from)) ? '' : 's';
    return ` · ${from} ${g > 0 ? 'offer' : 'ask'}${s} ${Math.abs(g)} Gold`;
  };
  const answerWords = (p: { from: number; to: number }) =>
    ctx.teamId === p.to ? 'answer' : ctx.teamId === p.from ? 'they answer' : 'answer due';
  const peaceWar = (p: { from: number; to: number }) => ctx.teamId === p.from || ctx.teamId === p.to
    ? `your war with ${empire(ctx.teamId === p.from ? p.to : p.from)}`
    : `the war between ${both(empire(p.from), empire(p.to))}`;
  const peaceDetails = (p: { kind?: string; from: number; to: number; required_teams?: number[] }, accepted = false) => {
    if ((p.kind ?? 'Peace') !== 'Peace' || !p.required_teams?.length) return [];
    const continued = (ctx.peaceContinuing?.(p.from, p.to) ?? []).map(([a, b]) => {
      const owner = a === ctx.teamId || b === ctx.teamId ? ctx.teamId : [a, b].includes(p.from) ? p.from : p.to;
      const enemy = a === owner ? b : a;
      return owner === ctx.teamId ? `Your war with ${empire(enemy)} continues.`
        : `The war between ${both(empire(owner!), empire(enemy))} continues.`;
    });
    return [[`Peace ${accepted ? 'ended' : 'would end'} only ${peaceWar(p)}.`,
      ...continued, accepted ? 'Both teams agreed.' : 'Both teams must agree.'].join(' ')];
  };
  const rename = (text: string) => {
    const subject = ctx.renameSubject?.(text) ?? text;
    return ctx.renamePlayers?.(subject) ?? subject;
  };
  // Core names a team by its players' names ("Alex & Blake"): find which side that is.
  const teamByLabel = (label: string, teams: number[]) => teams.find((t) =>
    (ctx.teamPlayers?.(t) ?? []).map((id) => ctx.playerName(id)).join(' & ') === label);
  const terms = allianceTerms();
  const sideName = (t: number) => (t === ctx.teamId ? 'you' : empire(t));
  switch (e.type) {
    case 'CityBombarded': {
      const whose = e.owner === ctx.me ? 'Your city' : `${possessiveOf(who(ctx, e.owner))} city`;
      const killed = e.population_lost === 1 ? '1 population' : `${e.population_lost} population`;
      // Rules 147: air strikes that outlasted the garrison (including the killing strike with damage to spare).
      const over = e.overkill ?? 0;
      const how = over > 0 && over === e.population_lost ? 'air strikes spilling past its garrison' : 'bombardment';
      const overRule = 'An air strike that kills a fallen city\'s garrison with damage to spare, or a later strike that turn, kills 1 population.';
      return line('combat', `${whose} ${ctx.cityName(e.city)} lost ${killed} to ${e.by === ctx.me ? 'your' : possessiveOf(who(ctx, e.by))} ${how}: ${e.population_left} left`, {
        at: e.at, players: [e.by, e.owner], weight: mine(e.owner) ? 2 : 1,
        tone: mine(e.owner) ? 'bad' : mine(e.by) ? 'good' : 'neutral',
        details: [over > 0
          ? (mine(e.owner) ? `${overRule} Fighters or an Air Defence stop strikes.` : overRule)
          : mine(e.owner) ? 'A unit inside takes the hits first.' : 'Each hit on a city at 0 health with nobody in it kills 1 population.'],
      });
    }
    case 'CityRazed': {
      if (e.bombed) {
        const cityLabel = ctx.cityName(e.city) === 'a city' ? at(ctx, e.at) : ctx.cityName(e.city);
        const bombed = ctx.events?.find((x): x is Extract<Event, { type: 'CityBombarded' }> => x.type === 'CityBombarded' && x.city === e.city);
        const over = bombed?.overkill ?? 0;
        const killed = bombed && bombed.population_lost > 1 ? `its last ${bombed.population_lost} population` : 'its last population';
        const how = bombed
          ? (over > 0 && over === bombed.population_lost ? 'air strikes spilling past its garrison' : 'bombardment')
          : null;
        const reason = how ? `${killed} killed by ${how}` : 'its last population was killed';
        const overRule = 'An air strike that kills a fallen city\'s garrison with damage to spare, or a later strike that turn, kills 1 population.';
        const details = bombed
          ? [over > 0
            ? (mine(e.from) ? `${overRule} Fighters or an Air Defence stop strikes.` : overRule)
            : mine(e.from) ? 'A unit inside takes the hits first.' : 'Each hit on a city at 0 health with nobody in it kills 1 population.']
          : undefined;
        return line(mine(e.from) && !mine(e.by) ? 'losses' : 'combat', `${who(ctx, e.by)} destroyed ${e.from === ctx.me ? 'your' : possessiveOf(who(ctx, e.from))} city ${cityLabel}: ${reason}`, {
          at: e.at, players: [e.by, e.from], weight: 2,
          tone: mine(e.from) ? 'bad' : mine(e.by) ? 'good' : 'neutral',
          ...(details ? { details } : {}),
        });
      }
      if (e.ordered) return line('combat', `${who(ctx, e.by)} razed ${at(ctx, e.at)}${e.sack_gold === undefined ? '' : ` and gained ${e.sack_gold} Gold`}`, {
        at: e.at, players: [e.by, e.from], weight: mine(e.by) ? 2 : 1,
        tone: mine(e.by) ? 'neutral' : 'bad',
      });
      const took = [
        ...(e.sack_gold === undefined ? [] : [`carried off ${e.sack_gold} Gold`]),
        ...(e.camp === undefined ? [] : ['raised a warband camp near the ruins']),
      ];
      const list = took.length > 1 ? `${took.slice(0, -1).join(', ')} and ${took[took.length - 1]}` : took[0];
      return line(mine(e.from) && !mine(e.by) ? 'losses' : 'combat', `${who(ctx, e.by)} ${isBarbarian(e.by) ? 'burned' : 'sacked'} ${e.from === ctx.me ? 'your' : possessiveOf(who(ctx, e.from))} city ${at(ctx, e.at)}${list ? ` and ${list}` : ''}`, {
        at: e.at, players: [e.by, e.from], weight: mine(e.by) || mine(e.from) ? 2 : 1,
        tone: mine(e.from) ? 'bad' : mine(e.by) ? 'good' : 'neutral',
        details: [
          ...(e.camp === undefined ? [] : [`The new Celtic warband camp stands ${at(ctx, e.camp)}.`]),
        ],
      });
    }
    case 'CityRazeTick': {
      const cityLabel = ctx.cityName(e.city) === 'a city' ? at(ctx, e.at) : ctx.cityName(e.city);
      const turns = e.population_left === 1 ? '1 turn left' : `${e.population_left} turns left`;
      const goldPart = e.gold && e.gold > 0 ? ` (+${e.gold} Gold)` : '';
      const subject = e.owner === ctx.me ? 'You are' : `${who(ctx, e.owner)} ${isOrAre(who(ctx, e.owner))}`;
      return line('combat', `${subject} razing ${cityLabel}: −1 population (${e.population_left} left, ${turns})${goldPart}`, {
        at: e.at, players: [e.owner, e.from], weight: mine(e.owner) || mine(e.from) ? 2 : 1,
        tone: mine(e.owner) ? 'neutral' : 'bad',
        details: [
          e.owner === ctx.me
            ? 'Growth is paused while razing. Turn Raze off in the city panel to stop.'
            : 'Capturing the city clears razing and cancels that turn’s raze loss.',
        ],
      });
    }
    case 'TreatyActivated': {
      const r = e.relation;
      const until = r.security?.protected_until;
      const upkeep = terms ? `${terms.upkeep} Gold a turn for every city it owns, and never less than ${terms.upkeep} Gold` : 'Gold for each owned city every turn';
      return diplomacyLine(`Alliance ${between(r.a, r.b)} signed · begins turn ${r.effective_turn}`, { weight: 2,
        details: [ALLIANCE_SHARES, `Each empire pays ${upkeep}.`, 'Neither pays while either ally is at War with an empire close to winning.',
          ...(until ? [`Protected until turn ${until}: leaving before then costs ${terms ? `${terms.breachCost} Gold` : 'Gold'} and is a betrayal.`] : [])] });
    }
    // Deals: Open Borders let each side's units enter the other's land at Peace.
    case 'BordersOpened': return diplomacyLine(`Open Borders ${between(e.a, e.b)} begin.`, { weight: 2, treaty: 'OpenBorders',
      details: [[e.a, e.b].includes(ctx.teamId ?? -1) ? 'Your units may enter their land, and theirs may enter yours.' : 'Their units may enter each other’s land.'] });
    case 'BordersClosed': {
      // Short, as the opening line: who closed them, or why they lapsed.
      const ours = [e.a, e.b].includes(ctx.teamId ?? -1);
      const closed = e.reason.endsWith('closed the borders');
      const why = closed ? `${rename(e.reason)}.` : e.reason === 'They went to War' ? 'War.'
        : e.reason.startsWith('They signed an Alliance') ? 'the Alliance includes them.' : 'an empire fell.';
      const text = closed && ours ? why : `Open Borders ${between(e.a, e.b)} end: ${why}`;
      return diplomacyLine(text, { weight: 2, treaty: 'OpenBorders',
        ...(ours && closed ? { details: ['Units already inside may stay, but can’t attack, heal or fortify there.'] } : {}) });
    }
    case 'TreatyEnded': {
      // "<team> left the Alliance": named from the viewer's side. An ally leaving you is bad news.
      const left = /^(.*) left the Alliance$/.exec(e.reason);
      const leaver = left ? teamByLabel(left[1], [e.a, e.b]) : undefined;
      if (leaver === undefined) {
        const reason = rename(e.reason);
        return diplomacyLine(`${treaty(e.treaty_id)} ${between(e.a, e.b)} ended turn ${e.effective_turn}${reason === 'Alliance ended' || reason === 'Alliance broken' ? '' : `: ${reason}`}`, { weight: 2 });
      }
      const stayer = leaver === e.a ? e.b : e.a;
      return diplomacyLine(`${cap(sideName(leaver))} left the Alliance with ${sideName(stayer)} · turn ${e.effective_turn}`, {
        weight: 2, tone: stayer === ctx.teamId ? 'bad' : 'neutral',
        details: ['Sight is no longer shared and borders close: both teams are at Peace.'],
      });
    }
    // Broken against you, it is "with you": `between` names the other side, which is the breaker itself.
    case 'TreatyBreached': return diplomacyLine(`${who(ctx, e.player)} broke the Alliance ${e.with === ctx.teamId ? 'with you' : between(e.by, e.with)} early · ${e.cost} Gold · turn ${e.effective_turn}`, {
      weight: 2,
      details: [`Leaving within ${terms.protectedTurns} turns of signing costs the leaver ${e.cost} Gold.`],
      // Broken against you, it is bad news; breaking it yourself cost your Gold.
      tone: e.with === ctx.teamId || mine(e.player) ? 'bad' : 'neutral',
    });
    case 'TreatyPayment': return line('economy', `${e.player === ctx.me ? 'Paid' : `${who(ctx, e.player)} paid`} ${e.gold} Gold: ${e.cause}`, {
      players: [e.player], weight: 1, tone: mine(e.player) ? 'bad' : 'neutral',
    });
    case 'AllianceBetrayed': {
      const b = e.betrayal;
      const them = b.by === ctx.teamId ? 'you' : 'them';
      return diplomacyLine(`${cap(sideName(b.by))} betrayed ${sideName(b.against)}: ${sideName(b.against)} won't ally with ${them} until turn ${b.until}`, {
        weight: 2,
        details: [`Leaving an Alliance within ${terms.protectedTurns} turns of signing, declaring war on an ally, or declaring war on an empire you owe Gold a turn to is a betrayal: the betrayed team won't ally with the betrayer for ${b.until - b.turn} turns.`],
        // Betrayed, you lost an ally; betraying, you're shut out of an Alliance with them. Both cost you.
        tone: b.against === ctx.teamId || b.by === ctx.teamId ? 'bad' : 'neutral',
      });
    }
    case 'Coalition': {
      const against = sideName(e.target);
      const you = e.target === ctx.teamId;
      const involved = e.team === ctx.teamId || e.target === ctx.teamId;
      const text = e.change.kind === 'Joined' ? `${cap(sideName(e.team!))} joined the coalition against ${against}`
        : e.change.kind === 'Left' ? `${cap(sideName(e.team!))} left the coalition against ${against}`
        : e.change.kind === 'Launched' ? `The coalition against ${against} declared War`
        : `The coalition against ${against} broke up`;
      const why = e.change.kind === 'Launched' ? {
        Strength: you ? 'The members had as many army points near you as you had.' : `The members had as many army points near them as ${against} had.`,
        Hold: `${cap(against)} started counting down to victory.`,
        Attacked: `${cap(against)} declared War on a member.`,
      }[e.change.reason] : null;
      return diplomacyLine(text, {
        weight: e.change.kind === 'Launched' || involved ? 2 : 1,
        details: why ? [why] : [],
        tone: e.target === ctx.teamId && e.change.kind !== 'Left' && e.change.kind !== 'Dissolved' ? 'bad' : 'neutral',
      });
    }
    case 'WarDeclared': {
      const team = (id: number) => withThe(ctx.teamName?.(id) ?? `Team ${id}`);
      const r = e.relation;
      if (ctx.turn !== undefined && r.effective_turn === ctx.turn) {
        // Surprise war (G20): no treaty, so it started this turn, before any combat.
        const victim = ctx.teamId !== undefined && [r.a, r.b].includes(ctx.teamId) && !r.declarers.includes(ctx.teamId);
        if (victim) {
          const by = r.declarers[0];
          const theirs = (owner: PlayerId) => r.declarers.some((t) => (ctx.teamPlayers?.(t) ?? []).includes(owner));
          const hit = (ctx.events ?? []).find((x) => (x.type === 'Battle' && theirs(x.attacker_owner) && x.defender.kind === 'Unit' && mine(x.defender.owner))
            || (x.type === 'SettlerCaptured' && theirs(x.to) && mine(x.from)));
          const what = hit?.type === 'Battle' && hit.defender.kind === 'Unit'
            ? `attacked ${unitLabel(ctx, hit.defender.unit, hit.defender.owner, hit.defender.unit_kind).replace(/^Your /, 'your ')} ${at(ctx, hit.at)}`
            : hit?.type === 'SettlerCaptured' ? `captured your Settler ${at(ctx, hit.at)}` : 'on you';
          return diplomacyLine(`${empire(by)} declared war ${hit ? 'and ' : ''}${what}`, {
            weight: 2, tone: 'bad',
            details: ['No treaty stood between you, so the declaration took effect at once (a surprise war).'],
          });
        }
        return diplomacyLine(`War: ${both(team(r.a), team(r.b))} · started this turn`, {
          weight: 2, tone: 'neutral', details: [`Declared by ${r.declarers.map(team).join(' and ')}.`,
            r.declarers.includes(ctx.teamId ?? -1)
              ? 'No treaty stood between you, so the war began at once and the attacks you ordered took place this turn.'
              : 'No treaty stood between them, so the war began at once and the attacks they ordered took place this turn.'],
        });
      }
      const onYou = ctx.teamId !== undefined && [r.a, r.b].includes(ctx.teamId) && !r.declarers.includes(ctx.teamId);
      return diplomacyLine(`War: ${both(team(r.a), team(r.b))} · begins turn ${r.effective_turn}`, {
        weight: 2, tone: onYou ? 'bad' : 'neutral', details: [`Declared by ${r.declarers.map(team).join(' and ')}.`,
          `Turn ${r.effective_turn - 1} played out at Peace. Both teams can plan before the first combat in turn ${r.effective_turn}.`],
      });
    }
    case 'WarJoined': {
      // `e.team` went to war with the other side of the relation, for its ally `e.ally`: it defended
      // an ally the enemy attacked (the enemy declared), or answered its ally's call to arms.
      const enemy = e.relation.a === e.team ? e.relation.b : e.relation.a;
      const name = empire;
      const you = ctx.teamId;
      const defended = e.relation.declarers.includes(enemy);
      const alliedNow = (ctx.events ?? []).some((event) => event.type === 'TreatyActivated'
        && event.relation.state === 'Alliance'
        && ((event.relation.a === e.team && event.relation.b === e.ally)
          || (event.relation.b === e.team && event.relation.a === e.ally)));
      if (alliedNow && enemy === you) {
        return diplomacyLine(`${name(e.team)} allied with ${name(e.ally)} and joined ${pluralName(label(e.ally)) ? 'their' : 'its'} war against you`, {
          weight: 2, tone: 'bad', details: ['Allies defend each other at once.'],
        });
      }
      const text = defended
        ? (e.team === you ? `You came to the defence of ${name(e.ally)} against ${name(enemy)}`
          : enemy === you ? `${name(e.team)} came to the defence of ${name(e.ally)} against you`
          : e.ally === you ? `${name(e.team)} came to your defence against ${name(enemy)}`
          : `${name(e.team)} came to the defence of ${name(e.ally)} against ${name(enemy)}`)
        : (e.team === you ? `You joined ${possessiveOf(name(e.ally))} war on ${name(enemy)}`
          : enemy === you ? `${name(e.team)} joined ${possessiveOf(name(e.ally))} war on you`
          : e.ally === you ? `${name(e.team)} joined your war on ${name(enemy)}`
          : `${name(e.team)} joined ${possessiveOf(name(e.ally))} war on ${name(enemy)}`);
      return diplomacyLine(`${text} · started turn ${e.relation.effective_turn}`, {
        weight: 2, tone: enemy === you ? 'bad' : e.ally === you ? 'good' : 'neutral',
        details: [defended ? 'Allies defend each other at once: an ally that is attacked is joined by its allies the same turn.'
          : 'This ally answered the call to arms and joined the war.'],
      });
    }
    case 'CallToArms': {
      const { ally, target, team } = e.call;
      const text = team === ctx.teamId ? `${empire(ally)} ${verbFor(label(ally), 'call')} you to arms against ${empire(target)}`
        : ally === ctx.teamId ? `You called ${empire(team)} to arms against ${empire(target)}`
        : `${empire(ally)} called ${empire(team)} to arms against ${empire(target)}`;
      return diplomacyLine(`${text} · answer by turn ${e.call.respond_by}`, {
        weight: team === ctx.teamId ? 2 : 1, ...(team === ctx.teamId ? { openInboxTeam: ally } : {}),
        details: ['Joining puts the team at War with the target. Declining keeps the Alliance and the Peace, with no penalty.'],
      });
    }
    case 'CallAnswered': {
      const { ally, target, team } = e.call;
      const who = team === ctx.teamId ? 'You' : empire(team);
      const text = e.joined ? `${who} joined ${ally === ctx.teamId ? 'your' : possessiveOf(empire(ally))} war on ${empire(target)}`
        : `${who} declined ${ally === ctx.teamId ? 'your' : possessiveOf(empire(ally))} call to arms against ${empire(target)}`;
      return diplomacyLine(`${text} · turn ${e.effective_turn}`, {
        weight: 1, tone: e.joined && ally === ctx.teamId ? 'good' : !e.joined && ally === ctx.teamId ? 'bad' : 'neutral',
        ...(e.joined ? {} : { details: ['The Alliance stands and the Peace with the target stays.'] }),
      });
    }
    case 'CallLapsed': {
      const { ally, target, team } = e.call;
      const text = team === ctx.teamId ? `The call to arms from ${empire(ally)} against ${empire(target)} ended`
        : ally === ctx.teamId ? `Your call to arms to ${empire(team)} against ${empire(target)} ended`
        : `The call to arms from ${empire(ally)} to ${empire(team)} against ${empire(target)} ended`;
      return diplomacyLine(`${text}: ${rename(e.reason)}`, { weight: 1 });
    }
    case 'PeaceEstablished': {
      const r = e.relation;
      const team = (id: number) => withThe(ctx.teamName?.(id) ?? `Team ${id}`);
      return diplomacyLine(`Peace: ${both(team(r.a), team(r.b))} · begins turn ${r.effective_turn}`, {
        weight: 2, details: [`Guaranteed through turn ${r.guarantee_until - 1}. Earliest new War: turn ${r.guarantee_until}.`,
          'Borders are closed. Units left inside may stay, but can’t attack, heal or fortify there. Each move must bring them closer to an exit.'],
      });
    }
    case 'ProposalCreated': return diplomacyLine(`${offerFrom(e.proposal)}${dealGold(e.proposal)} · ${answerWords(e.proposal)} by turn ${e.proposal.respond_by}`, { weight: 1, details: peaceDetails(e.proposal), ...(ctx.teamId === e.proposal.to ? { openInboxTeam: e.proposal.from } : {}) });
    case 'ProposalAccepted': case 'ProposalRejected': case 'ProposalWithdrawn': case 'ProposalExpired':
      return diplomacyLine(`${offer(e.proposal)} ${e.type === 'ProposalRejected' ? 'declined' : e.type.slice(8).toLowerCase()}${e.type === 'ProposalAccepted' && e.proposal.kind === 'Peace' && e.proposal.required_teams?.length ? ` · ended ${peaceWar(e.proposal)}` : ''} · turn ${e.effective_turn}`, { weight: 1, details: e.type === 'ProposalAccepted' ? peaceDetails(e.proposal, true) : [] });
    case 'ProposalInvalidated': return diplomacyLine(e.reason === COUNTERED ? `${offerFrom(e.proposal)} answered with a counter-offer` : `${offer(e.proposal)} ended: ${rename(e.reason)}`, { weight: 1 });
    case 'OrderSuperseded': return diplomacyLine(`${possessive(ctx, e.decision.player)} diplomatic order was dropped; ${whom(ctx, e.decision.winner)} gave the order that was used`, {
      weight: 1, players: [e.decision.player, e.decision.winner], details: [
        `The lower-numbered seat's order is used. ${e.decision.winner_order.type} was used; ${e.decision.order.type} was dropped.`,
      ],
    });
    case 'UnitMoved':
      if (!e.from || !e.to) {
        const action = e.to ? `entered sight ${at(ctx, e.to)}` : e.from ? `left sight ${at(ctx, e.from)}` : 'moved beyond sight';
        return line('movement', `${unitLabel(ctx, e.unit, e.owner)} ${action}`, { at: e.to ?? e.from, players: [e.owner] });
      }
      return line('movement', `${unitLabel(ctx, e.unit, e.owner)} moved 1 tile, now ${at(ctx, e.to)}`, {
        at: e.to,
        players: [e.owner],
      });
    case 'MoveBlocked':
      // A pursuit whose quarry rode away or took shelter in a city: an orders line, not a block.
      if (/ (rode away|took shelter in a city) before your .+ reached it\.$/.test(e.reason)) {
        return line('orders', rename(e.reason), {
          at: e.at,
          players: [e.owner],
          weight: mine(e.owner) ? 2 : 0,
          tone: toneFor(e.owner, false),
        });
      }
      // Supported defence: a move into your own held city supports it when the city is attacked, and stands by otherwise.
      {
        const supported = e.owner === ctx.me && e.toward ? ctx.ownCityAt?.(e.toward) ?? null : null;
        if (supported && e.reason === CITY_HELD_REASON) {
          return line('combat', `${unitLabel(ctx, e.unit, e.owner)} supported ${supported} from beside it`, {
            at: e.at, players: [e.owner], weight: 1,
            details: ['Supporters share the city\'s damage and fight back from their own tile. If the garrison falls, a supporter takes its place.'],
          });
        }
        if (supported && (e.reason.startsWith(MOVE_STOPPED_PREFIX) || e.reason.startsWith(FRIEND_BLOCK_PREFIX))) {
          const stopped = e.reason.startsWith(MOVE_STOPPED_PREFIX);
          return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stayed beside ${supported}: nobody attacked it${stopped ? '. Needs orders' : ''}`, {
            at: e.at, players: [e.owner], weight: stopped ? 2 : 1, tone: 'neutral',
            details: [stopped ? 'Support lasts one turn. Order it again while enemies can reach the city.'
              : 'Support lasts one turn. The order ends after a second quiet turn.'],
          });
        }
      }
      // Core's stop after repeated blocked turns: the unit needs orders, so it is news, not movement.
      if (e.reason.startsWith(MOVE_STOPPED_PREFIX)) {
        // Core gives the blocked tile as map coordinates: name it by the nearest city, or not at all when none is known.
        const why = rename(e.reason.slice(MOVE_STOPPED_PREFIX.length)).replace(/ at \d+,\d+$/, () => (e.toward && ctx.place?.(e.toward) ? ` ${at(ctx, e.toward)}` : ''));
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stopped and needs orders: ${why}`, {
          at: e.at,
          players: [e.owner],
          weight: mine(e.owner) ? 2 : 0,
          tone: toneFor(e.owner, false),
        });
      }
      // A move onto a unit of a team at Peace never attacks it: say so plainly, never as hidden movement.
      if (e.reason.startsWith(PEACE_BLOCK_PREFIX) && mine(e.owner)) {
        const isCity = e.reason === PEACE_CITY_REASON;
        const atPeace = `${e.owner === ctx.me ? "you're" : "they're"} at Peace`;
        const why = isCity ? `${atPeace} with its owner` : `${rename(e.reason.slice(PEACE_BLOCK_PREFIX.length))} is there and ${atPeace}`;
        const kind = ctx.unitKind(e.unit);
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} couldn't enter ${e.toward ? location(ctx, e.toward) : 'the tile'}: ${why}`, {
          at: e.at, players: [e.owner], weight: 2, tone: 'neutral',
          details: e.owner !== ctx.me ? [] : [kind && !UNIT_STATS[kind].military ? 'Give this unit a new order.'
            : 'A move never attacks at Peace. Declare War to attack, or give this unit a new order.'],
        });
      }
      // Units of teams not at War stepped onto one tile: the stronger moved in, nobody fought.
      if (e.reason.startsWith(OUTMATCHED_PREFIX)) {
        const reason = rename(e.reason.slice(OUTMATCHED_PREFIX.length)).replace(/([ (])-(\d)/g, '$1−$2');
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} couldn't enter ${e.toward ? location(ctx, e.toward) : 'the tile'}: ${reason}`, {
          at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 0, tone: 'neutral',
          details: [mine(e.owner)
            ? 'Empires not at War never fight over a tile: the stronger side moves in. This unit stayed put and keeps its order; give it a new route.'
            : 'Empires not at War never fight over a tile: the stronger side moves in. This unit stayed put.'],
        });
      }
      // An attack never walks away from its target to go around the enemies in front of it.
      if (e.reason === ENEMIES_IN_THE_WAY) {
        const place = e.toward ? ctx.place?.(e.toward) : null;
        const target = !place ? 'its target' : place.includes(' of ') ? `its target, ${place}` : place;
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} held: enemies block the way to ${target}. Needs orders.`, {
          at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 0, tone: 'neutral',
          ...(mine(e.owner) ? { details: ['An attack never walks away from its target. Attack the enemy in the way, or give a new order.'] } : {}),
        });
      }
      // A friend held a tile on the route (core `stayed_reason`): name it, from the viewer's side.
      if (e.reason.startsWith(FRIEND_BLOCK_PREFIX) && e.reason.includes(', which ') && mine(e.owner)) {
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} was blocked ${e.at ? at(ctx, e.at) : 'beyond sight'} by ${rename(e.reason.slice(FRIEND_BLOCK_PREFIX.length))}`, {
          at: e.at, players: [e.owner], weight: 2, tone: toneFor(e.owner, false),
          details: ['Routes go around your units that stay put whenever a free route exists; this turn there was none. Move the blocking unit or give this one another route.'],
        });
      }
      return line('movement', `${unitLabel(ctx, e.unit, e.owner)} was blocked ${e.at ? at(ctx, e.at) : 'beyond sight'}`, {
        at: e.at,
        players: [e.owner],
        // Core's reason is written for the unit's owner ("against your 30"); for anyone else's unit, name the owner.
        details: [capEmpire(e.owner === ctx.me ? rename(e.reason) : rename(e.reason).replace(/ against your /, ` against ${possessive(ctx, e.owner)} `))
          .replace(/^you /, 'You ')],
        weight: mine(e.owner) ? 1 : 0,
      });
    case 'AttackPursuit': {
      const prey = unitLabel(ctx, e.target, e.target_owner, e.target_kind);
      const own = unitLabel(ctx, e.unit, e.owner).replace(/^Your /, 'your ');
      const where = e.target_at ? ` ${at(ctx, e.target_at)}` : '';
      const base = { at: e.target_at ?? e.at, players: [e.owner, e.target_owner] };
      switch (e.outcome) {
        case 'Followed': return line('orders', `${prey} slipped away; ${own} followed but couldn't reach it this turn. Needs orders.`, {
          ...base, at: e.at, weight: 2, tone: toneFor(e.owner, false), details: [ONE_TURN_ATTACK],
        });
        case 'OutOfReach': return line('orders', `${cap(own)} couldn't reach ${prey}${where} this turn. Needs orders.`, {
          ...base, at: e.at, weight: 2, details: [ONE_TURN_ATTACK],
        });
        case 'Attacked': return line('combat', `${prey} slipped away; ${own} followed and attacked it${where}`, { ...base, weight: 1 });
        case 'LostSight': return line('orders', `${prey} slipped away; ${own} lost sight of it and needs orders`, {
          ...base, at: e.at, weight: 2, tone: toneFor(e.owner, false),
        });
        case 'AwaitingWar': return line('combat', `${own.replace(/^your /, 'Your ')} will attack ${prey}${where} when War starts next turn`, { ...base, weight: 1 });
      }
      break;
    }
    case 'CityReinforced': {
      // Reinforcing your own city goes first: the unit was the garrison the enemy's attack met.
      const events = ctx.events ?? [];
      const lost = events.some((x) => x.type === 'UnitDestroyed' && x.unit === e.unit);
      const fell = events.some((x) => x.type === 'CityCaptured' && x.city === e.city);
      const city = ctx.cityName(e.city);
      const unit = cap(unitLabel(ctx, e.unit, e.owner, e.unit_kind));
      const text = fell
        ? `${unit} reached ${city} first and fought as its garrison, but the city fell`
        : lost
          ? `${unit} reached ${city} first and fought as its garrison until it was destroyed`
          : `${unit} reached ${city} first and held it`;
      return line('combat', text, {
        at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 1,
        tone: mine(e.owner) ? (fell || lost ? 'bad' : 'good') : 'neutral',
        details: ['A unit stepping into its own city arrives before an enemy attack on it and becomes the garrison that attack meets: the city\'s health absorbs first, then the garrison fights.'],
      });
    }
    case 'Bounce':
      return line('movement', `${e.units.length} units tried to enter ${location(ctx, e.tile)} at once, so all stayed where they were`, {
        at: e.tile,
        details: ['They couldn\'t all fit on that tile, so none of them moved in. Each keeps its destination.'],
      });
    case 'Battle': return battleLine(e, ctx, mine);
    case 'UnitDestroyed': {
      // Name who did it and from where, from this turn's battle, when the viewer saw it.
      const fight = (ctx.events ?? []).find((x): x is Battle => x.type === 'Battle'
        && ((x.defender.kind === 'Unit' && x.defender.unit === e.unit && x.defender_hp_after <= 0)
          || (x.attacker === e.unit && x.attacker_hp_after <= 0)));
      const killer = fight && (fight.attacker === e.unit ? null : fight);
      const by = killer
        ? typeof killer.attacker === 'number'
          ? ` by ${unitLabel(ctx, killer.attacker, killer.attacker_owner).replace(/^Your /, 'your ')}${battleFrom(killer, mine)}`
          : ` by ${killer.attacker_owner === ctx.me ? '' : `${possessiveOf(who(ctx, killer.attacker_owner))} city `}${ctx.cityName(killer.attacker.city)}`
        : '';
      const other = fight ? (fight.attacker === e.unit ? fight.defender.owner : fight.attacker_owner) : null;
      const baseLabel = unitLabel(ctx, e.unit, e.owner, e.unit_kind);
      const subject = e.unit_name
        ? `${e.unit_name} (${baseLabel.replace(/^Your /, 'your ')})`
        : baseLabel;
      // When a battle line precedes this loss, name the battle tile so both lines give the same place (#2153).
      const placeAt = fight ? fight.at : e.at;
      // Your own units lost lead the report under Losses (#2097): never only a line among the fighting.
      return line(mine(e.owner) ? 'losses' : 'combat', `${subject} was destroyed ${at(ctx, placeAt)}${by}`, {
        at: placeAt,
        from: killer ? (killer.attacker_at ?? null) : null,
        players: [e.owner],
        weight: mine(e.owner) ? 2 : 1,
        tone: mine(e.owner) ? 'bad' : other !== null && mine(other) ? 'good' : 'neutral',
        ...(e.unit_name ? { literalPrefix: e.unit_name } : {}),
      });
    }
    case 'UnitAwakened':
      return line('orders', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} woke: enemy military in sight within movement range. Needs orders.`, {
        at: e.at, players: [e.owner], weight: 2, tone: 'neutral',
      });
    case 'UnitHealed':
      return line('orders', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} healed to full. Needs orders.`, {
        at: e.at, players: [e.owner], weight: 1, tone: 'good', icon: 'mark-heal',
      });
    case 'HealStopped':
      return line('orders', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} stopped healing: closed foreign territory. Needs orders.`, {
        at: e.at, players: [e.owner], weight: 2, tone: 'neutral',
      });
    case 'AutomationStopped':
      return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stopped auto-explore: ${STOP_REASON[e.reason]}. Needs orders.`, {
        at: e.at, players: [e.owner], weight: 2, tone: 'neutral',
      });
    case 'ProvinceFormed':
      return line('cities', `${who(ctx, e.owner)} formed a province seated at ${e.name}`, {
        at: e.at, players: [e.owner], weight: 2, tone: toneFor(e.owner),
      });
    case 'CityDispositionSet': {
      const verb = e.disposition === 'Annex' ? 'annexed' : e.disposition === 'Occupy' ? 'occupied' : 'began razing';
      return line('cities', `${who(ctx, e.owner)} ${verb} ${ctx.cityName(e.city)}`, {
        at: ctx.cityPos(e.city), players: [e.owner], weight: 2, tone: toneFor(e.owner),
      });
    }
    case 'UnitDisbanded':
      // The reason is the news: never hide it behind the expander (F10).
      return line('orders', `${unitLabel(ctx, e.unit, e.owner)} was disbanded${e.reason === 'Disbanded by order' ? '' : `: ${e.reason}`}`, {
        players: [e.owner],
        tone: toneFor(e.owner, false),
      });
    case 'SettlerCaptured':
      if (isBarbarian(e.from)) {
        return line('combat', `${who(ctx, e.to)} freed a captive Settler from the barbarians ${at(ctx, e.at)}`, {
          at: e.at, players: [e.to], weight: 2, tone: toneFor(e.to),
        });
      }
      return line('combat', `${who(ctx, e.to)} captured ${e.from === ctx.me ? 'your' : possessiveOf(who(ctx, e.from))} Settler ${at(ctx, e.at)}`, {
        at: e.at,
        players: [e.from, e.to],
        weight: 2,
        tone: mine(e.to) ? 'good' : mine(e.from) ? 'bad' : 'neutral',
      });
    case 'CityFounded':
      return line('cities', `${who(ctx, e.owner)} founded ${e.name}`, {
        at: e.at,
        players: [e.owner],
        weight: mine(e.owner) ? 2 : 1,
        tone: toneFor(e.owner),
      });
    case 'FlowerWars':
      return line('cities', `Flower Wars: ${ctx.cityName(e.city)} gains 1 population (now ${e.population})`, { at: ctx.cityPos(e.city), players: [e.owner], weight: 1, tone: toneFor(e.owner) });
    case 'CityGrew': {
      // Name what the new population unlocks (e.g. the Settler at 2), so growth is never a surprise.
      const unlocked = mine(e.owner) ? ctx.growthUnlocks?.(e.city, e.population) : null;
      return line('cities', `${ctx.cityName(e.city)} grew to ${e.population} population${unlocked ? ` · unlocks ${unlocked}` : ''}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: unlocked ? 2 : 0,
        tone: toneFor(e.owner),
      });
    }
    case 'CityStarved':
      return line('cities', `${ctx.cityName(e.city)} is starving: population fell to ${e.population}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: 1,
        tone: toneFor(e.owner, false),
      });
    case 'CityCaptured': {
      // A combined assault that broke the city and its garrison in one stage is one line.
      const assault = combinedAssaults(ctx.events ?? []).get(assaultKey({ kind: 'City', city: e.city, owner: e.from }));
      const garrisonLost = (ctx.events ?? []).some((x) => x.type === 'UnitDestroyed' && x.owner === e.from
        && hexEq(x.at, ctx.cityPos(e.city)));
      const bounty = e.bounty ? ` and seized ${e.bounty} Gold` : '';
      // A city coming home to its founder keeps all its population (core `battle.rs::capture_city`).
      const home = ctx.cityFounder?.(e.city) === e.to;
      const homeText = home ? '. The city came home with its full population' : '';
      const text = assault
        ? `${ctx.cityName(e.city)} fell to a combined assault by ${assaultForce(ctx, assault)}; ${garrisonLost ? 'its garrison was destroyed and the city captured' : 'the city was captured'}${bounty}${homeText}. The attackers shared its counterattack: ${counterSplit(assault)}`
        : home
          ? `${who(ctx, e.to)} retook ${ctx.cityName(e.city)} from ${whom(ctx, e.from)} with its full population${bounty}`
          : `${who(ctx, e.to)} captured ${ctx.cityName(e.city)} from ${whom(ctx, e.from)}${bounty}`;
      return line(mine(e.from) && !mine(e.to) ? 'losses' : 'combat', text, {
        at: ctx.cityPos(e.city),
        players: [e.from, e.to],
        weight: 2,
        tone: mine(e.to) ? 'good' : mine(e.from) ? 'bad' : 'neutral',
        details: [
          ...(assault ?? []).map((b) => `${cap(unitLabel(ctx, b.attacker as number, b.attacker_owner))} dealt ${b.damage_to_defender} and took ${b.damage_to_attacker}.`),
          home
            ? `It resists for ${CAPTURE_RESISTANCE_TURNS} turns (no output).`
            : `Captured cities lose half their population (never below 1) and resist for ${CAPTURE_RESISTANCE_TURNS} turns (no output).`,
        ],
      });
    }
    case 'WallsBreached': {
      const by = e.by ?? null;
      const text = mine(e.owner)
        ? `${ctx.cityName(e.city)}'s Walls fell. Build Walls again when the attack is over.`
        : by != null && mine(by)
          ? `You broke ${ctx.cityName(e.city)}'s Walls. ${ctx.cityName(e.city)} can no longer fire.`
          : `${ctx.cityName(e.city)}'s Walls fell.`;
      return line('combat', text, {
        at: ctx.cityPos(e.city), players: by != null ? [e.owner, by] : [e.owner], weight: 2,
        tone: mine(e.owner) ? 'bad' : by != null && mine(by) ? 'good' : 'neutral',
        details: ['Broken Walls are gone for good: the city stops firing and must build Walls again.'],
      });
    }
    case 'AthensCityCaptured':
      return line('science', mine(e.to)
        ? `Captured ${ctx.cityName(e.city)} from Athens: you gain one free technology. Choose it.`
        : `${who(ctx, e.to)} captured ${ctx.cityName(e.city)} from Athens: one free technology`, {
        at: ctx.cityPos(e.city), players: [e.from, e.to], weight: 2,
        tone: mine(e.to) ? 'good' : mine(e.from) ? 'bad' : 'neutral',
        details: ['The captor chooses any technology whose prerequisites it has met. Each empire can earn this reward once per city.'],
      });
    case 'SpartaConquest':
      return line('combat', `Spartan units healed by the conquest of ${ctx.cityName(e.city)}`, {
        at: ctx.cityPos(e.city), players: [e.player], weight: 2, tone: toneFor(e.player),
        details: [`${e.units_healed} wounded units healed within two tiles.`],
      });
    case 'BuildingDismantled':
      return line('cities', `The ${itemName({ kind: 'Building', building: e.building }, ctx.playerFaction?.(e.owner))} in ${ctx.cityName(e.city)} was dismantled: ${e.reason}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: 1,
        tone: toneFor(e.owner, false),
      });
    case 'CityBought': case 'CapitalFell':
      return buyCityLine(e, ctx, mine);
    case 'ItemBought':
      return line('economy', `${ctx.cityName(e.city)} bought ${builtName(e.item, ctx, e.city, ctx.playerFaction?.(e.owner))} for ${e.gold} Gold`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
      });
    case 'ProductionCompleted':
      return line('cities', completedText(e.item, ctx, e.city, ctx.playerFaction?.(e.owner)), {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        // An aircraft never stands on the map: the report says what it does (the Air wing in the city holds it).
        ...(e.item.kind === 'Unit' && mine(e.owner) && isAircraft(e.item.unit) ? { details: [readyNotice(e.item.unit, ctx.cityName(e.city)).effect] } : {}),
        weight: mine(e.owner) ? 1 : 0,
        tone: toneFor(e.owner),
      });
    case 'MegaprojectStarted':
      return line('victory', `${who(ctx, e.owner)} began ${theName(itemName({ kind: 'Building', building: e.building }, ctx.playerFaction?.(e.owner)))} in ${ctx.cityName(e.city)}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: 2,
        details: ctx.missions ? [] : ['Only one empire can complete this world wonder. Its builder scores +1 VP while holding it.'],
      });
    case 'WonderRaceLost':
      // One wording with the city's decision and the moment card (`wonderRace.ts`).
      return line('cities', wonderLostLine(who(ctx, e.winner), e.building, ctx.cityName(e.city), e.production, e.gold, e.active ?? true, ctx.playerFaction?.(e.owner), who(ctx, e.owner)), {
        players: [e.owner], at: ctx.cityPos(e.city), weight: 2, tone: mine(e.owner) ? 'bad' : 'good',
      });
    case 'TechResearched':
      // Your own tech names what it unlocked (as growth does) and reopens its unlock card from the report.
      return line('science', `${who(ctx, e.player)} researched ${techName(e.tech, ctx.industry)}${e.player === ctx.me && ctx.techUnlocks?.(e.tech).length ? ` · unlocks ${ctx.techUnlocks(e.tech).join(', ')}` : ''}`, {
        players: [e.player],
        ...(e.player === ctx.me ? { reopenTech: e.tech } : {}),
        weight: mine(e.player) ? 1 : 0,
        tone: toneFor(e.player),
      });
    case 'ResearchQueueAdvanced':
      return line('science', e.next ? (e.player === ctx.me ? `Next research: ${techName(e.next, ctx.industry)}` : `${who(ctx, e.player)}: next research is ${techName(e.next, ctx.industry)}`) : `${mine(e.player) ? '' : `${who(ctx, e.player)}: `}Research queue finished: choose next`, {
        players: [e.player],
        weight: mine(e.player) && !e.next ? 2 : 0,
      });
    case 'AircraftRebased':
      return line('orders', `${mine(e.owner) ? 'Your' : `${possessive(ctx, e.owner)}`} ${UNIT_NAME[e.kind]} rebased from ${ctx.cityName(e.from)} to ${ctx.cityName(e.to)}`, { players: [e.owner] });
    case 'TileBought':
      return line('economy', `${mine(e.owner) ? ctx.cityName(e.city) : `${possessive(ctx, e.owner)} city ${ctx.cityName(e.city)}`} bought a tile for ${e.gold} Gold`, {
        at: e.tile,
        players: [e.owner],
      });
    case 'CityLooted': {
      const whose = e.owner === ctx.me ? 'your city' : `${possessiveOf(who(ctx, e.owner))} city`;
      const lost = [
        ...(e.gold > 0 ? [`\u2212${e.gold} Gold`] : []),
        ...(e.population_lost > 0 ? [`\u2212${e.population_lost} population`] : []),
      ];
      return line('combat', `Barbarians looted ${whose} ${ctx.cityName(e.city)}${lost.length ? `: ${lost.join(', ')}` : ''}`, {
        at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 1,
        tone: mine(e.owner) ? 'bad' : 'neutral',
        details: [`Barbarians leave ${ctx.cityName(e.city)} alone for ${RULES.barbarians.lootRespite} turns.`],
      });
    }
    case 'TilePillaged': {
      const imp = improvementName(e.improvement, undefined);
      const gain = e.healed > 0 ? ` (+${e.healed} health)` : e.gold > 0 ? ` (+${e.gold} Gold)`
        : e.food ? ` (+${e.food.food} Food${e.food.city != null ? ` in ${ctx.cityName(e.food.city)}` : ''})` : '';
      const place = e.city !== null ? ` near ${ctx.cityName(e.city)}` : ` ${at(ctx, e.at)}`;
      const whoOwner = mine(e.owner) ? 'your' : `${possessive(ctx, e.owner)}`;
      return line('combat', `${unitLabel(ctx, e.unit, e.raider, e.unit_kind)} pillaged ${whoOwner} ${imp}${place}${gain}`, {
        at: e.at,
        players: [e.raider, e.owner],
        tone: mine(e.raider) ? 'good' : mine(e.owner) ? 'bad' : 'neutral',
        weight: mine(e.owner) ? 2 : 1,
      });
    }
    case 'TileClaimed': {
      const tile = ctx.claimedTile?.(e.tile, e.owner);
      return line('cities', tile ? `${ctx.cityName(e.city)} claimed ${/^[AEIOU]/.test(tile.terrain) ? 'an' : 'a'} ${tile.terrain} tile${tile.yields ? ` (${tile.yields})` : ''}` : `${ctx.cityName(e.city)} claimed a tile ${at(ctx, e.tile)}`, {
        at: e.tile,
        players: [e.owner],
        tone: toneFor(e.owner),
      });
    }
    case 'TileBuyLost':
      return line('economy', `${possessive(ctx, e.owner)} tile purchase near ${ctx.cityName(e.city)} failed: ${tileBuyLostReason(e.winner === ctx.me ? 'you' : who(ctx, e.winner), e.rule)}.`, {
        at: e.tile,
        players: [e.owner],
        details: e.owner === ctx.me ? [TILE_BUY_LOST_NEXT] : [],
        weight: e.owner === ctx.me ? 2 : 0,
        tone: toneFor(e.owner, false),
      });
    case 'TileReleased':
      return line('cities', `${ctx.cityName(e.city)} gave up a tile${e.tile ? ` ${at(ctx, e.tile)}` : ''} as its population fell`, {
        at: e.tile,
        players: [e.owner],
        tone: toneFor(e.owner, false),
      });
    case 'TilesReassigned':
      return line('cities', `${ctx.cityName(e.to)} took over ${e.tiles.length} ${e.tiles.length === 1 ? 'tile' : 'tiles'} from ${ctx.cityName(e.from)} so it can work ${e.tiles.length === 1 ? 'it' : 'them'}`, {
        at: e.tiles[0] ?? null,
        players: [e.owner],
        tone: toneFor(e.owner),
      });
    case 'RuinExplored': {
      const reward = ruinText(e.reward, ctx.cityName, ctx.playerFaction?.(e.owner), ctx.industry);
      return line('discoveries', `${unitLabel(ctx, e.unit, e.owner)} explored an ancient ruin: ${reward.effect}`, {
        details: reward.details,
        at: e.at,
        players: [e.owner],
        weight: reward.tier === 'major' ? 2 : 1,
        tone: toneFor(e.owner),
      });
    }
    case 'WonderDiscovered':
      return line('discoveries', `${who(ctx, e.owner)} discovered ${WONDER_INFO[e.wonder].name}: +${e.gold || e.science} ${e.gold ? 'Gold' : 'Science'}`, {
        at: e.at, players: [e.owner], weight: 2, tone: toneFor(e.owner),
        details: [wonderBonusSentence(e.wonder)],
      });
    case 'CapitalTaken':
      return line('victory', `${who(ctx, e.captor)} took the original capital ${e.name}: +1 VP while holding it`, {
        at: ctx.cityPos(e.capital), players: [e.captor], weight: 2, tone: toneFor(e.captor),
      });
    case 'GoldGiven': {
      // Deals: a payment follows the accepted offer it pays for ("… 40 Gold for Peace").
      const before = ctx.events?.[ctx.events.indexOf(e) - 1];
      const deal = before?.type === 'ProposalAccepted' && before.proposal.gold ? ` for ${treatyNoun(before.proposal.kind)}` : '';
      return line('economy', e.from === ctx.me
        ? `You gave ${who(ctx, e.to)} ${e.amount} Gold${deal}`
        : e.to === ctx.me ? `${cap(who(ctx, e.from))} gave you ${e.amount} Gold${deal}` : `${cap(who(ctx, e.from))} gave ${who(ctx, e.to)} ${e.amount} Gold${deal}`, {
        players: [e.from, e.to], weight: 2, tone: e.to === ctx.me ? 'good' : 'neutral',
      });
    }
    case 'CapitalLost':
      return line('victory', `${who(ctx, e.player)} no longer ${e.player === ctx.me ? 'hold' : verbFor(who(ctx, e.player), 'hold')} the original capital ${e.name}: −1 VP`, {
        at: ctx.cityPos(e.capital), players: [e.player], weight: 2, tone: e.player === ctx.me ? 'bad' : 'neutral',
      });
    case 'EraEntered': {
      // Public, 1-based era (2 Classical .. 9 Future), sent the turn the previous era's last technology landed: every
      // player sees it, the first empire into an era is a notable line for all; the Age it begins has its own line (`AgeBegan`).
      const named = ctx.eraName?.(e.era);
      const era = named ?? eraName(e.era - 1);
      const text = `${e.player === ctx.me ? 'You' : who(ctx, e.player)} entered the ${era} era${e.first ? ' first' : ''}`;
      return line(named ? 'victory' : 'science', text, {
        players: [e.player],
        weight: e.first || mine(e.player) ? 2 : 1,
        tone: toneFor(e.player),
        details: e.first ? [`${e.player === ctx.me ? 'You are' : `${cap(who(ctx, e.player))} ${isOrAre(who(ctx, e.player))}`} the first empire into the ${era} era.`] : [],
        ...(e.player === ctx.me ? { reopenEra: { era: e.era, first: e.first } } : {}),
      });
    }
    case 'AgeBegan': {
      // World Ages: the engine's one announcement of an Age. It names no player, so every report filter shows it. It stands in for the first empire's `EraEntered` line (`formatEvents`).
      const era = ctx.eraName?.(e.era) ?? eraName(e.era - 1);
      const mineFirst = e.first === ctx.me;
      return line('victory', `The ${ageName(era)} began: ${mineFirst ? 'You' : who(ctx, e.first)} entered the ${era} era first.${ctx.missions ? '' : ' Its card is open to every empire.'}`, {
        players: [], weight: 2, tone: toneFor(e.first), ...(ctx.missions ? {} : { openLedger: true,
        // Every player can see the Age's score check again (the opener its own era-up first).
        reopenEra: { era: e.era, first: mineFirst, age: e.first } }),
      });
    }
    case 'EraObjectiveScored': {
      const name = ctx.eraName?.(e.era);
      const card = ctx.ageCard?.(e.era, e.slot);
      // Every payment is public: the line says what the empire gave up ("Paid 320 Gold"), in the viewer's words for its own.
      const said = e.how ? (e.player === ctx.me ? e.how.replace(/\bits\b/g, 'your') : e.how) : '';
      const how = said ? ` (${said.charAt(0).toLowerCase()}${said.slice(1)})` : '';
      return line('victory', `${who(ctx, e.player)} scored ${name ? `the ${ageName(name)}` : `Age ${e.era}`} with ${card ? cardName(e.objective) : e.objective}: +${e.vp ?? 1} VP${how}`, {
        players: [e.player], weight: 2, tone: toneFor(e.player),
      });
    }
    case 'TreatiseBegun': {
      const name = ctx.eraName?.(e.era);
      const own = e.player === ctx.me;
      return line('victory', `${who(ctx, e.player)} began the Treatise of ${name ? `the ${ageName(name)}` : `Age ${e.era}`}: ${thousands(e.paid)} of ${thousands(e.price)} Science paid. ${own ? 'Your' : 'Its'} research waits until the rest is paid.`, {
        players: [e.player], weight: 1, tone: 'neutral',
      });
    }
    case 'TributeBegun': {
      const name = ctx.eraName?.(e.era);
      const own = e.player === ctx.me;
      return line('victory', `${who(ctx, e.player)} began paying the Tribute of ${name ? `the ${ageName(name)}` : `Age ${e.era}`}: ${thousands(e.price)} Food. ${own ? 'Your' : 'Its'} cities don't grow until it is paid.`, {
        players: [e.player], weight: 1, tone: 'neutral',
      });
    }
    case 'LevyEnded':
      return line('victory', e.player === ctx.me ? 'Your Levy ended. Your strategic resources supply your units again.' : `${possessive(ctx, e.player)} Levy ended. Its strategic resources supply its units again.`, {
        players: [e.player], weight: 1, tone: toneFor(e.player),
      });
    case 'GreatWorkCompleted':
      return line('victory', `${who(ctx, e.player)} ${e.again ? 'retook' : e.player === ctx.me ? 'hold' : verbFor(who(ctx, e.player), 'hold')} ${theName(BUILDING_NAME[e.building])}${e.vp ? ` (+${e.vp} VP)` : ''}`, {
        players: [e.player], weight: 2, tone: toneFor(e.player),
      });
    case 'GreatWorkLost':
      return line('victory', `${who(ctx, e.player)} lost ${theName(BUILDING_NAME[e.building])}${e.vp ? ` (−${e.vp} VP)` : ''}`, {
        players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'good',
      });
    case 'MissionBegun': {
      const m = missionParts(e, ctx);
      return line('victory', `${who(ctx, e.player)} began a mission${m.place}${m.title}`, { at: m.met ? ctx.cityPos(e.city) : undefined, players: [e.player], openLedger: true });
    }
    case 'MissionCompleted': {
      const m = missionParts(e, ctx);
      return line('victory', `${who(ctx, e.player)} ${e.again ? 'scored a mission again' : 'completed a mission'}${m.place}${m.title} (+${e.vp} VP${m.gave ? ` and ${m.gave}` : ''})`, {
        at: m.met ? ctx.cityPos(e.city) : undefined, players: [e.player], weight: 2, tone: toneFor(e.player), openLedger: true,
      });
    }
    case 'MissionLost': {
      const m = missionParts(e, ctx);
      return line('victory', e.vp === 0 ? `${who(ctx, e.player)} lost ${m.lost}, so the mission there ended${m.title}`
        : `${who(ctx, e.player)} lost ${m.lost} and its mission${m.title} (−${e.vp} VP)`, {
        players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'good', openLedger: true,
      });
    }
    case 'FactionGoalCompleted':
      if (goalCityKindOf(e.faction)) return goalCityGoalLine(e, ctx);
      if (e.faction === 'Byzantium') return wallsGoalLine(e, ctx);
      if (e.faction === 'Mongols') return hallGoalLine(e, ctx);
      if (e.faction === 'India') {
        const captured = ctx.events?.find((x): x is Extract<Event, { type: 'CityCaptured' }> => x.type === 'CityCaptured' && x.to === e.player);
        const built = ctx.events?.find((x): x is Extract<Event, { type: 'ProductionCompleted' }> => x.type === 'ProductionCompleted' && x.owner === e.player && x.item.kind === 'Building' && x.item.building === 'ImperialDiwan');
        const city = captured?.city ?? built?.city;
        const place = city === undefined ? '' : ` in ${ctx.cityName(city)}`;
        return line('victory', `${who(ctx, e.player)} ${captured ? 'took' : 'built'} the Imperial Diwan${place} (+${e.vp} VP while holding its city)`, {
          players: [e.player], weight: 2, tone: toneFor(e.player), icon: 'building-imperialdiwan',
        });
      }
      return line('victory', `${who(ctx, e.player)} ${e.again ? 'regained' : 'completed'} ${FACTION_GOAL[e.faction].name} (+${e.vp} VP)`, {
        players: [e.player],
        weight: 2,
        tone: toneFor(e.player),
      });
    case 'FactionGoalLost':
      if (goalCityKindOf(e.faction)) return goalCityGoalLine(e, ctx);
      if (e.faction === 'Byzantium') return wallsGoalLine(e, ctx);
      if (e.faction === 'Mongols') return hallGoalLine(e, ctx);
      if (e.faction === 'India') return line('victory', `${who(ctx, e.player)} lost the Imperial Diwan (−${e.vp} VP): retake its city to score again`, {
        players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'good', icon: 'building-imperialdiwan',
      });
      if (e.faction === 'Celts') {
        return line('victory', `${who(ctx, e.player)} lost ${FACTION_GOAL.Celts.name} (−${e.vp} VP): a city has no wild camp left${mine(e.player) ? '. Raise the Warbands again to raise one in every city' : ''}`, {
          players: [e.player],
          weight: 2,
          tone: mine(e.player) ? 'bad' : 'good',
        });
      }
      // Say what brings the VP back: "until you hold 5,000 Gold again".
      const regain = e.faction === 'Switzerland' ? `hold ${factionGoalTarget('Switzerland').toLocaleString('en-US')} Gold again`
        : e.faction === 'Germany' ? `have a Ruhr Foundry in every city again (at least ${factionGoalTarget('Germany')} cities)`
        : e.faction === 'Inca' ? `make at least ${factionGoalTarget('Inca')} surplus Food a turn again` : undefined;
      return line('victory', `${who(ctx, e.player)} lost ${FACTION_GOAL[e.faction].name} (−${e.vp} VP) until ${regain ? `${e.player === ctx.me ? 'you' : 'they'} ${regain}` : 'its condition holds again'}`, {
        players: [e.player],
        weight: 2,
        // A rival losing its goal is good for you; your own loss is bad.
        tone: mine(e.player) ? 'bad' : 'good',
      });
    case 'SwarmUnleashed': {
      const lost = e.cities.reduce((n, c) => n + c.lost, 0), tiles = e.cities.reduce((n, c) => n + c.tiles, 0);
      const cities = e.cities.map((c) => `${ctx.cityName(c.city)} −${c.lost}`).join(', ');
      return line('victory', `${who(ctx, e.player)} kindled the New Fire: ${lost} population sacrificed across ${e.cities.length} ${e.cities.length === 1 ? 'city' : 'cities'}, ${tiles} ${tiles === 1 ? 'tile' : 'tiles'} released${mine(e.player) ? actVp(ctx) : ': its cities are thin'}`, {
        players: [e.player],
        weight: 2,
        tone: mine(e.player) ? 'good' : 'neutral',
        details: [cities],
      });
    }
    case 'ScorchedEarth': {
      const strat = e.strategic_destroyed > 0 ? ` (${e.strategic_destroyed} strategic supply ${e.strategic_destroyed === 1 ? 'bonus' : 'bonuses'} lost until rebuilt)` : '';
      return line('victory', `${who(ctx, e.player)} enacted Scorched Earth: ${e.improvements_destroyed} tile ${e.improvements_destroyed === 1 ? 'improvement' : 'improvements'} destroyed${strat}${mine(e.player) ? actVp(ctx) : ': its countryside lies bare'}`, {
        players: [e.player],
        weight: 2,
        tone: mine(e.player) ? 'good' : 'neutral',
      });
    }
    case 'TombStarted': {
      const left = Math.max(0, RULES.tombTurns - e.turns);
      return line('victory', e.player === ctx.me
        ? `You ${e.turns > 0 ? 'resumed' : 'started'} the Royal Tomb: your cities don't build or grow for ${turnsWord(left)}.`
        : `${who(ctx, e.player)} is building its Royal Tomb: its cities do not build or grow. ${turnsWord(left)} of work left`, {
        players: [e.player], weight: 2, tone: 'neutral', icon: 'goal-royal-tomb',
      });
    }
    case 'TombPaused':
      return line('victory', e.player === ctx.me
        ? `You paused the Royal Tomb at ${e.turns} of ${RULES.tombTurns} turns: your cities build and grow again. The count is kept`
        : `${who(ctx, e.player)} paused its Royal Tomb at ${e.turns} of ${RULES.tombTurns} turns: its cities build and grow again`, {
        players: [e.player], weight: 2, tone: 'neutral', icon: 'goal-royal-tomb',
      });
    case 'TombRaised':
      // The goal's own line (`FactionGoalCompleted`) names the city and the points; this one stands alone only without it.
      return line('victory', e.player === ctx.me ? `The Royal Tomb stands in ${e.name}: your cities build and grow again` : `${possessiveOf(who(ctx, e.player))} Royal Tomb stands in ${e.name}`, {
        at: e.at, players: [e.player], weight: 2, tone: mine(e.player) ? 'good' : 'neutral', icon: 'goal-royal-tomb',
      });
    case 'SakokuClosed': {
      const turns = sakokuTarget();
      return line('victory', mine(e.player)
        ? `You closed the country (Sakoku): no war, no Alliances, no tech diffusion, and nobody may cross your land at Peace${ctx.missions ? '' : `. After ${turns} turns closed, you hold +2 VP`}`
        : `${who(ctx, e.player)} closed the country (Sakoku): it can't declare war or ally, learns nothing from abroad, and nobody may cross its land at Peace${ctx.missions ? '' : `. After ${turns} turns closed it holds 2 VP`}`, {
        players: [e.player],
        weight: 2,
        tone: 'neutral',
      });
    }
    case 'SakokuReopened':
      return line('victory', mine(e.player)
        ? `You reopened the country after ${e.turns} ${e.turns === 1 ? 'turn' : 'turns'} closed: ${ctx.missions ? 'the count restarts' : 'Sakoku and its VP are lost, and the count restarts'}`
        : `${who(ctx, e.player)} reopened the country after ${e.turns} ${e.turns === 1 ? 'turn' : 'turns'} closed: ${ctx.missions ? '' : 'its Sakoku VP is gone, and '}it can declare war and ally again`, {
        players: [e.player],
        weight: 2,
        tone: mine(e.player) ? 'neutral' : 'good',
      });
    case 'SignalBroadcast': {
      const names = e.receivers.map((r) => who(ctx, r));
      const received = e.receivers.includes(ctx.me);
      const text = e.from === ctx.me
        ? `You shared learning: ${names.length ? `${names.join(', ')} each gain` : 'nobody gains'} ${e.techs_each} free technologies of their choice${actVp(ctx)}`
        : received
          ? `${who(ctx, e.from)} shared learning: you gain ${e.techs_each} free technologies of your choice. Choose them.`
          : `${who(ctx, e.from)} shared learning: ${names.length ? `${names.join(', ')} each gain` : 'nobody gains'} ${e.techs_each} free technologies`;
      return line('victory', text, {
        players: [e.from, ...e.receivers],
        weight: 2,
        tone: mine(e.from) || received ? 'good' : 'neutral',
      });
    }
    case 'RoadsLaid': {
      const city = ctx.cityName(e.city);
      return line('victory', mine(e.owner)
        ? `The Yam Network: roads now link every city to ${city}`
        : `${who(ctx, e.owner)} built the Yam Relay Station: roads now link every city to ${city}.${ctx.missions ? '' : ' Capture it for its 2 VP.'}`, {
        players: [e.owner],
        at: e.at,
        weight: 2,
        tone: mine(e.owner) ? 'good' : 'neutral',
        details: [`${e.linked} ${e.linked === 1 ? 'city' : 'cities'} joined. A road tile costs 1 move; a unit that starts its turn on a road has +1 move (+2 with Railways). Roads never close a border.`],
      });
    }
    case 'VeteranRetired': {
      const last = e.retired >= e.of, name = unitName(ctx, e.unit, e.player, e.kind);
      return line('victory', `${who(ctx, e.player)} retired a ${name} with honour in ${ctx.cityName(e.city)}: ${e.retired} of ${e.of} toward ${FACTION_GOAL.Sparta.name}${last ? actVp(ctx) : ''}`, {
        players: [e.player],
        weight: last ? 2 : 1,
        tone: 'good',
      });
    }
    case 'WildCalled':
      return line('victory', e.player === ctx.me || ctx.team.includes(e.player)
        ? `${e.player === ctx.me ? 'You' : who(ctx, e.player)} called the warbands: ${e.camps} wild ${e.camps === 1 ? 'camp now stands' : 'camps now stand'} in ${e.camps === 1 ? 'your territory' : 'your cities'}`
        : `${who(ctx, e.player)} called the warbands: ${e.camps} wild ${e.camps === 1 ? 'camp now stands' : 'camps now stand'} in its land. Clearing one ${ctx.missions ? 'pays' : 'takes its VP away, and pays'} the usual Gold`, {
        players: [e.player],
        weight: 2,
        tone: e.player === ctx.me || ctx.team.includes(e.player) ? 'good' : 'neutral',
      });
    case 'FreeTechsChosen':
      return line('science', `${who(ctx, e.player)} chose ${e.techs.length} free ${e.techs.length === 1 ? 'technology' : 'technologies'}: ${e.techs.map((t) => techName(t, ctx.industry)).join(', ')}${e.from !== null ? ` (from ${possessiveOf(who(ctx, e.from))} broadcast)` : ''}`, {
        players: [e.player],
        weight: 1,
        tone: toneFor(e.player),
      });
    case 'UnitPromoted': {
      const healText = e.healed > 0 ? `, +${e.healed} health` : '';
      return line('combat', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} was promoted to level ${e.level} (+${e.level * STRENGTH_PERCENT}% strength${healText})`, {
        at: e.at,
        players: [e.owner],
        weight: 1,
        tone: toneFor(e.owner),
        promotion: { level: e.level, faction: ctx.playerFaction?.(e.owner) },
      });
    }
    case 'UnitNamed': {
      return line('combat', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} earned its name: ${e.name}`, {
        at: e.at,
        players: [e.owner],
        weight: 2,
        tone: toneFor(e.owner),
      });
    }
    case 'UnitSpecialized': {
      // The player's choice, not a fight: filed under Orders (the phone's Empire section), never War.
      return line('orders', `${unitLabel(ctx, e.unit, e.owner, e.unit_kind)} specialized in ${perkName(e.perk)} (${perkSummary(e.perk)})`, {
        at: e.at,
        players: [e.owner],
        weight: 1,
        tone: toneFor(e.owner),
      });
    }
    case 'ResourcesRevealed': {
      const name = RESOURCE_INFO[e.resource].name;
      const tech = resourceRevealedBy(e.resource, ctx.industry);
      const oilCrisis = Boolean(ctx.industry && e.resource === 'Oil');
      return e.city === null
        ? line('discoveries', oilCrisis
          ? `${tech ? techName(tech, ctx.industry) : 'Research'} reveals Oil: you have no Oil deposit inside your borders yet. Without Oil, your Factories cannot make Machines for armour or aircraft. Trade for Oil or claim a deposit.`
          : `${tech ? techName(tech, ctx.industry) : 'Research'} reveals ${name}: you have no ${name} deposit inside your borders yet. Bring one inside to get ${name}.`, {
          players: [e.player],
          weight: mine(e.player) ? 1 : 0,
          tone: toneFor(e.player),
          ...(oilCrisis && mine(e.player) ? { findResource: 'Oil' as const } : {}),
        })
        : line('economy', `${name} found near ${ctx.cityName(e.city)}: +${e.supply} ${name} supply`, {
          players: [e.player],
          weight: mine(e.player) ? 2 : 0,
          tone: toneFor(e.player),
        });
    }
    case 'SupplyShortage': {
      const name = RESOURCE_INFO[e.resource].name;
      const idleNames = mine(e.player) ? ctx.idleSupplyNames?.(e.resource) ?? [] : [];
      const levy = e.player === ctx.me ? ctx.levyUntil?.(e.resource) ?? null : null;
      const users = idleNames.length > 0
        ? ` Idle: ${idleNames.slice(0, 3).join(', ')}${idleNames.length > 3 ? `, and ${idleNames.length - 3} more` : ''}.`
        : '';
      // Idle fell to 0 because the last user was lost, not because supply came back: no restoration claim.
      if (e.idle === 0 && e.used === 0) return line('economy', `No building or unit uses ${name} any more`, { players: [e.player], weight: 0, tone: 'neutral' });
      const findOil = e.idle > 0 && mine(e.player) && e.resource === 'Oil' ? { findResource: 'Oil' as const } : {};
      return e.idle === 0
        ? line('economy', `${name} supply restored`, { players: [e.player], weight: mine(e.player) ? 2 : 0, tone: toneFor(e.player) })
        : levy !== null
        ? line('economy', `Short of ${name}: ${idleCountText(e.idle)}, because ${levyClause(e.resource, levy).replace(/^T/, 't')}${users}`, {
          at: ctx.idleSupplyAt?.(e.resource) ?? null, players: [e.player], weight: 2, tone: toneFor(e.player, false), ...findOil,
        })
        : line('economy', `Short of ${name}: ${idleCountText(e.idle)}.${users} You have ${e.supplied > 0 ? `${e.supplied} ${name}` : `no ${name}`} and need ${e.used}. ${fixClause(e.resource, e.supplied > 0, ctx.playerFaction?.(e.player))}`, {
          at: ctx.idleSupplyAt?.(e.resource) ?? null, players: [e.player], weight: mine(e.player) ? 2 : 0, tone: toneFor(e.player, false), ...findOil,
        });
    }
    case 'SteelShortage': {
      if (e.idle === 0 && e.used === 0) return line('economy', 'No unit uses Steel any more', { players: [e.player], weight: 0, tone: 'neutral' });
      if (e.idle === 0) return line('economy', 'Steel supply restored', { players: [e.player], weight: mine(e.player) ? 2 : 0, tone: toneFor(e.player) });
      const unitWord = e.idle === 1 ? 'unit is' : 'units are';
      const have = e.supplied === 0 ? 'no working Forges' : e.supplied === 1 ? '1 Steel' : `${e.supplied} Steel`;
      return line('economy', 'Short of Steel. Build or restore a Forge for +1 Steel.', {
        players: [e.player],
        weight: mine(e.player) ? 2 : 0,
        tone: toneFor(e.player, false),
        details: [`${e.idle} ${unitWord} idle (${have}; need ${e.used}).`],
      });
    }
    case 'MunitionsShortage': {
      if (e.idle === 0 && e.used === 0) return line('economy', 'No unit uses Munitions any more', { players: [e.player], weight: 0, tone: 'neutral' });
      if (e.idle === 0) return line('economy', 'Munitions supply restored', { players: [e.player], weight: mine(e.player) ? 2 : 0, tone: toneFor(e.player) });
      const unitWord = e.idle === 1 ? 'unit is' : 'units are';
      const have = e.supplied === 0 ? 'no Munitions' : `${e.supplied} Munitions`;
      return line('economy', 'Short of Munitions. Build a Munitions Works and secure Niter and Coal.', {
        players: [e.player],
        weight: mine(e.player) ? 2 : 0,
        tone: toneFor(e.player, false),
        details: [`${e.idle} ${unitWord} idle (${have}; need ${e.used}).`],
      });
    }
    case 'MachinesShortage': {
      if (e.idle === 0 && e.used === 0) return line('economy', 'No unit uses Machines any more', { players: [e.player], weight: 0, tone: 'neutral' });
      if (e.idle === 0) return line('economy', 'Machines supply restored', { players: [e.player], weight: mine(e.player) ? 2 : 0, tone: toneFor(e.player) });
      const unitWord = e.idle === 1 ? 'unit is' : 'units are';
      const have = e.supplied === 0 ? 'no Machines' : `${e.supplied} Machines`;
      return line('economy', 'Short of Machines. Build a working Factory and secure Steel and Oil.', {
        players: [e.player],
        weight: mine(e.player) ? 2 : 0,
        tone: toneFor(e.player, false),
        details: [`${e.idle} ${unitWord} idle (${have}; need ${e.used}).`],
        ...(mine(e.player) && ctx.oilLimitedForMachines !== false ? { findResource: 'Oil' as const } : {}),
      });
    }
    case 'ResourceLeaseExpiring': {
      const rname = RESOURCE_INFO[e.resource].name;
      const turnWord = e.turns_left === 1 ? 'turn' : 'turns';
      const supplier = who(ctx, e.from);
      const text = e.player === ctx.me
        ? `Your ${e.amount} ${rname} lease from ${supplier} ends in ${e.turns_left} ${turnWord}. Renew it to keep your supply.`
        : `${cap(possessive(ctx, e.player))} ${e.amount} ${rname} lease from ${supplier} ends in ${e.turns_left} ${turnWord}.`;
      return line('economy', text, {
        players: [e.player, e.from],
        weight: mine(e.player) ? 2 : 0,
        tone: toneFor(e.player, false),
        ...(e.player === ctx.me ? { renewLease: { from: e.from, resource: e.resource, amount: e.amount } } : {}),
      });
    }
    case 'SiegeBought':
      return line('economy', e.gold > 0
        ? `${unitLabel(ctx, e.unit, e.owner)} bought Siege for ${e.gold} Gold: full damage to Walls`
        : `${unitLabel(ctx, e.unit, e.owner)} equipped Siege: full damage to Walls`, {
        players: [e.owner],
        icon: ctx.unitKind(e.unit) ? unitIconName(ctx.unitKind(e.unit)!, ctx.playerFaction?.(e.owner)) : undefined,
      });
    case 'SiegeRemoved':
      return line('economy', `${unitLabel(ctx, e.unit, e.owner)} removed Siege, freeing 1 ${ctx.industry ? 'Steel' : 'Iron'}`, {
        players: [e.owner],
        icon: ctx.unitKind(e.unit) ? unitIconName(ctx.unitKind(e.unit)!, ctx.playerFaction?.(e.owner)) : undefined,
      });
    case 'UnitUpgraded': {
      // The after-turn view already shows the new kind, so the source comes from the view before;
      // with no earlier view (or the same name) the line names no source rather than "X upgraded to X".
      const to = itemName({ kind: 'Unit', unit: e.to }, ctx.playerFaction?.(e.owner));
      const from = ctx.unitKindBefore?.(e.unit) ?? null;
      const source = from && unitName(ctx, e.unit, e.owner, from) !== to ? from : null;
      const subject = source ? unitLabel(ctx, e.unit, e.owner, source) : `${possessive(ctx, e.owner)} unit`;
      return line('economy', `${subject} upgraded to ${to} for ${e.gold} Gold`, {
        players: [e.owner],
      });
    }
    case 'OrderFailed': {
      const production = cityProductionFailure(e.reason);
      if (production) {
        const at = ctx.cityNamed?.(production.city) ?? null;
        return line('cities', e.player === ctx.me ? production.text : `${who(ctx, e.player)}: ${production.text}`, {
          at, players: [e.player], weight: mine(e.player) ? 1 : 0, tone: toneFor(e.player, false),
        });
      }
      // Core names units by id ("Settler 62 could not found a city"): name them by kind and place.
      const unit = (id: number) => {
        const pos = ctx.unitPos?.(id);
        return `${unitLabel(ctx, id, e.player)}${pos ? ` ${at(ctx, pos)}` : ''}`;
      };
      const named = (text: string) => rename(text.replace(/\b(?:Settler|[Uu]nit) (\d+)\b/g, (_, id: string) => unit(Number(id)).replace(/^Your /, 'your ')));
      // A reason that starts with the unit is the whole sentence: "Your Settler at Brasslock could not found a city: …".
      const lead = /^(?:Settler|Unit) (\d+)(:?) (.*)$/s.exec(e.reason);
      const text = lead ? `${unit(Number(lead[1]))}${lead[2]} ${named(lead[3])}`
        : e.player === ctx.me ? `Order failed: ${named(e.reason)}` : `${who(ctx, e.player)}: order failed: ${named(e.reason)}`;
      return line('orders', text, {
        players: [e.player],
        weight: mine(e.player) ? 1 : 0,
        tone: toneFor(e.player, false),
      });
    }
    case 'PlayerEliminated': {
      const name = who(ctx, e.player);
      const mine = e.player === ctx.me;
      const fallen = mine ? 'You have been eliminated' : `${name} ${pluralPeople(name) ? 'have' : 'has'} been eliminated`;
      const rebels = e.rebels ?? 0;
      const their = mine ? 'your' : pluralPeople(name) ? 'their' : 'its';
      const rose = rebels === 0 ? '' : ` and ${rebels} of ${their} units became ${rebels === 1 ? 'a barbarian rebel' : 'barbarian rebels'}`;
      return line('victory', fallen + rose, {
        players: [e.player],
        weight: 2,
        tone: toneFor(e.player, false),
      });
    }
    case 'VictoryHoldStarted': {
      // Public to everyone, so no player filter hides it: good for the team itself, bad for its rivals, neutral for its allies.
      const own = e.team === ctx.teamId, ally = !own && !!ctx.allied?.(e.team);
      const subject = own ? ((ctx.teamPlayers?.(e.team).length ?? 1) > 1 ? 'Your team' : 'You') : cap(empire(e.team));
      return line('victory', `${subject} reached ${e.target} VP and must hold it for ${turnsWord(e.turns_needed)} to win`, {
        weight: 2, tone: own ? 'good' : ally ? 'neutral' : 'bad',
        details: [holdRule(e.target, e.turns_needed), 'The turn it was reached is the first turn held.'],
        reopenHold: { team: e.team, vp: e.vp, target: e.target, turnsNeeded: e.turns_needed },
      });
    }
    case 'VictoryHoldBroken': {
      // Bad for the team and its allies, good for its rivals.
      const own = e.team === ctx.teamId, ally = !own && !!ctx.allied?.(e.team);
      return line('victory', `${own ? 'Your' : cap(possessiveOf(empire(e.team)))} hold on ${e.target} VP was broken after ${e.turns_held} of ${HOLD_TURNS} turns`, {
        weight: 2, tone: own || ally ? 'bad' : 'good',
        // Still at the target: the holder was eliminated.
        details: [`${e.vp >= e.target ? `${own ? 'Your' : 'Their'} last city fell` : `VP fell to ${e.vp}, below the ${e.target} needed`}, so the count is back to zero.`],
      });
    }
    case 'GameWon':
      return line('victory', `${e.team === ctx.teamId ? ((ctx.teamPlayers?.(e.team).length ?? 1) > 1 ? 'Your team wins' : 'You win') : `${cap(empire(e.team))} ${verbFor(label(e.team), 'win')}`}${victorySuffix(e.reason)}`, {
        weight: 2, tone: ctx.teamId === undefined ? 'neutral' : e.team === ctx.teamId ? 'good' : 'bad',
      });
    case 'GameDrawn':
      return line('victory', `The game ends in a draw: ${e.reason}`, { weight: 2, tone: 'neutral' });
    case 'BarbarianCampSpawned':
      return line('combat', `A barbarian camp appeared ${at(ctx, e.at)}`, { at: e.at });
    case 'BarbarianCampDiscovered':
      return line('discoveries', `Barbarian camp sighted ${at(ctx, e.at)}`, {
        at: e.at,
        players: ctx.team,
        weight: 1,
        details: [`Destroy its guard, then move a military unit onto the camp for ${CAMP_CLEAR_GOLD} ${ctx.noGold ? 'Food in your nearest city' : 'Gold'}. ${ctx.playerFaction?.(ctx.me) === 'Celts' ? "Barbarians don't attack you." : 'Its scouts bring raiders to cities they find.'}`],
      });
    case 'BarbarianScoutSpotted':
      // A scout destroyed the same turn takes its report with it: keep the history, drop the chase.
      if ((ctx.events ?? []).some((x) => x.type === 'UnitDestroyed' && x.unit === e.unit)) {
        return line('combat', `A barbarian scout spotted ${ctx.cityName(e.city)} but was destroyed before it got home.`, {
          at: e.at,
          players: [e.owner],
          weight: 1,
        });
      }
      return line('combat', `A barbarian scout spotted ${ctx.cityName(e.city)} and is heading home. Kill it before it reaches its camp, or raiders will follow.`, {
        at: e.at,
        players: [e.owner],
        weight: 2,
        tone: toneFor(e.owner, false),
      });
    case 'BarbarianRaidLaunched':
      return line('combat', `Barbarian raiders are gathering to raid ${ctx.cityName(e.city)} from a camp to the ${e.direction}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: 2,
        tone: toneFor(e.owner, false),
        details: ['Three raiders muster at the camp, one per turn, then head for the city. They capture Settlers, attack units in the open and pillage improvements. A city without Walls can be burned, or looted if it is a capital. Clear the camp to stop future raids.'],
      });
    case 'BarbarianCampCleared':
      if (e.unit === null) {
        return line('combat', `${possessive(ctx, e.by)} borders dispersed a barbarian camp ${at(ctx, e.at)}`, {
          at: e.at, players: [e.by], weight: 1, tone: toneFor(e.by),
        });
      }
      if (e.bombed) {
        return line('combat', `${unitLabel(ctx, e.unit, e.by)} destroyed an empty barbarian camp ${at(ctx, e.at)} (no Gold)`, {
          at: e.at, players: [e.by], weight: 2, tone: toneFor(e.by),
        });
      }
      const gains = e.food ? `+${e.food.food} Food${e.food.city != null ? ` in ${ctx.cityName(e.food.city)}` : ''}`
        : `+${e.gold} Gold` + (e.gold === 0 ? ' (no Gold for a camp your own rite raised)' : '');
      return line('combat', `${unitLabel(ctx, e.unit, e.by)} cleared a barbarian camp ${at(ctx, e.at)}: ${gains}`, {
        at: e.at,
        players: [e.by],
        weight: 2,
        tone: toneFor(e.by),
      });
  }
}

/**
 * Format a whole turn. Consecutive single-step UnitMoved events of one unit collapse into one
 * line ("moved 3 hexes to x,y").
 */
/**
 * A core order refusal in the words a player reads: "Astra can't build Walls: ...".
 * Other reasons keep core's wording after the contraction.
 */
export function plainOrderError(message: string): string {
  const m = /^(?:Queue item \d+: )?(.+?) cannot produce (.+?): (.+)$/s.exec(message);
  if (!m) return message;
  const [, city, item, why] = m;
  // The commonest refusal, said in the fewest words: "Bern needs 4 population for Field Cannon (has 2)."
  const pop = POPULATION_GATE.exec(why);
  if (pop) return `${city} needs ${pop[1]} population for ${item} (has ${pop[2]}).`;
  return `${city} can't build ${item}: ${plainBlocker(why)}.`;
}

const POPULATION_GATE = /^(?:\w[\w ]*? needs|Requires) population (\d+) \(currently (\d+)\)$/;

/** Core's population gate, in plain words: "it needs 2 population and the city has 1". */
const plainBlocker = (reason: string) => reason
  .replace(POPULATION_GATE, 'it needs $1 population and the city has $2')
  .replace(/^[A-Z](?=[a-z])/, (c) => c.toLowerCase())
  .replace(/^no .+? to spare: (?=all )/, '') // the caller's sentence already has its colon
  .replace(/\.+$/, ''); // the caller adds the full stop ("build Upgrade Walls instead.." read twice)

/**
 * Core reports a city's production changes it didn't choose as OrderFailed: "Hymnal can no longer
 * produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked", and
 * "Hymnal skipped queued Pikeman: Needs 10 Iron …; kept in queue". These read as city news, not a
 * failed order, and say what happens to the progress and what to do next.
 */
function cityProductionFailure(reason: string): { city: string; text: string } | null {
  const stopped = /^(.+?) can no longer produce (.+?): (.+?)(?:; its (\d+) Production stays banked)?$/s.exec(reason);
  if (stopped) {
    const [, city, item, why, banked] = stopped;
    return { city, text: `${city} can no longer build ${item}: ${plainBlocker(why)}. ${banked ? `Its ${banked} Production is kept for the ${item}. ` : ''}Choose a new build.` };
  }
  const skipped = /^(.+?) skipped queued (.+?): (.+?)(; kept in queue)?$/s.exec(reason);
  if (skipped) {
    const [, city, item, why, kept] = skipped;
    return { city, text: kept
      ? `${city}'s queued ${item} is waiting: ${plainBlocker(why).replace(/: move a unit away from the city$/, '')}. It stays in the queue and starts by itself once it can.`
      : `${city} dropped ${item} from its plan: ${plainBlocker(why)}.` };
  }
  return null;
}

/**
 * "Waypost Seven was attacked: 200 → 120 HP by 3 Spearmen": one line per own city that took
 * damage, first in the report (user, 2026-10-08: "I shouldn't be surprised to see that one of my
 * cities is about to get taken over"). The battle lines below it keep the strike-by-strike math.
 */
function siegeLines(events: Event[], ctx: ReportContext): ReportLine[] {
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  const captured = new Set(events.flatMap((x) => (x.type === 'CityCaptured' ? [x.city] : [])));
  return cityHits(events, mine, (id) => ctx.unitKind(id), ctx.cityHpBefore, ctx.cityWallsBefore).map((hit) => {
    const name = ctx.cityName(hit.city);
    const totalOnly = hit.splitKnown === false || ((hit.wallsLost ?? 0) === 0 && hit.lost === 0);
    const wallsHit = !totalOnly && (hit.wallsLost ?? 0) > 0;
    // The bar under its owner's name ("Alpine Redoubt 100 → 25"), the verb agreeing (Walls are plural).
    const walls = itemName({ kind: 'Building', building: 'Walls' }, hit.owner === undefined ? undefined : ctx.playerFaction?.(hit.owner));
    const wallsMark: HpMark | null = wallsHit
      ? { text: hit.wallsBefore != null && hit.wallsAfter != null ? `${walls} ${hit.wallsBefore} → ${hit.wallsAfter}` : `−${hit.wallsLost} ${walls}`, tone: 'bad' }
      : null;
    const hpMark: HpMark | null = !totalOnly && (!wallsHit || hit.lost > 0)
      ? { text: `${hit.before} → ${hit.after} health`, tone: 'bad' }
      : null;
    const marks = [wallsMark, hpMark].filter((m): m is HpMark => m !== null);
    const rawDamage = hit.rawDamage ?? hit.strikes.reduce((sum, s) => sum + s.damage, 0);
    const damageSummary = totalOnly ? `${rawDamage} damage` : marks.map((m) => m.text).join(', ');
    const force = forceText(hit.attackers.map((a) => ({ kind: a.kind, faction: ctx.playerFaction?.(a.owner) })));
    const fell = captured.has(hit.city) ? ', and it fell' : hit.after <= 0 ? ', and it is at 0 health' : '';
    const owners = fromText(hit.attackers.map((a) => a.owner), (id) => withThe(ctx.empireOf?.(id) ?? ctx.playerName(id)));
    const strikeDetail = (s: typeof hit.strikes[number]) => {
      const attacker = cap(unitName(ctx, s.unit, s.owner, s.kind));
      const verb = s.ranged ? 'bombarded' : 'struck';
      if (hit.splitKnown === false) return `${attacker} ${verb} it for ${s.damage} damage.`;
      const w = s.wallsDamage ?? 0;
      const h = s.hpDamage ?? 0;
      if (w > 0 && h > 0) return `${attacker} ${verb} it for −${w} ${walls} and −${h} health.`;
      if (w > 0) return `${attacker} ${verb} its ${walls} for −${w}.`;
      if (h > 0) return `${attacker} ${verb} it for −${h} health.`;
      return `${attacker} ${verb} it for ${s.damage} damage (already at 0 health).`;
    };
    const ruleNote = wallsHit && hit.lost === 0
      ? `Hits land on the ${walls} first; city health stayed at ${hit.after}.`
      : CITY_HEAL_RULE;
    return line('attack', `${name} was attacked: ${damageSummary} by ${force}${owners ? ` from ${owners}` : ''}${fell}`, {
      at: ctx.cityPos(hit.city), from: hit.from, ...(marks.length ? { hp: marks } : {}), icon: 'ui-siege', weight: 2, tone: 'bad',
      players: [...new Set([ctx.me, ...hit.attackers.map((a) => a.owner)])],
      details: [
        ...hit.strikes.map(strikeDetail),
        ruleNote,
      ],
    });
  });
}

export function formatEvents(events: Event[], ctx: ReportContext): ReportLine[] {
  ctx = { ...ctx, events };
  const out: ReportLine[] = siegeLines(events, ctx);
  const moved = new Map<number, { idx: number; steps: number; to: Hex; owner: PlayerId }>();
  // Split counterattack: one line per defender that several units attacked, and only that line
  // says whether it was destroyed. A captured city's line is its CityCaptured line.
  const assaults = combinedAssaults(events);
  const volleys = rangedVolleys(events);
  const captured = new Set(events.flatMap((x) => (x.type === 'CityCaptured' ? [x.city] : [])));
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  for (const e of events) {
    // A hand-over of the Imperial Diwan is one line, from the new holder's gain.
    // The tomb's goal line says it stands, so its TombRaised line folds into it.
    if (e.type === 'TombRaised' && events.some((x) => x.type === 'FactionGoalCompleted' && x.faction === 'Egypt' && x.player === e.player)) continue;
    if (e.type === 'FactionGoalLost' && (e.faction === 'Mongols' || e.faction === 'India' || e.faction === 'Rome' || e.faction === 'Egypt') && events.some((x) => x.type === 'FactionGoalCompleted' && x.faction === e.faction)) continue;
    if (e.type === 'FactionGoalLost' && events.some((x) => x.type === 'SakokuReopened' && x.player === e.player)) continue;
    // The Age line tells who entered the era first, so the first empire's own entry line folds into it.
    if (e.type === 'EraEntered' && e.first && events.some((x) => x.type === 'AgeBegan' && x.era === e.era)) continue;
    // When bombardment destroys a city, CityRazed carries the loss in one line.
    if (e.type === 'CityBombarded' && events.some((x) => x.type === 'CityRazed' && x.bombed && x.city === e.city)) continue;
    // A support order that stood by a second quiet turn has one line, its stop.
    if (e.type === 'MoveBlocked' && e.toward && !e.reason.startsWith(MOVE_STOPPED_PREFIX) && ctx.ownCityAt?.(e.toward)
      && events.some((x) => x.type === 'MoveBlocked' && x.unit === e.unit && x.reason.startsWith(MOVE_STOPPED_PREFIX))) continue;
    if (e.type === 'UnitDestroyed') {
      const unitKey = assaultKey({ kind: 'Unit', unit: e.unit, owner: e.owner, unit_kind: e.unit_kind });
      const inAssault = assaults.has(unitKey) || !!volleys.get(unitKey)?.some((b) => b.defender_hp_after <= 0);
      const garrisonOfCaptured = events.some((x) => x.type === 'CityCaptured' && x.from === e.owner
        && hexEq(ctx.cityPos(x.city), e.at) && assaults.has(assaultKey({ kind: 'City', city: x.city, owner: x.from })));
      if (inAssault || (garrisonOfCaptured && !e.unit_name)) continue;
      // An aircraft shot down in an interception: its interception line already says so, and "destroyed at" its base would mislead.
      if (events.some((x) => x.type === 'Battle' && !x.ranged && x.air_strike && (x.attacker === e.unit || (x.defender.kind === 'Unit' && x.defender.unit === e.unit)))) continue;
      // One line per loss (#2097): your unit destroyed in a battle you saw is told by that battle's line, under Losses.
      // A named veteran keeps its own line, which names it.
      if (mine(e.owner) && !e.unit_name && events.some((x) => x.type === 'Battle' && ((x.defender.kind === 'Unit' && x.defender.unit === e.unit && x.defender_hp_after <= 0) || (x.attacker === e.unit && x.attacker_hp_after <= 0)))) continue;
    }
    if (e.type === 'Battle' && e.ranged && typeof e.attacker === 'number' && volleys.has(assaultKey(e.defender))) {
      const group = volleys.get(assaultKey(e.defender))!;
      const d = e.defender;
      const wallsWord = wallsOf(ctx, d.owner);
      if (group[0] !== e) continue;
      const hpAfter = Math.min(...group.map((b) => b.defender_hp_after));
      const force = assaultForce(ctx, group);
      const verb = group.every((b) => b.air_strike) ? 'struck' : 'bombarded';
      const lower = (s: string) => s.replace(/^Your /, 'your ');
      const defName = d.kind === 'Unit'
        ? lower(unitLabel(ctx, d.unit, d.owner, d.unit_kind))
        : attackedCity(ctx, d.owner, d.city);
      const def = d.kind === 'Unit' && isBarbarian(d.owner) ? `the ${defName}` : defName;
      const where = targetWhere(ctx, d, e.at);
      const rawTotal = group.reduce((sum, b) => sum + b.damage_to_defender, 0);
      const upgraded = d.kind === 'Unit' && events.some((x) => x.type === 'UnitUpgraded' && x.unit === d.unit);
      const beforeHp = d.kind === 'Unit' && !upgraded ? ctx.unitHpBefore?.(d.unit) ?? null : null;
      const cityBefore = d.kind === 'City' ? ctx.cityHpBefore?.(d.city) ?? null : null;
      const cityAlloc = d.kind === 'City'
        ? allocateCityDamage(group.map((b) => b.damage_to_defender), hpAfter, cityBefore, ctx.cityWallsBefore?.(d.city) ?? null)
        : null;
      const cityWallsMarks: HpMark[] = cityAlloc && cityAlloc.splitKnown && cityAlloc.wallsLost > 0
        ? [
            wallsLoss(cityAlloc.wallsLost, d.owner, e.attacker_owner, mine, wallsWord),
            ...(cityAlloc.hpLost > 0 ? [hpLoss(cityAlloc.hpLost, d.owner, e.attacker_owner, mine)] : []),
          ]
        : [];
      const shownUnitLoss = d.kind === 'Unit'
        ? beforeHp !== null
          ? Math.min(rawTotal, Math.max(0, beforeHp - hpAfter))
          : hpAfter > 0 ? rawTotal : null
        : null;
      const toDef = shownUnitLoss !== null ? hpLoss(shownUnitLoss, d.owner, e.attacker_owner, mine) : null;
      const hpMarks = d.kind === 'City' ? cityWallsMarks : (toDef ? [toDef] : []);
      const fallen = d.kind === 'Unit' && hpAfter <= 0
        ? events.find((x): x is Extract<Event, { type: 'UnitDestroyed' }> => x.type === 'UnitDestroyed' && x.unit === d.unit)
        : undefined;
      const fallenName = fallen?.unit_name ?? null;
      const targetText = fallenName ? `${fallenName} (${def})` : def;
      const result = d.kind === 'City'
        ? cityWallsMarks.length > 0
          ? (() => {
              const lossText = cityWallsMarks.map((m) => m.text).join(' and ');
              if (hpAfter <= 0) return `${lossText}, the city fell to 0 health`;
              if (cityAlloc!.hpLost === 0) {
                const leftText = cityAlloc!.wallsAfter === null
                  ? 'no health lost'
                  : cityAlloc!.wallsAfter > 0
                    ? `${cityAlloc!.wallsAfter} ${wallsWord} left`
                    : `${wallsWord} breached, ${hpAfter} health left`;
                return `${lossText} (${leftText})`;
              }
              return `${lossText} (${hpAfter} health left)`;
            })()
          : hpAfter <= 0
            ? cityBefore !== null && cityBefore > 0
              ? `${rawTotal} total damage, the city fell to 0 health`
              : `${rawTotal} total damage (0 health left)`
            : `${rawTotal} total damage (${hpAfter} health left)`
        : (() => {
            const outcome = hpAfter <= 0 ? 'destroyed' : `(${hpAfter} left)`;
            return toDef
              ? hpAfter <= 0 ? `${toDef.text}, ${outcome}` : `${toDef.text} ${outcome}`
              : outcome;
          })();
      const involved = group.some((b) => mine(b.attacker_owner)) || mine(d.owner);
      const tone: Tone = group.some((b) => mine(b.attacker_owner)) && !mine(d.owner)
        ? 'good'
        : mine(d.owner) && group.some((b) => !mine(b.attacker_owner)) ? 'bad' : 'neutral';
      const volleyLoss = d.kind === 'Unit' && hpAfter <= 0 && mine(d.owner) && group.some((b) => !mine(b.attacker_owner));
      out.push(line(volleyLoss ? 'losses' : 'combat', `${cap(force)} ${verb} ${targetText}${where}: ${result}`, {
        at: e.at, from: e.attacker_at ?? null,
        players: [...new Set([...group.map((b) => b.attacker_owner), d.owner])],
        weight: involved ? 2 : 1, tone,
        ...(hpMarks.length ? { hp: hpMarks } : {}),
        details: group.map((b, i) => {
          const atk = cap(b.air_strike && !ctx.unitKind(b.attacker as number)
            ? `${possessive(ctx, b.attacker_owner)} air strike`
            : unitLabel(ctx, b.attacker as number, b.attacker_owner));
          const str = `strength ${formatBreakdown(b.attacker_strength)} vs ${formatBreakdown(b.defender_strength)}`;
          const st = cityAlloc?.splitKnown && cityAlloc.wallsLost > 0 ? cityAlloc.strikes[i] : null;
          if (st) {
            if (st.walls > 0 && st.hp > 0) return `${atk}: −${st.walls} ${wallsWord} and −${st.hp} health (${str}).`;
            if (st.walls > 0) return `${atk}: −${st.walls} ${wallsWord} (${str}).`;
            if (st.hp > 0) return `${atk}: −${st.hp} health (${str}).`;
            return `${atk}: ${b.damage_to_defender} damage, already at 0 health (${str}).`;
          }
          return `${atk}: ${b.damage_to_defender} damage (${str}).`;
        }),
      }));
      continue;
    }
    if (e.type === 'Battle' && !e.ranged && !e.meeting && typeof e.attacker === 'number' && assaults.has(assaultKey(e.defender))) {
      const group = assaults.get(assaultKey(e.defender))!;
      const d = e.defender;
      const wallsWord = wallsOf(ctx, d.owner);
      if (group[0] !== e || (d.kind === 'City' && captured.has(d.city))) continue;
      const hpAfter = Math.min(...group.map((b) => b.defender_hp_after));
      const force = assaultForce(ctx, group);
      const split = `the attackers shared its counterattack: ${counterSplit(group)}`;
      const fallen = d.kind === 'Unit' && hpAfter <= 0
        ? events.find((x): x is Extract<Event, { type: 'UnitDestroyed' }> => x.type === 'UnitDestroyed' && x.unit === d.unit)
        : undefined;
      const fallenName = fallen?.unit_name ?? null;
      const allocs = d.kind === 'City' ? group.map((b) => cityBattleAllocation(b, ctx)) : [];
      const allWallsOnly = d.kind === 'City' && allocs.length > 0 && allocs.every((a) => a !== null && a.splitKnown && a.strike.walls > 0 && a.strike.hp === 0);
      const lastWallsAfter = allWallsOnly ? allocs.at(-1)!.strike.wallsAfter : null;
      const cityLeft = hpAfter <= 0
        ? ''
        : allWallsOnly
          ? lastWallsAfter === null
            ? ' (no health lost)'
            : lastWallsAfter > 0
              ? ` (${lastWallsAfter} ${wallsWord} left)`
              : ` (${wallsWord} breached, ${hpAfter} health left)`
          : ` (${hpAfter} health left)`;
      const text = d.kind === 'City'
        ? `${d.owner === ctx.me ? 'Your city ' : ''}${ctx.cityName(d.city)} ${hpAfter <= 0 ? 'fell to 0 health under' : `held${cityLeft} against`} a combined assault by ${force}; ${split}`
        : fallenName
          ? `${fallenName} (${unitLabel(ctx, d.unit, d.owner, d.unit_kind).replace(/^Your /, 'your ')}) was destroyed ${at(ctx, e.at)} in a combined assault by ${force}; ${split}`
          : `${cap(unitLabel(ctx, d.unit, d.owner, d.unit_kind))} ${hpAfter <= 0 ? 'was destroyed' : 'held'} ${at(ctx, e.at)} ${hpAfter <= 0 ? 'in' : `(${hpAfter} health left) against`} a combined assault by ${force}; ${split}`;
      const assaultLoss = d.kind === 'Unit' && hpAfter <= 0 && mine(d.owner) && group.some((b) => !mine(b.attacker_owner));
      out.push(line(assaultLoss ? 'losses' : 'combat', text, {
        at: e.at, from: e.attacker_at ?? null, players: [e.attacker_owner, d.owner], weight: 2,
        tone: mine(e.attacker_owner) && !mine(d.owner) ? 'good' : mine(d.owner) && !mine(e.attacker_owner) ? 'bad' : 'neutral',
        details: group.map((b, i) => {
          const a = allocs[i];
          const attacker = cap(unitLabel(ctx, b.attacker as number, b.attacker_owner));
          if (a && a.splitKnown) {
            const st = a.strike;
            if (st.walls > 0 && st.hp > 0) return `${attacker} dealt ${st.walls} to Walls and ${st.hp} to city health, and took ${b.damage_to_attacker}.`;
            if (st.walls > 0) return `${attacker} dealt ${st.walls} to Walls and took ${b.damage_to_attacker}.`;
            if (st.hp > 0 && st.past > 0) return `${attacker} dealt ${st.hp} to city health and took ${b.damage_to_attacker}.`;
            if (st.walls === 0 && st.hp === 0) return `${attacker} dealt ${b.damage_to_defender} damage (already at 0 health) and took ${b.damage_to_attacker}.`;
          }
          return `${attacker} dealt ${b.damage_to_defender} and took ${b.damage_to_attacker}.`;
        }),
        icon: d.kind === 'City' && hpAfter <= 0 ? 'emblem-captured' : d.kind === 'City' ? 'fortify' : 'unit-spearman',
        ...(fallenName ? { literalPrefix: fallenName } : {}),
      }));
      continue;
    }
    if (e.type === 'UnitMoved' && (!e.from || !e.to)) moved.delete(e.unit);
    if (e.type === 'UnitMoved' && e.from && e.to) {
      const m = moved.get(e.unit);
      if (m) {
        m.steps++;
        m.to = e.to;
        out[m.idx] = line('movement', `${unitLabel(ctx, e.unit, e.owner)} moved ${m.steps} tile${m.steps === 1 ? '' : 's'}, now ${at(ctx, e.to)}`, {
          at: e.to,
          players: [e.owner],
        });
        continue;
      }
      moved.set(e.unit, { idx: out.length, steps: 1, to: e.to, owner: e.owner });
    }
    out.push(formatEvent(e, ctx));
  }
  return out;
}

/**
 * The viewer's Settlers whose destination stopped being a place to found a city this turn (a city
 * founded nearby, a border grown over it), judged only from what the viewer knows. Core keeps the
 * move going, so without this line the Settler would arrive and wait with no explanation.
 */
export function settlerSiteLines(before: PlayerView | null, after: PlayerView, ctx: ReportContext): ReportLine[] {
  if (!before) return [];
  return after.units.flatMap((u) => {
    const dest = before.units.find((b) => b.id === u.id)?.goto;
    if (u.owner !== after.me || u.kind !== 'Settler' || !dest || foundCityBlocker(before, dest)) return [];
    const why = foundCityBlocker(after, dest);
    if (!why) return [];
    const settler = `${unitLabel(ctx, u.id, u.owner, u.kind)} ${at(ctx, u.pos)}`;
    return [hexEq(u.pos, dest)
      ? line('orders', `${settler} stopped at its destination, but no city can be founded there now: ${why}`, {
        at: dest, players: [u.owner], weight: 2, tone: 'bad', details: ['Pick another site: the Settle lens shows the best spots.'] })
      : line('orders', `${settler} is heading for a site where no city can be founded now: ${why}`, {
        at: dest, players: [u.owner], weight: 2, tone: 'bad', details: ['It keeps moving there until you give it a new destination. The Settle lens shows the best spots.'] })];
  });
}

/** Your garrison the occupation lock held, free now that its city is secure: one line per unit, until it is answered. */
export function releasedGarrisonLines(before: PlayerView | null, after: PlayerView, ctx: ReportContext): ReportLine[] {
  return releasedGarrison(before, after).flatMap(({ unit, city }) => {
    const u = after.units.find((x) => x.id === unit)!;
    return [line('orders', `${unitLabel(ctx, u.id, u.owner, u.kind)}: ${city} is secure. Needs orders.`, {
      at: u.pos, players: [u.owner], weight: 1, tone: 'good', icon: 'fortify' })];
  });
}

/**
 * Age cards whose price you can pay as of this turn: "You can pay the Medieval Age's Tribute: 450 Gold for 1 VP".
 * Only the turn a card first becomes payable.
 */
export function objectiveCloseLines(before: PlayerView | null, after: PlayerView): ReportLine[] {
  return newlyPayable(before, after).map((c) => line('victory',
    `You can pay the ${c.age}’s ${c.name}: ${priceForVp(c)}`, {
      players: [after.me], weight: 2, tone: 'good',
      details: [['Pay it from the Age card in the Victory race. The VP is kept for good.', nextPriceLine(c) ? `${nextPriceLine(c)}.` : ''].filter(Boolean).join(' ')],
    }));
}

/** One turn's report lines. A watcher's name every empire, are good or bad news for nobody, and leave out what only a player can act on. */
export function turnLines(events: Event[], before: PlayerView | null, after: PlayerView, watching: boolean): ReportLine[] {
  if (watching) {
    const plain = (hp?: HpMark[]) => hp?.map((m) => ({ ...m, tone: 'neutral' as const }));
    // OrderFailed is written to whoever gave the order (it also carries a city's forced production changes).
    return formatEvents(events.filter((e) => e.type !== 'OrderFailed'), watcherContext(before ?? after, after)).map((l) => ({ ...l, tone: 'neutral', hp: plain(l.hp) }));
  }
  const ctx = contextFromViews(before ?? after, after);
  return [...formatEvents(events, ctx), ...releasedGarrisonLines(before, after, ctx), ...settlerSiteLines(before, after, ctx), ...(before ? objectiveCloseLines(before, after) : [])];
}

export type ReportFilter = 'mine' | 'team' | 'all';

export function filterLines(lines: ReportLine[], filter: ReportFilter, ctx: ReportContext): ReportLine[] {
  if (filter === 'all') return lines;
  const set = filter === 'mine' ? [ctx.me] : ctx.team;
  // Lines with no players (global announcements) always show.
  return lines.filter((l) => !l.players.length || l.players.some((p) => set.includes(p)));
}

export function groupLines(lines: ReportLine[]): { category: EventCategory; lines: ReportLine[] }[] {
  return CATEGORY_ORDER.map((category) => ({
    category,
    lines: lines.filter((l) => l.category === category).sort((a, b) => b.weight - a.weight),
  })).filter((g) => g.lines.length);
}

/** Unit paths per unit from UnitMoved events, in order, for the slide animation. */
export function movementPaths(events: Event[]): Map<number, Hex[]> {
  const paths = new Map<number, Hex[]>();
  const obscured = new Set<number>();
  for (const e of events) {
    if (e.type !== 'UnitMoved') continue;
    if (!e.from || !e.to) {
      obscured.add(e.unit);
      paths.delete(e.unit);
      continue;
    }
    if (obscured.has(e.unit)) continue;
    const p = paths.get(e.unit);
    if (p) p.push(e.to);
    else paths.set(e.unit, [e.from, e.to]);
  }
  return paths;
}

/** How many lines are good and bad for the viewer (the category chips: "Combat 1 bad · 1 good"). */
export function toneCounts(lines: ReportLine[]): Record<Tone, number> {
  const out: Record<Tone, number> = { good: 0, bad: 0, neutral: 0 };
  for (const l of lines) out[l.tone]++;
  return out;
}

/** "turn 18" never breaks before its number, nor "answer by turn 18" anywhere, and no line starts with a "·". */
export const keepTurns = (text: string) => text.replace(/\b(?:answer )?(?:by )?turn (?=\d)/gi, (m) => m.replaceAll(' ', '\u00a0')).replace(/(\d) of (?=\d)/g, '$1\u00a0of\u00a0').replaceAll(' · ', '\u00a0· ');

/** A line's text split around any literal prefix and HP marks, in order. */
export function lineSegments(l: ReportLine): { text: string; tone?: Tone; literal?: boolean }[] {
  const out: { text: string; tone?: Tone; literal?: boolean }[] = [];
  let rest = l.text;
  if (l.literalPrefix && rest.startsWith(l.literalPrefix)) {
    out.push({ text: l.literalPrefix, literal: true });
    rest = rest.slice(l.literalPrefix.length);
  }
  for (const m of l.hp ?? []) {
    const i = rest.indexOf(m.text);
    if (i < 0) continue;
    if (i > 0) out.push({ text: rest.slice(0, i) });
    out.push({ text: m.text, tone: m.tone });
    rest = rest.slice(i + m.text.length);
  }
  if (rest) out.push({ text: rest });
  return out;
}

/** An item in a report line: an improvement names its tile ("Farm, 1 tile W"), a Walls upgrade its stack, anything else its own name. */
function builtName(item: ProductionItem, ctx: Pick<ReportContext, 'cityPos' | 'cityWallsUpgrades'>, city: number, faction?: Faction): string {
  if (isWallsUpgrade(item)) {
    const upgrades = ctx.cityWallsUpgrades?.(city, 'before');
    return wallsUpgradeName(upgrades ?? 0, itemName({ kind: 'Building', building: 'Walls' }, faction));
  }
  const pos = item.kind === 'Improvement' ? ctx.cityPos(city) : null;
  return item.kind === 'Improvement' && pos ? improvementTitle(item, pos, null) : itemName(item, faction);
}

const isWallsUpgrade = (item: ProductionItem): boolean => item.kind === 'Building' && item.building === 'UpgradeWalls';

/** "Agra completed a Granary"-style line; a Walls upgrade names the fortification bonus reached or repair at the cap. */
function completedText(item: ProductionItem, ctx: ReportContext, city: number, faction?: Faction): string {
  if (isWallsUpgrade(item)) {
    const after = ctx.cityWallsUpgrades?.(city, 'after');
    const before = ctx.cityWallsUpgrades?.(city, 'before');
    const walls = itemName({ kind: 'Building', building: 'Walls' }, faction);
    // At max fortification (+50%) Upgrade Walls repairs the bar instead (upgrade count stays unchanged).
    if (after != null && before != null && after === before) return `${ctx.cityName(city)} repaired its ${walls}`;
    if (after != null && after > 0) return `${ctx.cityName(city)} fortified its ${walls} (+${after * WALL_UPGRADE_BONUS_PERCENT}%)`;
  }
  return `${ctx.cityName(city)} completed ${builtName(item, ctx, city, faction)}`;
}
