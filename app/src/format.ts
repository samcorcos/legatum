import { victorySuffix } from './victoryReason';
import { continuingWars } from './peaceScope';
import { treatyNoun } from './deals';
import { RESOURCE_INFO, aWorks, withArticle, withThe } from './resources';
import { concessionText, demanded, isOccupied, offerAct, WAR_MOVED_ON, type Demanded, type PeaceAct } from './limitedWars';
import { pointsText, positionParts, weightReason } from './position';
import { WONDER_INFO, wonderBonusSentence } from './wonders';
import { diplomaticTeams, offerLabel } from './diplomacy';
import { COUNTERED } from './offerStatus';
import { ALLIANCE_SHARES, allianceTerms, allianceUpkeep } from './treaties';
import { ruinText, TILE_BUY_LOST_NEXT, tileBuyLostReason } from './celebrate/moments';
import { STOP_REASON } from './automation';
// Turn report: events -> human-readable lines, grouped and filterable. Battles are explained
// with the numbers that decided them (pillar 5: no hidden math).
import { improvementName, improvementTitle } from './improvements';
import type { Breakdown, CityView, Event, Faction, Hex, MissionPrize, PeaceProposal, PlayerId, PlayerView, ProductionItem, Resource, SettledCity, TechId, UnitKind, UpkeepPreview } from './types';
import { techCardUnlocks, techUnlockSummary } from './ui/techCardUnlocks';
import { eraName } from './ui/eraResearch';
import { CITY_HEAL, CITY_HP, CONSTANTINOPLE_WALLS_RECOVERY_PERCENT, WALLS_REPAIR_PER_TURN, cityCanFire } from './combat';
import { ageName, builtItemName, BUILDING_NAME, UNIT_STATS, unitIconName, GREAT_DEED, RULES, CAPTURE_RESISTANCE_TURNS, UNIT_NAME, itemName, pluralUnit, techName, wallsUpgradeName, WALL_UPGRADE_BONUS_PERCENT, MAX_WALL_UPGRADES, wallLevelLabel, theName, isNoGoldPlayer, resourceRevealedBy, eraWords } from './data';
import { isIndustryMode } from './industry';
import { unseated } from './capitalMark';
import { bearing, empireIfMet, empireNameOf, empireOfPlayer, empireTitle, placeName, possessiveOf, UNKNOWN_EMPIRE, unmetFaction, unmetPlayer, unmetTeam, upkeepWaiver } from './empires';
import { CAMP_CLEAR_GOLD, isBarbarian } from './barbarians';
import { campPrize } from './campPrize';
import { STRENGTH_PERCENT, perkName, perkSummary } from './promotion';
import { distance, hexEq } from './hex';
import { releasedGarrison } from './releasedGarrison';
import { allocateCityDamage, cityHits, forceText, fromText, type CityStrikeAllocation } from './siege';
import { foundCityBlocker } from './settlement';
import { claimedTile, growthUnlocks } from './milestones';
import { eventIcon } from './reportIcons';
import { HOLD_TURNS, holdRule, turnsWord } from './victoryHold';
import { isAircraft, isDogfight, isFighter, readyNotice } from './airText';
import { othersLost, renameSeats } from './buyCity';
import { pluralName, pluralPeople, possessiveName, upperFirst, verbFor } from './plural';
import { askWords, droppedWords, missionText, payerWords, prizeGiven } from './missions/catalog';
import { SMALL_COST } from './stockpile';
import { endedNote, endedText, isShort, paidGoods, paymentNote, paymentText, type PaidGood } from './peacePayments';

/** Core `MOVE_STOPPED_PREFIX`: the MoveBlocked reason that stops a move after repeated blocked turns. */
export const MOVE_STOPPED_PREFIX = 'move stopped after 2 blocked turns: ';
/** Core `movement::CITY_HELD`: a supporter of an attacked city stayed on its own tile while the garrison held. */
export const CITY_HELD_REASON = 'another of your units holds the city';
/** Core `FRIEND_BLOCK_PREFIX`: a step into a friend's tile that the friend did not leave; the rest names it. */
export const FRIEND_BLOCK_PREFIX = 'blocked by ';
/** Core's short reasons for a blocked step, in a sentence that says why the unit stopped. */
const BLOCK_WORDS: Record<string, string> = {
  'confirmed route is blocked': 'the route you gave it is blocked',
  'no route to the destination': 'there is no route to its destination',
  'enemy in the way': 'an enemy is in the way',
  'tile occupied': 'the next tile is occupied',
  'cannot attack from closed foreign territory': "it can't attack from closed borders",
};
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
  /** Opens this strategic resource in Trade, to buy it (e.g. Find Oil). */
  findResource?: Resource;
  /** News that needs you and has no card of its own: This Turn names it in one line (`urgentNews.ts`). */
  urgent?: Urgent;
  /** Your own finished technology: clicking the line shows its unlock card again. */
  reopenTech?: TechId;
  /** Your own era-up: clicking the line shows the takeover again (`era` is the 1-based `EraEntered.era`). */
  reopenEra?: { era: number; first: boolean };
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
  /** A second line that always shows, under the first. */
  note?: string;
  /** Peace payments: the painted goods paid, or the leader whose War or fall ended them, in place of the medallion. */
  goods?: readonly PaidGood[];
  face?: Faction;
  /** A treaty line wears that treaty's emblem in place of the medallion (Open Borders, deals). */
  treaty?: 'OpenBorders';
  /** A newly earned promotion, shown with the same insignia as its unit. */
  promotion?: { level: number; faction?: Faction };
}

/** The kinds of news This Turn names, most urgent first. Rare news leads, so frequent failed orders never hide it. */
export const URGENT_ORDER = ['settler', 'raid', 'scout', 'disbanded', 'failed', 'stopped'] as const;
/** What This Turn calls a line of `ReportLine.urgent`: "Settler captured", "Hymnal stopped building Settler". */
export interface Urgent { kind: (typeof URGENT_ORDER)[number]; label: string }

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
  /** Industry (Beta) composable material chains mode. */
  industry?: boolean;
  /** The viewer uses no Gold (the Inca's Mit'a): rewards are paid as Food. */
  noGold?: boolean;
  /** The buildings and units your own finished technology unlocked, in your faction's names. */
  techUnlocks?(tech: TechId): string[];
  teamName?(team: number): string;
  teamId?: number;
  /** Gold a turn an Alliance with this team costs the viewer, as the engine quotes it (`treaties.allianceUpkeep`). */
  allianceUpkeep?(team: number): number | undefined;
  /** Whether that Alliance costs nothing now (`empires.upkeepWaiver`). */
  allianceWaived?(team: number): boolean;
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
  /** What a Peace does (`limitedWars.peaceAct`): read on the board it is answered on, or `signed`, on the one it was signed on. */
  peaceAct?(p: PeaceProposal, signed: boolean): PeaceAct;
  /** What demands ask for: cities, a payment or both. */
  demanded?(p: PeaceProposal): Demanded;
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
  /** What clearing a barbarian camp on this tile gives the viewer (`campPrize.campPrize`). */
  campPrize?(hex: Hex): 'city' | string | null;
  /** Whether this unit of the viewer's own waits for a new order after the turn. */
  needsOrders?(id: number): boolean;
  /** Where the viewer last saw one of its units (before or after the turn), for naming it by place. */
  unitPos?(id: number): Hex | null;
  cityName(id: number): string;
  cityPos(id: number): Hex | null;
  /** Whether a city stands on this tile. */
  cityAt?(hex: Hex): boolean;
  /** The empire that founded a known city (`CityView::founder`), when known. */
  cityFounder?(id: number): PlayerId | null;
  /** Whether an army holds the city without owning it (Limited wars). */
  cityOccupied?(id: number): boolean;
  /** The city's legal owner (`occupied_from ?? owner`), when known from the views before/after the turn. */
  cityLegal?(id: number): PlayerId | undefined;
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
  /** A unit's or aircraft's kind in the view before the turn that resolved (an upgrade's source), when known. */
  unitKindBefore?(id: number): UnitKind | null;
  /** What a city's new population unlocked ("Settler"), from the post-turn view's forecasts. */
  growthUnlocks?(city: number, population: number): string | null;
  /** A claimed border tile's terrain and yields as its owner works it, when the viewer knows it. */
  claimedTile?(tile: Hex, owner: PlayerId): { terrain: string; yields: string | null } | null;
}

export function contextFromViews(before: PlayerView | null, after: PlayerView): ReportContext {
  const players = new Map(after.players.map((p) => [p.id, p]));
  const units = new Map<number, UnitKind>();
  const unitPos = new Map<number, Hex>();
  const cities = new Map<number, { name: string; pos: Hex; legal: PlayerId }>();
  const treaties = new Map<number, 'Alliance'>();
  for (const v of [before, after]) {
    if (!v) continue;
    for (const u of v.units) { units.set(u.id, u.kind); unitPos.set(u.id, u.pos); }
    for (const a of v.aircraft ?? []) units.set(a.id, a.kind);
    for (const c of v.cities) cities.set(c.id, { name: c.name, pos: c.pos, legal: c.occupied_from ?? c.owner });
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
    industry: isIndustryMode(after),
    playerFaction: (id) => (unmetPlayer(after, id) ? undefined : players.get(id)?.faction),
    unmetFaction: (faction) => unmetFaction(after, faction),
    noGold: isNoGoldPlayer(after),
    allianceUpkeep: (team) => allianceUpkeep(after, team),
    allianceWaived: (team) => upkeepWaiver(after, team) !== null,
    techUnlocks: (tech) => techCardUnlocks(after.research, tech, players.get(after.me)?.faction ?? 'India').filter((u) => u.kind !== 'Effect').map(techUnlockSummary),
    team,
    teamId: after.team,
    teamPlayers: (team) => after.players.filter((p) => p.team === team).map((p) => p.id),
    // An empire this seat has not met is "an unknown empire" in every line, as in Civ (`unmetTeam`).
    empireName: (team) => (unmetTeam(after, team) ? UNKNOWN_EMPIRE : empireTitle(after, team)),
    treatyKind: (id) => treaties.get(id) ?? null,
    peaceAct: (p, signed) => { const v = signed ? before : after; return v ? offerAct(v, p) : 'offer'; },
    demanded: (p) => (p.settlement ? demanded(after, p.to, p.settlement) : ''),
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
    campPrize: (hex) => campPrize(after, hex),
    needsOrders: (id) => after.units.some((u) => u.id === id && u.owner === after.me && !!u.needs_orders),
    unitPos: (id) => unitPos.get(id) ?? null,
    cityName: (id) => cities.get(id)?.name ?? `a city`,
    cityPos: (id) => cities.get(id)?.pos ?? null,
    cityAt: (hex) => [...cities.values()].some((c) => hexEq(c.pos, hex)),
    cityFounder: (id) => (after.cities.find((c) => c.id === id) ?? before?.cities.find((c) => c.id === id))?.founder ?? null,
    cityOccupied: (id) => after.cities.some((c) => c.id === id && isOccupied(c)),
    cityLegal: (id) => cities.get(id)?.legal,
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
    growthUnlocks: (city, population) => growthUnlocks(after, city, population),
    claimedTile: (tile, owner) => claimedTile(after, tile, players.get(owner)?.faction),
  };
}

/** The same names for someone who only watches: they own nothing and take no side, so every empire goes by its name. */
export function watcherContext(before: PlayerView | null, after: PlayerView): ReportContext {
  const ctx = contextFromViews(before, after);
  const reader = unseated(after);
  return {
    ...ctx, watching: true, me: reader.me, team: [], teamId: reader.team, noGold: false, campPrize: undefined, teamName: ctx.empireName,
    allied: () => false, ownCityAt: () => null, needsOrders: () => false,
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
const andList = (names: readonly string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`);
const escapeRegExp = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Core writes unit owners by player name ("blocked by AI 3's Scout"); say "your" or the empire instead. */
function renamePlayers(view: PlayerView, text: string, nameOf = empireIfMet): string {
  return view.players.filter((p) => p.name).sort((a, b) => b.name.length - a.name.length).reduce((out, p) => out.replace(
    new RegExp(`(^|[^\\w])${escapeRegExp(p.name)}'s `, 'g'),
    (_, before: string) => `${before}${p.id === view.me ? 'your' : possessiveOf(withThe(nameOf(view, p.id)))} `,
  ), text);
}

/** Use the viewer's empire names only when a core reason's subject uniquely identifies a player. */
function renameSubject(view: PlayerView, text: string, nameOf = empireIfMet): string {
  for (const p of view.players.filter((x) => x.name).sort((a, b) => b.name.length - a.name.length)) {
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

/** Supported defence (#5148): one detail sentence when supporters shared damage or replied. */
function supportDetail(shared: number, reply: number, totalTaken: number): string | null {
  const parts: string[] = [];
  if (shared > 0) parts.push(`${shared} ${shared === 1 ? 'supporting unit' : 'supporting units'} shared the damage.`);
  if (reply > 0) {
    parts.push(reply >= totalTaken
      ? `Support dealt all ${totalTaken} damage taken.`
      : `Support dealt ${reply} of the ${totalTaken} damage taken.`);
  }
  return parts.length ? parts.join(' ') : null;
}

/** One combined support summary line for a group of hits on one defender (#5148). */
function groupSupportDetail(group: readonly Battle[]): string | null {
  const maxShared = Math.max(0, ...group.map((b) => b.support_shared ?? 0));
  const totalReply = group.reduce((sum, b) => sum + (b.support_reply ?? 0), 0);
  const totalTaken = group.reduce((sum, b) => sum + b.damage_to_attacker, 0);
  return supportDetail(maxShared, totalReply, totalTaken);
}

/**
 * Shared wording for a hit on a city that reached its garrison (#5155):
 * "30 to city health and 11 to its garrison" (or with Walls, or garrison alone).
 * Returns null when the city split is unknown or out of date (`strike.past <= 0`),
 * so callers keep the plain total and append "The garrison lost N health." instead.
 */
function cityHitWithGarrison(
  alloc: { splitKnown: boolean; strike: CityStrikeAllocation } | null,
  garrisonLoss: number,
  wallsWord: string,
): { dealt: string; multi: boolean } | null {
  if (!alloc || !alloc.splitKnown || alloc.strike.past <= 0) return null;
  const st = alloc.strike;
  const parts: string[] = [];
  if (st.walls > 0) parts.push(`${st.walls} to ${wallsWord}`);
  if (st.hp > 0) parts.push(`${st.hp} to city health`);
  parts.push(`${garrisonLoss} to its garrison`);
  return { dealt: andList(parts), multi: parts.length > 1 };
}

/** One attacker's hit detail in a combined assault or city capture (#5155). */
function meleeHitDetail(
  attacker: string,
  b: Battle,
  alloc: { splitKnown: boolean; strike: CityStrikeAllocation } | null,
  wallsWord: string,
): string {
  const g = b.garrison_loss ?? 0;
  if (g > 0) {
    const split = cityHitWithGarrison(alloc, g, wallsWord);
    return split
      ? `${attacker} dealt ${split.dealt}${split.multi ? ',' : ''} and took ${b.damage_to_attacker}.`
      : `${attacker} dealt ${b.damage_to_defender} and took ${b.damage_to_attacker}. The garrison lost ${g} health.`;
  }
  if (alloc && alloc.splitKnown) {
    const st = alloc.strike;
    if (st.walls > 0 && st.hp > 0) return `${attacker} dealt ${st.walls} to Walls and ${st.hp} to city health, and took ${b.damage_to_attacker}.`;
    if (st.walls > 0) return `${attacker} dealt ${st.walls} to Walls and took ${b.damage_to_attacker}.`;
    if (st.hp > 0 && st.past > 0) return `${attacker} dealt ${st.hp} to city health and took ${b.damage_to_attacker}.`;
    if (st.walls === 0 && st.hp === 0) return `${attacker} dealt ${b.damage_to_defender} damage (already at 0 health) and took ${b.damage_to_attacker}.`;
  }
  return `${attacker} dealt ${b.damage_to_defender} and took ${b.damage_to_attacker}.`;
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
/** A shot that found a fallen, empty city at its last population (#4380): it did no damage at all. */
const didNothing = (b: Battle) => b.ranged && b.defender.kind === 'City' && b.damage_to_defender === 0 && b.defender_hp_after <= 0;
/** Ranged battles grouped by defender, kept only for simultaneous multi-attacker volleys (distinct attackers sharing final defender HP). */
function rangedVolleys(events: Event[]): Map<string, Battle[]> {
  const groups = new Map<string, Battle[]>();
  for (const e of events) if (e.type === 'Battle' && e.ranged && typeof e.attacker === 'number' && !didNothing(e)) {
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

/** The report groups hits across the turn, even when only some attackers took damage. */
function counterattackSummary(fights: Battle[]): string {
  const taken = fights.map((b) => b.damage_to_attacker).filter((n) => n > 0).sort((a, b) => b - a);
  if (!taken.length) return '';
  if (taken.length === 1) return `. Only one attacker took the counterattack: −${taken[0]}`;
  const who = taken.length === fights.length ? 'The attackers' : `${taken.length} of the ${fights.length} attackers`;
  const losses = taken.every((n) => n === taken[0]) ? `−${taken[0]} each` : taken.map((n) => `−${n}`).join(', ');
  return `. ${who} shared its counterattack: ${losses}`;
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
  if (city && !city.walls && (city.walls_hp ?? 0) > 0) return 'Unfinished walls absorb hits. The city fires once construction finishes.';
  return wallsRepairStatus(city) ?? `Hits land on ${walls === 'Walls' ? 'them' : 'it'} first.`;
}
function wallsRepairStatus(city?: CityView): string | null {
  const constantinople = Boolean(city?.constantinople_walls);
  const d = city?.detail;
  const breachedConstantinople = constantinople && (city?.walls_max_hp ?? 0) === 0;
  const damaged = city && (city.walls_max_hp ?? 0) > 0 && (city.walls_hp ?? 0) < (city.walls_max_hp ?? 0);
  if (!city || !d || (!damaged && !breachedConstantinople)) return null;
  if (d.walls_repair_blocked) return 'An adjacent enemy stops automatic repair.';
  if (d.walls_repair_in === 0) {
    if (breachedConstantinople) return `Rebuilding at ${CONSTANTINOPLE_WALLS_RECOVERY_PERCENT}% this turn.`;
    const rate = constantinople
      ? Math.floor(((city.walls_max_hp ?? 0) * CONSTANTINOPLE_WALLS_RECOVERY_PERCENT) / 100)
      : WALLS_REPAIR_PER_TURN;
    return `${constantinople ? 'Mending' : 'Repairing'} +${rate} a turn.`;
  }
  if (typeof d.walls_repair_in === 'number' && d.walls_repair_in > 0) {
    const verb = breachedConstantinople ? 'Rebuild' : 'Automatic repair';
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
  if (!city.walls && (city.walls_hp ?? 0) > 0) return { fires: false, text: `Finish ${wall} to fire` };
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
  const destroyed = e.defender_hp_after <= 0;
  let loss: number | null = e.damage_to_defender;
  if (destroyed && d.kind === 'Unit') {
    const before = unitHpBeforeBattle(e, d.unit, ctx);
    loss = before === null ? null : Math.min(e.damage_to_defender, before);
  }
  const hp = loss === null ? [] : [hpLoss(loss, d.owner, e.attacker_owner, mine)];
  const result = destroyed
    ? hp.length ? `${hp[0].text}, destroyed` : 'destroyed'
    : `${hp[0].text} (${e.defender_hp_after} left)`;
  const text = `${shooter} fired on ${target}${where}: ${result}`;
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
  // Battles in one stage share final health. A unit cannot fight again after dying,
  // so another damaging hit at zero makes the individual losses unknown.
  if (events.some((x) => x !== e && x.type === 'Battle' && (
    (x.attacker === unitId && x.damage_to_attacker > 0 && x.attacker_hp_after === 0) ||
    (x.defender.kind === 'Unit' && x.defender.unit === unitId && x.damage_to_defender > 0 && x.defender_hp_after === 0)
  ))) return null;
  const idx = events.indexOf(e);
  if (idx > 0) {
    for (let i = idx - 1; i >= 0; i--) {
      const prev = events[i];
      if (prev.type !== 'Battle') continue;
      // A simultaneous event like the unit's own ranged shot also records its death.
      if (prev.defender.kind === 'Unit' && prev.defender.unit === unitId && prev.defender_hp_after > 0) return prev.defender_hp_after;
      if (prev.attacker === unitId && prev.attacker_hp_after > 0) return prev.attacker_hp_after;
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
  // A shot at a city already on its last population did nothing (#4380): no health to take off.
  const harmless = didNothing(e);
  const totalOnly = harmless || cityAlloc !== null && (!cityAlloc.splitKnown || (s!.walls === 0 && s!.hp === 0));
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
  const damageDetail = (e.garrison_loss ?? 0) > 0 && d.kind === 'City'
    ? (() => {
        const g = e.garrison_loss!;
        const split = cityHitWithGarrison(cityAlloc, g, wallsWord);
        if (!split) {
          return e.ranged
            ? `${cap(atk)} dealt ${e.damage_to_defender} damage. The garrison lost ${g} health. A ranged attack, so the target couldn't hit back.`
            : `${cap(atk)} dealt ${e.damage_to_defender} and took ${e.damage_to_attacker}. The garrison lost ${g} health.`;
        }
        return e.ranged
          ? `${cap(atk)} dealt ${split.dealt}. A ranged attack, so the target couldn't hit back.`
          : `${cap(atk)} dealt ${split.dealt}${split.multi ? ',' : ''} and took ${e.damage_to_attacker}.`;
      })()
    : totalOnly
      ? `Dealt ${e.damage_to_defender} damage${harmless || cityAlloc!.splitKnown ? ' (city already at 0 health)' : ''}${tail}`
      : wallsHit && s!.hp > 0
        ? `Dealt ${s!.walls} to Walls (breached) and ${s!.hp} to city health${carryNote}${tail}`
        : wallsHit
          ? `Dealt ${s!.walls} to Walls${s!.wallsBefore !== null && s!.wallsAfter !== null ? ` (${s!.wallsBefore} → ${s!.wallsAfter})` : ''}, no health lost${carryNote}${tail}`
          : s && s.past > 0
            ? `Dealt ${s.hp} to city health${carryNote}${tail}`
            : e.ranged
              ? `Dealt ${e.damage_to_defender} damage. A ranged attack, so the target couldn't hit back.`
              : `Dealt ${e.damage_to_defender}, took ${e.damage_to_attacker}.`;
  const supportLine = supportDetail(e.support_shared ?? 0, e.support_reply ?? 0, e.damage_to_attacker);
  const details = [
    `Strength ${formatBreakdown(e.attacker_strength)} vs ${formatBreakdown(e.defender_strength)}`,
    damageDetail,
    ...(supportLine ? [supportLine] : []),
  ];
  if (e.meeting) details.push('Both units were moving and met head-on, so neither got a terrain or fortify bonus.');
  const involved = mine(e.attacker_owner) || mine(d.owner);
  const base = {
    at: e.at, from: e.attacker_at ?? null, players: [e.attacker_owner, d.owner],
    weight: involved ? 2 as const : 1 as const, tone: harmless ? 'neutral' as const : battleTone(e, mine), details,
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
    if (harmless || (totalOnly && cityAlloc!.splitKnown)) {
      rangedOutcome = `${harmless ? 'no damage' : defLossText} (already at 0 health)`;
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
  // Other teams' fights list both sides' health. Keep the approach on the map and give losses their own sentence.
  const fight = `${atk} ${verb} ${def}${where}${involved && from ? `,${from}` : ''}`;
  const showDefLoss = !omitDefDebit;
  const showAtkLoss = e.damage_to_attacker > 0 && !omitAtkDebit;
  const [atkSide, defSide] = battleSides(ctx, e, e.attacker);
  // Your own loss comes last, next to the health you have left.
  // Your unit against a rival's of the same name: the sentence has just named both.
  const twins = d.kind === 'Unit' && [e.attacker_owner, d.owner].includes(ctx.me) && !isBarbarian(e.attacker_owner) && !isBarbarian(d.owner)
    && unitName(ctx, e.attacker, e.attacker_owner) === unitName(ctx, d.unit, d.owner, d.unit_kind);
  const loser = (owner: PlayerId, side: string) => (!twins ? side : owner === ctx.me ? 'yours' : 'theirs');
  const sides = [
    ...(showAtkLoss ? [{ text: `${loser(e.attacker_owner, atkSide)} ${toAtk.text}`, hp: [toAtk] }] : []),
    ...(showDefLoss ? [{ text: totalOnly ? `${defLossText} to ${defSide}` : `${loser(d.owner, defSide)} ${defLossText}`, hp: defMarks }] : []),
  ];
  if (mine(e.attacker_owner)) sides.reverse();
  const losses = sides.length ? (involved ? ': ' : '. Losses: ') + sides.map((x) => x.text).join(', ') : '';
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
      // The line has just named the health lost, so "left" is enough, unless Walls were hit too.
      left = involved ? ` (${mineLeft}${wallsHit ? ' health' : ''} left)` : ` (${e.attacker_hp_after} vs ${e.defender_hp_after} health left)`;
    }
    return line(cat, `${fight}${losses}${left}.${next}`, { ...base, hp });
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
  return line(cat, `${fight}${losses}.${outcome ? ` ${outcome}` : ''}`, {
    ...base, ...(hp.length ? { hp } : {}),
  });
}

/** A mission's line in parts: ": its name" from the engine's catalog, and its city. An empire not met has neither, since both tell which people it is; a city you do not know comes without a name. */
function missionParts(e: { player: PlayerId; chapter: number; route: number; name: string; prize?: MissionPrize }, ctx: ReportContext): { met: boolean; title: string; place: string; lost: string; gave: string | null } {
  const people = ctx.playerFaction?.(e.player), met = people !== undefined;
  const text = missionText(people, e.chapter, e.route), name = text?.name;
  return { met, gave: prizeGiven(text, e.prize), title: name ? `: ${name}` : '', place: met && e.name ? ` in ${e.name}` : '', lost: met && e.name ? e.name : 'a city' };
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
      const fallen = e.player === ctx.me ? 'your empire' : whom(ctx, e.player);
      return line('combat', `${who(ctx, e.captor)} took ${city(e.capital)} and ${fallen} fell${n ? `: ${othersLost(n, e.camps)}` : ''}`, {
        at: ctx.cityPos(e.capital), players: [e.player, e.captor], weight: 2, icon: 'emblem-captured',
        tone: mine(e.captor) ? 'good' : mine(e.player) ? 'bad' : 'neutral',
        // The rule names Byzantium, so it waits until this seat has met it (`capitalFallLine`).
        details: [...(n ? [`${e.camps ? 'Now barbarian camps' : 'Destroyed'}: ${e.cities.map(city).join(', ')}.`] : []), ...(ctx.unmetFaction?.('Byzantium') ? [] : [`When Byzantium’s capital falls, armies keep the Byzantine cities they hold. The rest ${e.camps ? 'become barbarian camps' : 'are destroyed'}.`])],
      });
    }
  }
}

/** Rules and reasons that end in advice to a player, without the advice. */
const plainFor = (text: string) => text
  .replace(' Order it again to attack next turn.', '').replace('; move a melee unit in', '')
  .replace('Kill it before it reaches its camp, or raiders will follow.', 'If it reaches its camp, raiders will follow.')
  .replace(/Destroy its guard, then move a military unit onto the camp for (.+?)\. /, 'A military unit that moves onto the camp after its guard falls earns $1. ')
  .replace('Clear the camp to stop future raids.', 'Clearing the camp stops future raids.')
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
    .replace(/\bYou got\b/, `${cap(name)} got`).replace(/\byou ran out\b/, `${name} ran out`).replace(/\byour\b/g, whose);
  let text = plain(l.text);
  if (e.type === 'ResourcesRevealed' && e.city === null) text = `${text.slice(0, text.indexOf(':'))}: no deposit inside ${whose} borders yet`;
  if (e.type === 'ResearchQueueAdvanced' && !e.next) text = `${whose} research queue is finished`;
  return { ...l, text: capEmpire(text), details: l.details.filter((d) => d !== 'Banked for your next Buy order.').map((d) => capEmpire(plain(d))) };
}

export function formatEvent(e: Event, ctx: ReportContext): ReportLine {
  const l = ctx.watching ? watcherLine(e, formatEventLine(e, ctx), ctx) : formatEventLine(e, ctx);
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
    details: [nearRule(own ? 'self' : ally ? 'ally' : 'rival')],
    reopenHold: { ...near, near: true },
  });
}

/** What losing a rival's city does to its VP, on a rival's near-victory card and alarm. */
const NEAR_RULE = 'Capture a city to deny its VP. Keep a rival capital at Peace to score it yourself.';

/** `NEAR_RULE` for a rival; for your own team or an ally, what they stand to lose, since neither is yours to attack. */
export function nearRule(stance: 'self' | 'ally' | 'rival'): string {
  if (stance === 'rival') return NEAR_RULE;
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
  // Only the player's own news: a teammate's failed order is theirs to fix, and a watcher has none.
  const urgent = (owner: PlayerId, kind: Urgent['kind'], label: string) => (owner === ctx.me && !ctx.watching ? { urgent: { kind, label } } : {});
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
  // Limited wars: terms that ask for cities or a payment are demands, not an offer.
  const demands = (p: PeaceProposal) => {
    const act = ctx.peaceAct?.(p, true), whose = (t: number) => (t === ctx.teamId ? 'your' : possessiveName(empire(t)));
    return act === 'demand' ? `${whose(p.from)} demands` : act === 'surrender' ? `${whose(p.from)} demand for ${whose(p.to)} surrender` : null;
  };
  const demanded = (p: PeaceProposal) => {
    const act = ctx.peaceAct?.(p, false), us = p.from === ctx.teamId;
    if (act !== 'surrender' && act !== 'demand') return null;
    const what = act === 'demand' ? `${ctx.demanded?.(p) || 'cities'}${us ? ` from ${empire(p.to)}` : ''}` : `${us ? possessiveName(empire(p.to)) : 'your'} surrender`;
    return `${us ? 'you demanded' : `${empire(p.from)} ${verbFor(label(p.from), 'demand')}`} ${what}`;
  };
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
  const peaceDetails = (p: Pick<PeaceProposal, 'kind' | 'from' | 'to' | 'required_teams' | 'settlement'>, accepted = false) => {
    if ((p.kind ?? 'Peace') !== 'Peace') return [];
    const pay = p.settlement?.concession;
    const paid = pay ? [`${pay.payer === ctx.me ? 'You' : cap(who(ctx, pay.payer))} ${accepted ? pay.payer === ctx.me ? 'pay' : verbFor(who(ctx, pay.payer), 'pay') : 'would pay'} ${whom(ctx, pay.recipient)} ${p.settlement?.imposed && (pay.gold || (pay.resource && pay.at_once)) ? 'up to ' : ''}${concessionText(pay)}.`] : [];
    if (!p.required_teams?.length) return paid;
    const continued = (ctx.peaceContinuing?.(p.from, p.to) ?? []).map(([a, b]) => {
      const owner = a === ctx.teamId || b === ctx.teamId ? ctx.teamId : [a, b].includes(p.from) ? p.from : p.to;
      const enemy = a === owner ? b : a;
      return owner === ctx.teamId ? `Your war with ${empire(enemy)} continues.`
        : `The war between ${both(empire(owner!), empire(enemy))} continues.`;
    });
    return [[`Peace ${accepted ? 'ended' : 'would end'} only ${peaceWar(p)}.`,
      ...continued, accepted ? 'Both teams agreed.' : 'Both teams must agree.'].join(' '), ...paid];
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
      const none = e.population_lost === 0;
      const killed = `${none ? 'no' : e.population_lost} population`;
      // Rules 147: air strikes that outlasted the garrison (including the killing strike with damage to spare).
      const over = e.overkill ?? 0;
      const how = over > 0 && over === e.population_lost ? 'air strikes spilling past its garrison' : 'bombardment';
      const overRule = 'An air strike that kills a fallen city\'s garrison with damage to spare, or a later strike that turn, kills 1 population, but never the last.';
      return line('combat', `${whose} ${ctx.cityName(e.city)} lost ${killed} to ${e.by === ctx.me ? 'your' : possessiveOf(who(ctx, e.by))} ${how}: ${none ? "ranged attacks can't kill the last one" : `${e.population_left} left`}`, {
        at: e.at, players: [e.by, e.owner], weight: mine(e.owner) ? 2 : 1,
        tone: none ? 'neutral' : mine(e.owner) ? 'bad' : mine(e.by) ? 'good' : 'neutral',
        details: [over > 0
          ? (mine(e.owner) ? `${overRule} Fighters or an Air Defence stop strikes.` : overRule)
          : none ? (mine(e.owner) ? 'An enemy melee unit can capture it. Move a unit in.' : mine(e.by) ? 'Move a melee unit in to take it.' : 'Only a melee unit can take it.') : mine(e.owner) ? 'A unit inside takes the hits first.' : 'Each hit on a city at 0 health with nobody in it kills 1 population, but never its last.'],
      });
    }
    case 'CityRazed': {
      if (e.ordered) return line(e.occupied && mine(e.from) ? 'losses' : 'combat', `${who(ctx, e.by)} razed ${e.occupied ? `${e.from === ctx.me ? 'your' : possessiveOf(who(ctx, e.from))} city ` : ''}${at(ctx, e.at)}${e.food ? ` and gained ${e.food} Food` : e.sack_gold === undefined ? '' : ` and gained ${e.sack_gold} Gold`}`, {
        at: e.at, players: [e.by, e.from], weight: mine(e.by) || (e.occupied && mine(e.from)) ? 2 : 1,
        tone: mine(e.by) ? 'neutral' : 'bad',
        ...(e.occupied && mine(e.by) ? { details: ['Neighbours count it as a conquest. The unit that held it can move again.'] } : {}),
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
      const goldPart = e.food ? ` (+${e.food} Food)` : e.gold && e.gold > 0 ? ` (+${e.gold} Gold)` : '';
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
      const partner = r.a === ctx.teamId ? r.b : r.b === ctx.teamId ? r.a : null;
      const upkeep = partner === null || ctx.noGold ? undefined : ctx.allianceUpkeep?.(partner);
      const early = partner === null ? 'leaving before then is a betrayal' : ctx.noGold ? 'leaving is unavailable until then, and declaring War is a betrayal'
        : `leaving before then costs ${terms.breachCost} Gold and is a betrayal`;
      return diplomacyLine(`Alliance ${between(r.a, r.b)} signed · begins turn ${r.effective_turn}`, { weight: 2,
        details: [ALLIANCE_SHARES,
          ...(partner !== null && ctx.noGold ? ['You pay no upkeep.'] : upkeep ? [partner !== null && ctx.allianceWaived?.(partner) ? `No upkeep for now. Later, you pay ${upkeep} Gold a turn.` : `You pay ${upkeep} Gold a turn.`, 'Neither pays while either ally is at War with an empire close to winning.'] : []),
          ...(until ? [`Protected until turn ${until}: ${early}.`] : [])] });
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
        ...(ours && closed ? { details: ['Units already inside must walk out. They can’t attack, heal or fortify there.'] } : {}) });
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
        details: [`Leaving an Alliance within ${terms.protectedTurns} turns of signing or declaring war on an ally is a betrayal. So is choosing war against a former ally within 10 turns of leaving, or declaring war on an empire while paying it Gold each turn. The betrayed team won't ally with the betrayer for ${b.until - b.turn} turns.`],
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
              ? 'No treaty stood between you, so the war began at once.'
              : 'No treaty stood between them, so the war began at once.'],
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
          'Borders are closed. Units left inside must walk out. They can’t attack, heal or fortify there.'],
      });
    }
    case 'WarSettled': {
      const groups = (rows: SettledCity[]) => {
        const out = new Map<PlayerId, string[]>();
        for (const r of rows) out.set(r.to, [...(out.get(r.to) ?? []), r.name]);
        return [...out];
      };
      const listed = andList;
      const parts = [...groups(e.ceded).map(([to, names]) => `${listed(names)} now ${names.length === 1 ? 'belongs' : 'belong'} to ${whom(ctx, to)}`),
        ...groups(e.returned).map(([to, names]) => `${listed(names)} ${names.length === 1 ? 'goes' : 'go'} back to ${whom(ctx, to)}`)];
      const all = [...e.ceded, ...e.returned];
      const won = all.some((r) => mine(r.to));
      const lost = e.ceded.some((r) => mine(r.legal)) || e.returned.some((r) => mine(r.holder));
      return line('diplomacy', `${e.fallen == null ? 'War settled' : e.fallen === ctx.me ? 'After your empire fell' : `After ${whom(ctx, e.fallen)} fell`}: ${parts.join(' · ')}`, {
        at: all[0] ? ctx.cityPos(all[0].city) : null, players: [...new Set(all.flatMap((r) => [r.legal, r.holder, r.to]))],
        weight: 2, tone: won === lost ? 'neutral' : won ? 'good' : 'bad',
      });
    }
    case 'WarWearied':
      // Only the tired team and an observer are told; an observer reads whose it is.
      return diplomacyLine(cap(`${e.team === ctx.teamId ? 'War weariness reached' : `${empire(e.team)} reached war weariness`} ${e.total} in the war with ${empire(e.enemy)}`), {
        weight: 2, tone: e.team === ctx.teamId ? 'bad' : 'neutral', details: ['Weariness never ends a War. Only Peace stops it.'],
      });
    case 'ProposalCreated': return diplomacyLine(`${demanded(e.proposal) ?? offerFrom(e.proposal)}${dealGold(e.proposal)} · ${answerWords(e.proposal)} by turn ${e.proposal.respond_by}`, { weight: 1, details: peaceDetails(e.proposal), ...(ctx.teamId === e.proposal.to ? { openInboxTeam: e.proposal.from } : {}) });
    case 'ProposalAccepted': case 'ProposalRejected': case 'ProposalWithdrawn': case 'ProposalExpired':
      if (e.type === 'ProposalAccepted' && e.proposal.settlement?.imposed) {
        const { from, to } = e.proposal, us = to === ctx.teamId;
        const verb = ctx.peaceAct?.(e.proposal, true) === 'annex' ? 'annexed' : 'imposed Peace on';
        return diplomacyLine(`${from === ctx.teamId ? 'you' : empire(from)} ${verb} ${us ? 'you' : empire(to)}${us ? ': all your cities were occupied, so you couldn’t refuse' : ''} · turn ${e.effective_turn}`, { weight: 2, tone: us ? 'bad' : 'neutral', details: peaceDetails(e.proposal, true) });
      }
      if (e.type === 'ProposalAccepted' && ctx.peaceAct?.(e.proposal, true) === 'surrender') {
        const { from, to } = e.proposal, us = to === ctx.teamId;
        return diplomacyLine(`${us ? 'you' : empire(to)} surrendered to ${from === ctx.teamId ? 'you' : empire(from)} · turn ${e.effective_turn}`, { weight: 2, tone: us ? 'bad' : 'good', details: peaceDetails(e.proposal, true) });
      }
      return diplomacyLine(`${(e.type !== 'ProposalAccepted' && demands(e.proposal)) || offer(e.proposal)} ${e.type === 'ProposalRejected' ? 'declined' : e.type.slice(8).toLowerCase()}${e.type === 'ProposalAccepted' && e.proposal.kind === 'Peace' && e.proposal.required_teams?.length ? ` · ended ${peaceWar(e.proposal)}` : ''} · turn ${e.effective_turn}`, { weight: 1, details: e.type === 'ProposalAccepted' ? peaceDetails(e.proposal, true) : [] });
    case 'ProposalInvalidated': {
      const ours = [e.proposal.from, e.proposal.to].includes(ctx.teamId ?? -1);
      if ((e.proposal.kind ?? 'Peace') === 'Peace' && e.reason === WAR_MOVED_ON && ours) {
        const moved = peaceMovedCities(e.proposal, ctx);
        const why = moved.length ? `${andList(moved)} changed hands` : rename(e.reason);
        return diplomacyLine(`${demands(e.proposal) ?? offer(e.proposal)} ended: ${why}`, {
          weight: 2,
          details: ['The War goes on. Offer new terms in Diplomacy if you still want Peace.'],
          ...urgent(ctx.me, 'failed', 'Peace not signed'),
          ...(other !== undefined && !ctx.watching ? { openInboxTeam: other } : {}),
        });
      }
      return diplomacyLine(e.reason === COUNTERED ? `${demands(e.proposal) ?? offerFrom(e.proposal)} answered with a counter-offer` : `${demands(e.proposal) ?? offer(e.proposal)} ended: ${rename(e.reason)}`, { weight: 1,
        // Accepted, then held up by units inside a rival's land: neither side has the Alliance it agreed to.
        ...(e.reason === ALLIANCE_WAR_WAITS && ours ? urgent(ctx.me, 'failed', 'Alliance not signed') : {}) });
    }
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
      if (/ (rode away|took shelter in a city) before your .+ reached it\.$|took shelter in the Mountains\./.test(e.reason)) {
        return line('orders', rename(e.reason), {
          at: e.at,
          players: [e.owner],
          weight: mine(e.owner) ? 2 : 0,
          ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} didn’t attack`),
        });
      }
      // Supported defence: a military unit's move into your own held city supports it when the city is attacked,
      // and stands by otherwise. A civilian's is an ordinary blocked move.
      {
        const mover = ctx.unitKind(e.unit);
        const supported = e.owner === ctx.me && e.toward && (!mover || UNIT_STATS[mover].military) ? ctx.ownCityAt?.(e.toward) ?? null : null;
        if (supported && e.reason === CITY_HELD_REASON) {
          return line('combat', `${unitLabel(ctx, e.unit, e.owner)} supported ${supported} from beside it`, {
            at: e.at, players: [e.owner], weight: 1,
            details: ['Supporters share the city\'s damage and fight back from their own tile. If the garrison falls, a supporter takes its place.'],
          });
        }
        if (supported && (e.reason.startsWith(MOVE_STOPPED_PREFIX) || e.reason.startsWith(FRIEND_BLOCK_PREFIX))) {
          // It asks for orders after a second quiet turn, or at once when it was sent on a confirmed route.
          const stopped = e.reason.startsWith(MOVE_STOPPED_PREFIX) || !!ctx.needsOrders?.(e.unit);
          return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stayed beside ${supported} and gave no support${stopped ? '. Needs orders' : ''}`, {
            at: e.at, players: [e.owner], weight: stopped ? 2 : 1, tone: 'neutral',
            details: [stopped ? 'Order it again while enemies can reach the city.'
              : 'One more turn without support ends the order.'],
            ...(stopped ? urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} stopped supporting ${supported}`) : {}),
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
          ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} stopped moving`),
        });
      }
      // A move onto a unit of a team at Peace never attacks it: say so plainly, never as hidden movement.
      if (e.reason.startsWith(PEACE_BLOCK_PREFIX) && mine(e.owner)) {
        const isCity = e.reason === PEACE_CITY_REASON;
        const atPeace = `${e.owner === ctx.me ? "you're" : "they're"} at Peace`;
        const why = isCity ? `${atPeace} with its owner` : `${rename(e.reason.slice(PEACE_BLOCK_PREFIX.length))} is there and ${atPeace}`;
        const kind = ctx.unitKind(e.unit);
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} couldn't enter ${e.toward ? location(ctx, e.toward) : 'the tile'}: ${why}`, {
          at: e.at, players: [e.owner], weight: 2, tone: 'neutral', ...urgent(e.owner, 'failed', `${unitName(ctx, e.unit, e.owner)} couldn’t move`),
          details: e.owner !== ctx.me ? [] : [kind && !UNIT_STATS[kind].military ? 'Give this unit a new order.'
            : 'A move never attacks at Peace. Declare War to attack, or give this unit a new order.'],
        });
      }
      // Units of teams not at War stepped onto one tile: the stronger moved in, nobody fought.
      if (e.reason.startsWith(OUTMATCHED_PREFIX)) {
        const reason = rename(e.reason.slice(OUTMATCHED_PREFIX.length)).replace(/([ (])-(\d)/g, '$1−$2');
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} couldn't enter ${e.toward ? location(ctx, e.toward) : 'the tile'}: ${reason}`, {
          at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 0, tone: 'neutral', ...urgent(e.owner, 'failed', `${unitName(ctx, e.unit, e.owner)} couldn’t move`),
          details: [mine(e.owner)
            ? `Empires not at War never fight over a tile: the stronger side moves in. This unit stayed put${ctx.needsOrders?.(e.unit) ? '. Give' : ' and keeps its order; give'} it a new route.`
            : 'Empires not at War never fight over a tile: the stronger side moves in. This unit stayed put.'],
        });
      }
      // An attack never walks away from its target to go around the enemies in front of it.
      if (e.reason === ENEMIES_IN_THE_WAY) {
        const place = e.toward ? ctx.place?.(e.toward) : null;
        const target = !place ? 'its target' : place.includes(' of ') ? `its target, ${place}` : place;
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} held: enemies block the way to ${target}. Needs orders.`, {
          at: e.at, players: [e.owner], weight: mine(e.owner) ? 2 : 0, tone: 'neutral', ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} didn’t attack`),
          ...(mine(e.owner) ? { details: ['An attack never walks away from its target. Attack the enemy in the way, or give a new order.'] } : {}),
        });
      }
      // A confirmed route that is blocked, or a route that is gone, asks for orders at once: news, not a wait.
      if (e.owner === ctx.me && !ctx.watching && (ctx.needsOrders?.(e.unit) || e.reason === 'no route to the destination')) {
        const why = BLOCK_WORDS[e.reason] ?? rename(e.reason).replace(/\.$/, '');
        return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stopped${e.at ? ` ${at(ctx, e.at)}` : ''} and needs orders: ${why}`, {
          at: e.at, players: [e.owner], weight: 2, ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} stopped moving`),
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
      const missed = urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} didn’t attack`);
      switch (e.outcome) {
        case 'Followed': return line('orders', `${prey} slipped away; ${own} followed but couldn't reach it this turn. Needs orders.`, {
          ...base, at: e.at, weight: 2, details: [ONE_TURN_ATTACK], ...missed,
        });
        case 'OutOfReach': return line('orders', `${cap(own)} couldn't reach ${prey}${where} this turn. Needs orders.`, {
          ...base, at: e.at, weight: 2, details: [ONE_TURN_ATTACK], ...missed,
        });
        case 'Attacked': return line('combat', `${prey} slipped away; ${own} followed and attacked it${where}`, { ...base, weight: 1 });
        case 'LostSight': return line('orders', `${prey} slipped away; ${own} lost sight of it and needs orders`, {
          ...base, at: e.at, weight: 2, ...missed,
        });
        case 'ChasedOutOfSight': return line('orders', `${cap(own)} chased ${prey} out of sight without catching it. Needs orders.`, {
          ...base, at: e.at, weight: 2, details: [ONE_TURN_ATTACK], ...missed,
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
    case 'Bounce': {
      // One of yours on a confirmed route asks for orders at once.
      const waiting = e.units.filter((id) => ctx.needsOrders?.(id));
      const names = waiting.map((id, i) => (i ? unitLabel(ctx, id, ctx.me).replace(/^Your /, 'your ') : unitLabel(ctx, id, ctx.me)));
      return line(waiting.length ? 'orders' : 'movement', `${e.units.length} units tried to enter ${location(ctx, e.tile)} at once, so all stayed where they were${waiting.length ? `. ${names.join(' and ')} ${waiting.length > 1 ? 'need' : 'needs'} orders.` : ''}`, {
        at: e.tile, ...(waiting.length ? { weight: 2, ...urgent(ctx.me, 'stopped', `${unitName(ctx, waiting[0], ctx.me)} stopped moving`) } : {}),
        details: ['They couldn\'t all fit on that tile, so none of them moved in. Each keeps its destination.'],
      });
    }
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
        at: e.at, players: [e.owner], weight: 2, tone: 'neutral', ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner, e.unit_kind)} stopped healing`),
      });
    case 'AutomationStopped':
      return line('orders', `${unitLabel(ctx, e.unit, e.owner)} stopped auto-explore: ${STOP_REASON[e.reason]}. Needs orders.`, {
        at: e.at, players: [e.owner], weight: 2, tone: 'neutral', ...urgent(e.owner, 'stopped', `${unitName(ctx, e.unit, e.owner)} stopped exploring`),
      });
    case 'ProvinceFormed':
      return line('cities', `${who(ctx, e.owner)} formed a new province, ${e.name}, at ${ctx.cityName(e.city)}`, {
        at: e.at, players: [e.owner], weight: 2, tone: toneFor(e.owner),
      });
    case 'UnitDisbanded':
      // The reason is the news: never hide it behind the expander (F10).
      return line('orders', `${unitLabel(ctx, e.unit, e.owner)} was disbanded${e.reason === 'Disbanded by order' ? '' : `: ${e.reason}`}`, {
        players: [e.owner],
        tone: toneFor(e.owner, false),
        ...(e.reason === 'Disbanded by order' ? {} : urgent(e.owner, 'disbanded', `${cap(unitName(ctx, e.unit, e.owner))} disbanded`)),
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
        ...urgent(e.from, 'settler', 'Settler captured'),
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
    case 'CityLiberated':
      return line(mine(e.from) ? 'losses' : 'combat', e.by !== undefined
        ? `${who(ctx, e.by)} freed ${ctx.cityName(e.city)} and returned it to ${whom(ctx, e.to)}`
        : `${ctx.cityName(e.city)} returned to ${whom(ctx, e.to)}`, {
        at: e.at, players: [e.from, e.to, ...(e.by !== undefined ? [e.by] : [])], weight: 2,
        tone: mine(e.to) || (e.by !== undefined && mine(e.by)) ? 'good' : mine(e.from) ? 'bad' : 'neutral',
      });
    case 'GuardLeft': {
      const guard = cap(unitLabel(ctx, e.unit, e.owner, e.unit_kind));
      const why = e.why === 'Relieved' ? `: ${possessive(ctx, e.city_owner).replace(/^Your$/, 'your')} soldier took its place`
        : e.why === 'Attacked' ? `: it can't fight an attacker at Peace with ${whom(ctx, e.owner)}`
          : e.why === 'WarBegan' ? ': War began' : ': the Alliance ended';
      return line('combat', `${guard} left ${ctx.cityName(e.city)}${why}${e.lost ? '. No tile was free, so it disbanded' : ''}`, {
        at: e.at, players: [e.owner, e.city_owner], weight: 1, tone: e.lost ? toneFor(e.owner, false) : 'neutral',
        ...(e.lost ? urgent(e.owner, 'disbanded', `${unitName(ctx, e.unit, e.owner, e.unit_kind)} disbanded`) : {}),
      });
    }
    case 'CityCaptured': {
      // A combined assault that broke the city and its garrison in one stage is one line.
      const assault = combinedAssaults(ctx.events ?? []).get(assaultKey({ kind: 'City', city: e.city, owner: e.from }));
      const garrisonLost = (ctx.events ?? []).some((x) => x.type === 'UnitDestroyed' && x.owner === e.from
        && hexEq(x.at, ctx.cityPos(e.city)));
      const bounty = e.food ? ` and gained ${e.food} Food` : e.bounty ? ` and seized ${e.bounty} Gold` : '';
      // A city coming home to its founder keeps all its population (core `battle.rs::capture_city`).
      const home = ctx.cityFounder?.(e.city) === e.to;
      // Peace or its army's end can send it home the same turn, with no resistance left (core `limited_wars`).
      const wentBack = (ctx.events ?? []).some((x) => (x.type === 'WarSettled' && x.returned.some((c) => c.city === e.city)) || (x.type === 'CityLiberated' && x.city === e.city));
      const homeText = home ? '. The city came home with its full population' : '';
      const text = assault
        ? `${ctx.cityName(e.city)} fell to a combined assault by ${assaultForce(ctx, assault)}; ${garrisonLost ? 'its garrison was destroyed and the city captured' : 'the city was captured'}${bounty}${homeText}${counterattackSummary(assault)}`
        : home
          ? `${who(ctx, e.to)} retook ${ctx.cityName(e.city)} from ${whom(ctx, e.from)} with its full population${bounty}`
          : `${who(ctx, e.to)} captured ${ctx.cityName(e.city)} from ${whom(ctx, e.from)}${bounty}`;
      const captureWalls = wallsOf(ctx, e.from);
      const captureSupport = assault ? groupSupportDetail(assault) : null;
      return line(mine(e.from) && !mine(e.to) ? 'losses' : 'combat', text, {
        at: ctx.cityPos(e.city),
        players: [e.from, e.to],
        weight: 2,
        tone: mine(e.to) ? 'good' : mine(e.from) ? 'bad' : 'neutral',
        details: [
          ...(assault ?? []).map((b) => {
            const attacker = cap(unitLabel(ctx, b.attacker as number, b.attacker_owner));
            return (b.garrison_loss ?? 0) > 0
              ? meleeHitDetail(attacker, b, cityBattleAllocation(b, ctx), captureWalls)
              : `${attacker} dealt ${b.damage_to_defender} and took ${b.damage_to_attacker}.`;
          }),
          ...(captureSupport ? [captureSupport] : []),
          // One line, always last: an alarm lists it after the assault's battles.
          [
            home ? '' : 'When a city first falls in a War, it loses half its population, never below 1.',
            wentBack ? '' : ctx.cityOccupied?.(e.city) ? 'It makes nothing until Peace.' : `It resists for ${CAPTURE_RESISTANCE_TURNS} turns (no output).`,
          ].filter(Boolean).join(' '),
        ].filter(Boolean),
      });
    }
    case 'WallsBreached': {
      const by = e.by ?? null;
      const text = mine(e.owner)
        ? `${ctx.cityName(e.city)}'s Walls fell. You can start rebuilding now.`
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
    case 'SoldierHired':
      return line('cities', `${who(ctx, e.player)} hired ${withArticle(itemName({ kind: 'Unit', unit: e.kind }, 'Celts'))} at a ${ctx.cityAt?.(e.camp) ? 'city' : 'barbarian camp'}${mine(e.player) ? ` for ${e.gold} Gold` : ''}`, {
        at: e.at, players: [e.player], weight: mine(e.player) ? 1 : 0, tone: toneFor(e.player),
      });
    case 'CityBought': case 'CapitalFell':
      return buyCityLine(e, ctx, mine);
    case 'MarketBought':
      return line('economy', `${e.standing ? `${possessive(ctx, e.player)} every-turn purchase` : who(ctx, e.player)} bought ${e.amount} ${e.kind} for ${e.gold} Gold`, { players: [e.player] });
    case 'MarketSold': {
      const standing = e.standing ?? 0;
      const seller = standing === e.amount ? `${possessive(ctx, e.player)} every-turn sale` : who(ctx, e.player);
      const mixed = standing > 0 && standing < e.amount;
      return line('economy', `${seller} sold ${e.amount} ${e.kind} for ${e.gold} Gold${mixed ? `. ${possessive(ctx, e.player)} every-turn sale made up ${standing} of them.` : ''}`, { players: [e.player] });
    }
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
        details: [],
      });
    case 'TechResearched':
      // Your own tech names what it unlocked (as growth does) and reopens its unlock card from the report.
      return line('science', `${who(ctx, e.player)} researched ${techName(e.tech, ctx.industry)}${e.player === ctx.me && ctx.techUnlocks?.(e.tech).length ? ` · unlocks ${ctx.techUnlocks(e.tech).join(', ')}` : ''}`, {
        players: [e.player],
        ...(e.player === ctx.me ? { reopenTech: e.tech } : {}),
        weight: mine(e.player) ? 1 : 0,
        tone: toneFor(e.player),
      });
    case 'RecursiveAiAgain':
      return line('science', `${who(ctx, e.player)} researched Recursive AI again: ${ctx.playerFaction?.(e.player) === 'Egypt' ? `Food that builds now makes ${e.percent}% more progress` : `cities now make ${e.percent}% more Production`}`, {
        players: [e.player],
        weight: mine(e.player) ? 2 : 0,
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
    case 'ConcessionDelivered': {
      const names = { me: ctx.me, who: (id: PlayerId) => who(ctx, id) }, short = isShort(e);
      return line('economy', paymentText(e, names), {
        players: [e.from, e.to], weight: 2, note: paymentNote(e, names), goods: paidGoods(e),
        tone: e.to === ctx.me ? (short ? 'bad' : 'good') : short && e.from === ctx.me ? 'bad' : 'neutral',
      });
    }
    case 'ConcessionCancelled': {
      const names = { me: ctx.me, who: (id: PlayerId) => who(ctx, id) };
      return line('economy', endedText(e, names), {
        players: [e.from, e.to], weight: 2, tone: e.to === ctx.me ? 'bad' : 'neutral', note: endedNote(e),
        face: ctx.playerFaction?.(e.fallen ?? (e.from === ctx.me ? e.to : e.from)),
      });
    }
    case 'ConquestsCounted':
      return line('diplomacy', `${e.team === ctx.teamId ? 'Your conquests' : `Conquests of ${empire(e.team)}`}: +${pointsText(e.conquest.points)} points, now ${pointsText(e.total)} of 12`, {
        weight: 1, details: e.team === ctx.teamId ? [weightReason(e.position), positionParts(e.position)].filter(Boolean) : [],
      });
    case 'CapitalLost':
      return line('victory', `${who(ctx, e.player)} no longer ${e.player === ctx.me ? 'hold' : verbFor(who(ctx, e.player), 'hold')} the original capital ${e.name}: −1 VP`, {
        at: ctx.cityPos(e.capital), players: [e.player], weight: 2, tone: e.player === ctx.me ? 'bad' : 'neutral',
      });
    case 'EraEntered': {
      // Public, 1-based era (2 Classical .. 9 Future), sent the turn the previous era's last technology landed: every
      // player sees it, the first empire into an era is a notable line for all; the Age it begins has its own line (`AgeBegan`).
      const era = eraName(e.era - 1);
      const text = `${e.player === ctx.me ? 'You' : who(ctx, e.player)} entered the ${eraWords(era)}${e.first ? ' first' : ''}`;
      return line('victory', text, {
        players: [e.player],
        weight: e.first || mine(e.player) ? 2 : 1,
        tone: toneFor(e.player),
        details: e.first ? [`${e.player === ctx.me ? 'You are' : `${cap(who(ctx, e.player))} ${isOrAre(who(ctx, e.player))}`} the first empire into the ${eraWords(era)}.`] : [],
        ...(e.player === ctx.me ? { reopenEra: { era: e.era, first: e.first } } : {}),
      });
    }
    case 'AgeBegan': {
      // World Ages: the engine's one announcement of an Age. It names no player, so every report filter shows it. It stands in for the first empire's `EraEntered` line (`formatEvents`).
      const era = eraName(e.era - 1);
      const mineFirst = e.first === ctx.me;
      return line('victory', `The ${ageName(era)} began: ${mineFirst ? 'You' : who(ctx, e.first)} entered the ${eraWords(era)} first.`, {
        players: [], weight: 2, tone: toneFor(e.first), ...(mineFirst ? { reopenEra: { era: e.era, first: true } } : {}),
      });
    }
    case 'GreatWorkCompleted':
      return line('victory', `${who(ctx, e.player)} ${e.again ? 'retook' : e.player === ctx.me ? 'hold' : verbFor(who(ctx, e.player), 'hold')} ${theName(BUILDING_NAME[e.building])}`, {
        players: [e.player], weight: 2, tone: toneFor(e.player),
      });
    case 'GreatWorkLost':
      return line('victory', `${who(ctx, e.player)} lost ${theName(BUILDING_NAME[e.building])}`, {
        players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'good',
      });
    case 'MissionBegun': {
      const m = missionParts(e, ctx);
      const [payer, ask] = e.asks ?? [];
      const asks = payer === undefined ? '' : `. It asks ${whom(ctx, payer)} for ${askWords(ask!)} in a Peace`;
      return line('victory', `${who(ctx, e.player)} began a mission${m.place}${m.title}${asks}`, { at: m.met ? ctx.cityPos(e.city) : undefined, players: payer === undefined ? [e.player] : [e.player, payer], openLedger: true,
        // The empire that is to pay is told too.
        ...(payer !== undefined && mine(payer) ? { weight: 2, tone: 'bad' as const } : {}) });
    }
    case 'MissionCompleted': {
      const m = missionParts(e, ctx);
      return line('victory', `${who(ctx, e.player)} ${e.again ? 'scored a mission again' : 'completed a mission'}${m.place}${m.title} (+${e.vp} VP${m.gave ? ` and ${m.gave}` : ''})`, {
        at: m.met ? ctx.cityPos(e.city) : undefined, players: [e.player], weight: 2, tone: toneFor(e.player), openLedger: true,
      });
    }
    case 'MissionTarget': {
      const people = ctx.playerFaction?.(e.player), title = missionText(people, e.chapter, e.route)?.name ?? 'a mission';
      const opts = { at: e.city !== undefined ? ctx.cityPos(e.city) : undefined, players: e.owner === undefined ? [e.player] : [e.player, e.owner], openLedger: true };
      if (!mine(e.player) && !ctx.watching) return line('victory', `A mission of ${who(ctx, e.player)} names your city ${e.name ?? ''}: ${title}`, { ...opts, weight: 2, tone: 'bad' });
      const named = ctx.watching ? `${cap(possessive(ctx, e.player))} mission “${title}”` : `“${title}”`;
      return line('victory', e.old ? `${named} no longer names ${e.old}: ${droppedWords('it', e.why, ctx.watching)}` : `${named} names ${e.name}${e.owner !== undefined ? `, a city of ${whom(ctx, e.owner)}` : ''}`, { ...opts, weight: e.old ? 2 : 0 });
    }
    case 'MissionCancelled': case 'MissionCutOff': {
      const title = missionText(ctx.playerFaction?.(e.player), e.chapter, e.route)?.name ?? 'a mission';
      const named = ctx.watching ? `${cap(possessive(ctx, e.player))} mission “${title}”` : `“${title}”`;
      const what = e.type === 'MissionCutOff' ? 'goes on, but your army knows no way to its cities now'
        : (() => {
          const why = [...(e.lost ?? []).map(([name, drop]) => droppedWords(name, drop, ctx.watching)), ...(e.payer ? [payerWords(whom(ctx, e.payer[0]), e.payer[1], ctx.watching)] : [])];
          return `was cancelled${why.length ? ': ' : ''}${why.join(', ')}`;
        })();
      return line('victory', `${named} ${what}`, { players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'neutral', openLedger: true });
    }
    case 'MissionLost': {
      const m = missionParts(e, ctx);
      return line('victory', e.vp === 0 ? `${who(ctx, e.player)} lost ${m.lost}, so the mission there ended${m.title}`
        : `${who(ctx, e.player)} lost ${m.lost} and its mission${m.title} (−${e.vp} VP)`, {
        players: [e.player], weight: 2, tone: mine(e.player) ? 'bad' : 'good', openLedger: true,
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
      return line('victory', e.player === ctx.me ? `The Royal Tomb stands in ${e.name}: your cities build and grow again` : `${possessiveOf(who(ctx, e.player))} Royal Tomb stands in ${e.name}`, {
        at: e.at, players: [e.player], weight: 2, tone: mine(e.player) ? 'good' : 'neutral', icon: 'goal-royal-tomb',
      });
    case 'SignalBroadcast': {
      const names = e.receivers.map((r) => who(ctx, r));
      const received = e.receivers.includes(ctx.me);
      const text = e.from === ctx.me
        ? `You shared learning: ${names.length ? `${names.join(', ')} each gain` : 'nobody gains'} ${e.techs_each} free technologies of their choice`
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
        : `${who(ctx, e.owner)} built the Yam Relay Station: roads now link every city to ${city}.`, {
        players: [e.owner],
        at: e.at,
        weight: 2,
        tone: mine(e.owner) ? 'good' : 'neutral',
        details: [`${e.linked} ${e.linked === 1 ? 'city' : 'cities'} joined. A road tile costs 1 move; a unit that starts its turn on a road has +1 move (+2 with Railways). Roads never close a border.`],
      });
    }
    case 'VeteranRetired': {
      const last = e.retired >= e.of, name = unitName(ctx, e.unit, e.player, e.kind);
      return line('victory', `${who(ctx, e.player)} retired a ${name} with honour in ${ctx.cityName(e.city)}: ${e.retired} of ${e.of} toward ${GREAT_DEED.Sparta.name}`, {
        players: [e.player],
        weight: last ? 2 : 1,
        tone: 'good',
      });
    }
    case 'WildCalled':
      return line('victory', e.player === ctx.me || ctx.team.includes(e.player)
        ? `${e.player === ctx.me ? 'You' : who(ctx, e.player)} called the warbands: ${e.camps} wild ${e.camps === 1 ? 'camp now stands' : 'camps now stand'} in ${e.camps === 1 ? 'your territory' : 'your cities'}`
        : `${who(ctx, e.player)} called the warbands: ${e.camps} wild ${e.camps === 1 ? 'camp now stands' : 'camps now stand'} in its land. Clearing one pays the usual Gold`, {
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
      // The player's choice, not a fight: filed under Orders, never War.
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
          ? `${tech ? techName(tech, ctx.industry) : 'Research'} reveals Oil: you have no Oil deposit inside your borders yet. Tanks and aircraft cost Oil. Buy some at the World Market or claim a deposit.`
          : `${tech ? techName(tech, ctx.industry) : 'Research'} reveals ${name}: you have no ${name} deposit inside your borders yet. Bring one inside to get ${name}.`, {
          players: [e.player],
          weight: mine(e.player) ? 1 : 0,
          tone: toneFor(e.player),
          ...(oilCrisis && mine(e.player) ? { findResource: 'Oil' as const } : {}),
        })
        : line('economy', e.supply === 0
          ? `${name} found near ${ctx.cityName(e.city)}. Build ${aWorks(e.resource)} on it to get ${name}.`
          : `${name} found near ${ctx.cityName(e.city)}: +${e.supply} ${name} a turn`, {
          players: [e.player],
          weight: mine(e.player) ? 2 : 0,
          tone: toneFor(e.player),
        });
    }
    case 'DepositLow':
    case 'DepositEmpty': {
      const what = `The ${RESOURCE_INFO[e.resource].name} ${e.city === null ? 'in your land' : `near ${ctx.cityName(e.city)}`}`;
      return line('economy', e.type === 'DepositEmpty' ? `${what} has run out` : `${what} runs out in ${e.turns} ${e.turns === 1 ? 'turn' : 'turns'} (${e.left} left)`, {
        at: e.at,
        players: [e.player],
        weight: mine(e.player) ? 2 : 0,
        tone: toneFor(e.player, false),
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
      return line('economy', `${unitLabel(ctx, e.unit, e.owner)} removed Siege: +${SMALL_COST} ${ctx.industry ? 'Steel' : 'Iron'}`, {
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
          at, players: [e.player], weight: mine(e.player) ? 1 : 0, tone: toneFor(e.player, false), ...urgent(e.player, 'failed', production.label),
        });
      }
      // Core names units by id ("Settler 62 could not found a city"): name them by kind and place.
      const unit = (id: number) => {
        const pos = ctx.unitPos?.(id);
        return `${unitLabel(ctx, id, e.player)}${pos ? ` ${at(ctx, pos)}` : ''}`;
      };
      const named = (text: string) => rename(text.replace(/\b(?:Settler|[Uu]nit|aircraft) (\d+)\b/g, (_, id: string) => unit(Number(id)).replace(/^Your /, 'your ')));
      // The cause may be hidden by fog. Suggest a retry without guessing what stopped the move.
      const move = /^Move of unit (\d+) failed$/.exec(e.reason);
      // A reason that starts with the unit is the whole sentence: "Your Settler at Brasslock could not found a city: …".
      const lead = /^(?:Settler|Unit) (\d+)(:?) (.*)$/s.exec(e.reason);
      const text = move ? `${unit(Number(move[1]))} couldn't reach its destination.${e.player === ctx.me ? ' Try a nearer explored tile.' : ''}`
        : lead ? `${unit(Number(lead[1]))}${lead[2]} ${named(lead[3])}`
        : e.player === ctx.me ? `Order failed: ${named(e.reason)}` : `${who(ctx, e.player)}: order failed: ${named(e.reason)}`;
      return line('orders', text, {
        players: [e.player],
        weight: mine(e.player) ? 1 : 0,
        tone: toneFor(e.player, false),
        ...urgent(e.player, 'failed', failedOrderLabel(e.reason, (id) => cap(unitName(ctx, id, e.player)))),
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
        details: [holdRule(e.target, e.turns_needed), 'This is the first turn held.'],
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
    case 'BarbarianCampDiscovered': {
      const prize = ctx.campPrize ? ctx.campPrize(e.at) : ctx.noGold ? `${CAMP_CLEAR_GOLD} Food if you have an unoccupied city` : `${CAMP_CLEAR_GOLD} Gold`;
      const reward = prize === 'city'
        ? 'move any military unit except a Scout onto the camp to found a city there'
        : `move a military unit onto the camp ${prize ? `for ${ctx.noGold ? `${CAMP_CLEAR_GOLD} Food if you have an unoccupied city` : prize}` : 'to clear it'}`;
      return line('discoveries', `Barbarian camp sighted ${at(ctx, e.at)}`, {
        at: e.at,
        players: ctx.team,
        weight: 1,
        details: [`Destroy its guard, then ${reward}. ${ctx.playerFaction?.(ctx.me) === 'Celts' ? "Barbarians don't attack you." : 'Its scouts bring raiders to cities they find.'}`],
      });
    }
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
        ...urgent(e.owner, 'scout', `Barbarian scout spotted ${ctx.cityName(e.city)}`),
      });
    case 'BarbarianRaidLaunched':
      return line('combat', `Barbarians from a camp to the ${e.direction} are set to raid ${ctx.cityName(e.city)}`, {
        at: ctx.cityPos(e.city),
        players: [e.owner],
        weight: 2,
        tone: toneFor(e.owner, false),
        ...urgent(e.owner, 'raid', `Barbarians will raid ${ctx.cityName(e.city)}`),
        details: ['Raiders capture Settlers, attack units in the open and pillage improvements. A city without Walls can be burned, or looted if it is a capital. Clear the camp to stop future raids.'],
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
  if (!m) return message ? `${message[0].toUpperCase()}${message.slice(1)}` : message;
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
  .replace(/\.+$/, ''); // the caller adds the full stop ("build Upgrade Walls instead.." read twice)

/** Core `diplomacy::ALLIANCE_WAR_WAITS`: it doesn't say whose units are in the way. */
const ALLIANCE_WAR_WAITS = "This Alliance would start a War that can't begin yet";

/** Cities whose change of hands this turn cancelled `p` (`WAR_MOVED_ON`), from the turn's events. */
function peaceMovedCities(p: PeaceProposal, ctx: ReportContext): string[] {
  const sideA = new Set(ctx.teamPlayers?.(p.from) ?? []);
  const sideB = new Set(ctx.teamPlayers?.(p.to) ?? []);
  const betweenSides = (a: PlayerId, b: PlayerId) => (sideA.has(a) && sideB.has(b)) || (sideB.has(a) && sideA.has(b));
  const claimed = new Set([...(p.settlement?.claims.map((c) => c.city) ?? []), ...(p.settlement?.cities ?? [])]);
  const seen = new Set<number>();
  const names: string[] = [];
  const add = (id: number, fallback?: string) => {
    if (seen.has(id)) return;
    seen.add(id);
    const name = ctx.cityName(id);
    const resolved = name === 'a city' ? fallback : name;
    if (resolved) names.push(resolved);
  };
  for (const ev of ctx.events ?? []) {
    if (ev.type === 'CityCaptured') {
      const legal = ctx.cityLegal?.(ev.city) ?? ev.from;
      if (claimed.has(ev.city) || betweenSides(legal, ev.to)) add(ev.city);
    } else if (ev.type === 'CityLiberated') {
      if (claimed.has(ev.city) || betweenSides(ev.from, ev.to)) add(ev.city);
    } else if (ev.type === 'CityRazed' && claimed.has(ev.city)) {
      add(ev.city);
    } else if (ev.type === 'CityBought' && (claimed.has(ev.city) || betweenSides(ev.seller, ev.buyer))) {
      add(ev.city);
    } else if (ev.type === 'WarSettled') {
      for (const row of [...ev.ceded, ...ev.returned]) {
        if (claimed.has(row.city)) add(row.city, row.name);
      }
    }
  }
  return names;
}

/** A failed order's name in This Turn: whose it was, or what didn't happen. The report has the reason. */
function failedOrderLabel(reason: string, unit: (id: number) => string): string {
  const what = /^(City not bought|Gold gift not given)\b/.exec(reason);
  if (what) return what[1]!;
  // Units inside a rival's land hold up a War (core `diplomacy::held_up`).
  const held = /^You can't (declare|join) (?:this )?War while /.exec(reason)?.[1];
  if (held) return held === 'declare' ? 'War not declared' : 'War not joined';
  const id = /\b(?:Settler|unit|aircraft) (\d+)\b/i.exec(reason);
  return id ? `${unit(Number(id[1]))}’s order failed` : 'An order failed';
}

/**
 * Core reports a city's production changes it didn't choose as OrderFailed: "Hymnal can no longer
 * produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked", and
 * "Hymnal skipped queued Pikeman: Needs 10 Iron …; kept in queue". These read as city news, not a
 * failed order, and say what happens to the progress and what to do next.
 */
function cityProductionFailure(reason: string): { city: string; text: string; label: string } | null {
  const stopped = /^(.+?) can no longer produce (.+?): (.+?)(?:; its (\d+) Production stays banked)?$/s.exec(reason);
  if (stopped) {
    const [, city, item, why, banked] = stopped;
    return { city, label: `${city} stopped building ${item}`, text: `${city} can no longer build ${item}: ${plainBlocker(why)}. ${banked ? `Its ${banked} Production is kept for the ${item}. ` : ''}Choose a new build.` };
  }
  const skipped = /^(.+?) skipped queued (.+?): (.+?)(; kept in queue)?$/s.exec(reason);
  if (skipped) {
    const [, city, item, why, kept] = skipped;
    return { city, label: kept ? `${city}: ${item} is waiting` : `${city} dropped ${item}`, text: kept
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
  const named = new Set<unknown>();
  const moved = new Map<number, { idx: number; steps: number; to: Hex; owner: PlayerId }>();
  // Split counterattack: one line per defender that several units attacked, and only that line
  // says whether it was destroyed. A captured city's line is its CityCaptured line.
  const assaults = combinedAssaults(events);
  const volleys = rangedVolleys(events);
  const captured = new Set(events.flatMap((x) => (x.type === 'CityCaptured' ? [x.city] : [])));
  const mine = (p: PlayerId) => p === ctx.me || ctx.team.includes(p);
  for (const e of events) {
    // The Age line tells who entered the era first, so the first empire's own entry line folds into it.
    if (e.type === 'EraEntered' && e.first && events.some((x) => x.type === 'AgeBegan' && x.era === e.era)) continue;
    // The Gold of a Peace is told with the payment it belongs to.
    if (e.type === 'GoldGiven' && events.some((x) => x.type === 'ConcessionDelivered' && x.from === e.from && x.to === e.to && x.gold === e.amount)) continue;
    // The towns lost with Constantinople are on its line.
    if (e.type === 'CityRazed' && events.some((x) => x.type === 'CapitalFell' && x.cities.includes(e.city))) continue;
    // A support order that stood by a second quiet turn has one line, its stop.
    if (e.type === 'MoveBlocked' && !e.reason.startsWith(MOVE_STOPPED_PREFIX) // So has any other move that stops.
      && events.some((x) => x.type === 'MoveBlocked' && x.unit === e.unit && x.reason.startsWith(MOVE_STOPPED_PREFIX))) continue;
    // The city's own line says what the bombardment did, so a shot that did nothing has none.
    if (e.type === 'Battle' && didNothing(e) && events.some((x) => x.type === 'CityBombarded' && hexEq(x.at, e.at))) continue;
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
        details: [
          ...group.map((b, i) => {
            const atk = cap(b.air_strike && !ctx.unitKind(b.attacker as number)
              ? `${possessive(ctx, b.attacker_owner)} air strike`
              : unitLabel(ctx, b.attacker as number, b.attacker_owner));
            const str = `strength ${formatBreakdown(b.attacker_strength)} vs ${formatBreakdown(b.defender_strength)}`;
            if (d.kind === 'City' && (b.garrison_loss ?? 0) > 0) {
              const g = b.garrison_loss!;
              const alloc = cityAlloc ? { splitKnown: cityAlloc.splitKnown, strike: cityAlloc.strikes[i] } : null;
              const split = cityHitWithGarrison(alloc, g, wallsWord);
              return split
                ? `${atk} dealt ${split.dealt} (${str}).`
                : `${atk}: ${b.damage_to_defender} damage (${str}). The garrison lost ${g} health.`;
            }
            const st = cityAlloc?.splitKnown && cityAlloc.wallsLost > 0 ? cityAlloc.strikes[i] : null;
            if (st) {
              if (st.walls > 0 && st.hp > 0) return `${atk}: −${st.walls} ${wallsWord} and −${st.hp} health (${str}).`;
              if (st.walls > 0) return `${atk}: −${st.walls} ${wallsWord} (${str}).`;
              if (st.hp > 0) return `${atk}: −${st.hp} health (${str}).`;
              return `${atk}: ${b.damage_to_defender} damage, already at 0 health (${str}).`;
            }
            return `${atk}: ${b.damage_to_defender} damage (${str}).`;
          }),
          ...(groupSupportDetail(group) ? [groupSupportDetail(group)!] : []),
        ],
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
      const reply = counterattackSummary(group);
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
        ? `${d.owner === ctx.me ? 'Your city ' : ''}${ctx.cityName(d.city)} ${hpAfter <= 0 ? 'fell to 0 health under' : `held${cityLeft} against`} a combined assault by ${force}${reply}`
        : fallenName
          ? `${fallenName} (${unitLabel(ctx, d.unit, d.owner, d.unit_kind).replace(/^Your /, 'your ')}) was destroyed ${at(ctx, e.at)} in a combined assault by ${force}${reply}`
          : `${cap(unitLabel(ctx, d.unit, d.owner, d.unit_kind))} ${hpAfter <= 0 ? 'was destroyed' : 'held'} ${at(ctx, e.at)} ${hpAfter <= 0 ? 'in' : `(${hpAfter} health left) against`} a combined assault by ${force}${reply}`;
      const assaultLoss = d.kind === 'Unit' && hpAfter <= 0 && mine(d.owner) && group.some((b) => !mine(b.attacker_owner));
      out.push(line(assaultLoss ? 'losses' : 'combat', text, {
        at: e.at, from: e.attacker_at ?? null, players: [e.attacker_owner, d.owner], weight: 2,
        tone: mine(e.attacker_owner) && !mine(d.owner) ? 'good' : mine(d.owner) && !mine(e.attacker_owner) ? 'bad' : 'neutral',
        details: [
          ...group.map((b, i) =>
            meleeHitDetail(cap(unitLabel(ctx, b.attacker as number, b.attacker_owner)), b, allocs[i] ?? null, wallsWord),
          ),
          ...(groupSupportDetail(group) ? [groupSupportDetail(group)!] : []),
        ],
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
    const l = formatEvent(e, ctx);
    // Two events can tell of one stop (a blocked attack, then its missed target): the first, which has the cause, names it.
    if (l.urgent?.kind === 'stopped' && 'unit' in e) {
      if (named.has(e.unit)) delete l.urgent;
      named.add(e.unit);
    }
    out.push(l);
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
        at: dest, players: [u.owner], weight: 2, tone: 'bad', urgent: { kind: 'failed', label: 'Settler needs a new city site' }, details: ['Pick another site: the Settle lens shows the best spots.'] })
      : line('orders', `${settler} is heading for a site where no city can be founded now: ${why}`, {
        at: dest, players: [u.owner], weight: 2, tone: 'bad', urgent: { kind: 'failed', label: 'Settler needs a new city site' }, details: ['It keeps moving there until you give it a new destination. The Settle lens shows the best spots.'] })];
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

/** One turn's report lines. A watcher's name every empire, are good or bad news for nobody, and leave out what only a player can act on. */
export function turnLines(events: Event[], before: PlayerView | null, after: PlayerView, watching: boolean): ReportLine[] {
  if (watching) {
    const plain = (hp?: HpMark[]) => hp?.map((m) => ({ ...m, tone: 'neutral' as const }));
    // OrderFailed is written to whoever gave the order (it also carries a city's forced production changes).
    return formatEvents(events.filter((e) => e.type !== 'OrderFailed'), watcherContext(before ?? after, after)).map((l) => ({ ...l, tone: 'neutral', hp: plain(l.hp) }));
  }
  const ctx = contextFromViews(before ?? after, after);
  return [...formatEvents(events, ctx), ...releasedGarrisonLines(before, after, ctx), ...settlerSiteLines(before, after, ctx)];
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
  return item.kind === 'Improvement' && pos ? improvementTitle(item, pos, null) : builtItemName(item, faction);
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
