// The two goals that live in a city (rules 51): Rome's Colonia Victrix and Egypt's Royal Tomb.
// Whoever holds the city scores its faction's goal VP, so the city is public to every empire, through
// fog and on unexplored land (core `view.colonias`, `view.royal_tombs`). One place
// gives every surface its mark, its name and its words: the banner end-cap, the tile and banner
// hovers, the attack forecast, the race row, the ledger, the city panel and the report.
// Rules live in the core (`goals.rs`); nothing here decides who scores.
import { goalVpIn } from './missions/model';
import { isUnseated } from './capitalMark';
import { RULES } from './data';
import { empireIfMet, empireOfPlayer } from './empires';
import { verbFor } from './plural';
import { withThe } from './resources';
import type { CityId, Faction, Hex, Order, PlayerId, PlayerPublic, PlayerView, UnitId } from './types';

export type GoalCityKind = 'colonia' | 'tomb';

/** One goal city as every empire sees it. */
export interface GoalCity {
  kind: GoalCityKind;
  /** The empire whose goal it is (Rome for a Colonia, Egypt for a tomb). */
  of: PlayerId;
  /** Who holds the city, and so scores the goal now. */
  holder: PlayerId;
  city: CityId;
  at: Hex;
  name: string;
}

/** The one mark per goal, everywhere it appears. */
export const GOAL_CITY_ICON: Record<GoalCityKind, string> = { colonia: 'goal-colonia', tomb: 'goal-royal-tomb' };
/** The goal's own name, capitalised as a title. */
export const GOAL_CITY_TITLE: Record<GoalCityKind, string> = { colonia: 'Colonia Victrix', tomb: 'Royal Tomb' };
/** The faction whose goal each kind is. */
export const GOAL_CITY_FACTION: Record<GoalCityKind, Faction> = { colonia: 'Rome', tomb: 'Egypt' };
export const goalCityKindOf = (faction: Faction): GoalCityKind | null => (faction === 'Rome' ? 'colonia' : faction === 'Egypt' ? 'tomb' : null);

/** Core `goals::COLONIA_LEVEL`: the level a founding veteran needs. */
export const COLONIA_LEVEL: number = RULES.coloniaLevel;
/** Core `goals::COLONIA_BORDER_REACH`: a site counts when a rival owns a tile this close. */
export const COLONIA_REACH: number = RULES.coloniaBorderReach;
/** Core `goals::TOMB_TURNS`: turns of work before the tomb stands. */
export const TOMB_TURNS: number = RULES.tombTurns;

const goalVp = (view: object, kind: GoalCityKind) => goalVpIn(view as Pick<PlayerView, 'rule_experiments'>, GOAL_CITY_FACTION[kind]);
const possessive = (name: string) => (name.endsWith('s') ? `${name}'` : `${name}'s`);
/** A view that may say whom this seat has met. */
type NameView = Pick<PlayerView, 'me' | 'players'> & Partial<Pick<PlayerView, 'team' | 'diplomacy'>>;
/** The empire's name, or "an unknown empire" before this seat has met it. Someone who only watches knows them all. */
const nameOf = (view: NameView, id: PlayerId): string =>
  isUnseated(view) || !view.diplomacy ? empireOfPlayer(view, id) : empireIfMet(view as PlayerView, id);
const unmet = (view: NameView, id: PlayerId) => nameOf(view, id) !== empireOfPlayer(view, id);
const tiles = (n: number) => `${n} ${n === 1 ? 'tile' : 'tiles'}`;

/** Every standing goal city in the view. */
export function goalCities(view: Pick<PlayerView, 'colonias' | 'royal_tombs'>): GoalCity[] {
  return [
    ...(view.colonias ?? []).map((g) => ({ kind: 'colonia' as const, ...g })),
    ...(view.royal_tombs ?? []).map((g) => ({ kind: 'tomb' as const, ...g })),
  ];
}

/** The goal cities that stand in one city (a city can carry both, if a captured Colonia became Egypt's capital). */
export function goalCitiesAt(view: Pick<PlayerView, 'colonias' | 'royal_tombs'>, city: CityId): GoalCity[] {
  return goalCities(view).filter((g) => g.city === city);
}

/** Where each Royal Tomb under construction will stand (core `goals::tomb_site`, public): one per empire whose work is on. */
export function tombSites(view: Pick<PlayerView, 'tomb_sites'>): GoalCity[] {
  return (view.tomb_sites ?? []).map((g) => ({ kind: 'tomb' as const, ...g }));
}

/** The tomb under construction that will stand in this city, if any. */
export function tombSiteAt(view: Pick<PlayerView, 'tomb_sites'>, city: CityId): GoalCity | undefined {
  return tombSites(view).find((g) => g.city === city);
}

/** A planned tomb's hover line: "Egypt's Royal Tomb will stand here in 9 turns: 2 VP to whoever holds the city.",
 *  "Your Royal Tomb will stand here in 9 turns.", or, paused, "Egypt's Royal Tomb will stand here: 2 VP to whoever holds the city. Paused at 6 of 15 turns." */
export function tombSiteLine(view: NameView, g: Pick<GoalCity, 'of'>): string {
  // 0 with mission trees on: the tomb is only a deed, so nobody scores for holding it.
  const vp = goalVp(view, 'tomb');
  const p = view.players.find((x) => x.id === g.of);
  const st = p ? tombStatus(p) : null;
  const whose = goalCityName(view, { kind: 'tomb', of: g.of });
  if (st && !st.working) {
    if (g.of === view.me) return `${whose}, paused at ${st.turns} of ${st.target} turns, will stand here.`;
    return vp ? `${whose} will stand here: ${vp} VP to whoever holds the city. Paused at ${st.turns} of ${st.target} turns.` : `${whose} will stand here. Paused at ${st.turns} of ${st.target} turns.`;
  }
  const when = st ? ` in ${st.left} ${st.left === 1 ? 'turn' : 'turns'}` : '';
  return g.of === view.me || !vp ? `${whose} will stand here${when}.` : `${whose} will stand here${when}: ${vp} VP to whoever holds the city.`;
}

/** The seal a city's banner wears: a standing goal city (the tomb first if a city holds both), else a planned tomb, dashed. */
export function goalSealFor(view: Pick<PlayerView, 'colonias' | 'royal_tombs' | 'tomb_sites'>, city: CityId): { kind: GoalCityKind; of: PlayerId; dashed: boolean } | null {
  const standing = goalCitiesAt(view, city).sort((a, b) => Number(b.kind === 'tomb') - Number(a.kind === 'tomb'))[0];
  if (standing) return { kind: standing.kind, of: standing.of, dashed: false };
  const site = tombSiteAt(view, city);
  return site ? { kind: 'tomb', of: site.of, dashed: true } : null;
}


/** "Rome's Colonia Victrix", "Your Royal Tomb", or "An unknown empire's Royal Tomb" before you have met its empire. */
export function goalCityName(view: NameView, g: Pick<GoalCity, 'kind' | 'of'>): string {
  return g.of === view.me ? `Your ${GOAL_CITY_TITLE[g.kind]}` : `${possessive(nameOf(view, g.of).replace(/^an /, 'An '))} ${GOAL_CITY_TITLE[g.kind]}`;
}

type HoldView = Pick<PlayerView, 'me' | 'team' | 'players'> & Partial<Pick<PlayerView, 'diplomacy'>>;
const teamOf = (view: HoldView, id: PlayerId) => view.players.find((p) => p.id === id)?.team;

/** The one line every hover and panel prints for a goal city: whose goal, who scores now, and what a rival can do. */
export function goalCityLine(view: HoldView, g: GoalCity): string {
  const vp = goalVp(view, g.kind), what = goalCityName(view, g);
  // Mission trees: it is only a deed, so nobody scores for holding it.
  if (!vp) return `${what}.`;
  if (g.holder === view.me) return `${what}: you score ${vp} VP while you hold it.`;
  if (teamOf(view, g.holder) === view.team) return `${what}: your teammate scores ${vp} VP while holding it.`;
  if (unmet(view, g.holder)) return `${what}: the empire holding it scores ${vp} VP. Take the city to take the points.`;
  const name = empireOfPlayer(view, g.holder), holder = withThe(name), scores = verbFor(name, 'score');
  if (isUnseated(view)) return `${what}: ${holder} ${scores} ${vp} VP while holding it.`;
  return g.of === view.me
    ? `${what}: ${holder} ${scores} ${vp} VP while holding it. Retake the city to score them.`
    : `${what}: ${holder} ${scores} ${vp} VP while holding it. Take the city to take the points.`;
}

/** The goal points a capture of `city` by `captor` would take: one entry per goal city there that a rival team holds now. */
export function goalCityCaptures(view: Pick<PlayerView, 'players' | 'colonias' | 'royal_tombs'>, city: CityId, captor: PlayerId): { g: GoalCity; vp: number }[] {
  const captorTeam = view.players.find((p) => p.id === captor)?.team;
  return goalCitiesAt(view, city)
    .filter((g) => g.holder !== captor && view.players.find((p) => p.id === g.holder)?.team !== captorTeam)
    .map((g) => ({ g, vp: goalVp(view, g.kind) })).filter((c) => c.vp > 0);
}

/** The forecast's gilt line for a capture: "+2 VP while you hold Ostia: Rome's Colonia Victrix" ("an unknown empire's" before you have met it). */
export function goalCityCaptureLine(view: NameView, g: GoalCity, vp: number): string {
  return `+${vp} VP while you hold ${g.name}: ${g.of === view.me ? `your ${GOAL_CITY_TITLE[g.kind]}` : `${possessive(nameOf(view, g.of))} ${GOAL_CITY_TITLE[g.kind]}`}`;
}

// ---- Egypt's Royal Tomb: the public work and its count ----

export interface TombStatus {
  /** The work is on: none of the empire's cities builds or grows. */
  working: boolean;
  /** Turns of work done (kept across a pause). */
  turns: number;
  target: number;
  /** Turns of work still to do. */
  left: number;
}

/** An empire's public tomb work, or null when it has none under way and none counted. */
export function tombStatus(p: Pick<PlayerPublic, 'tomb_work' | 'tomb_turns'>): TombStatus | null {
  const working = !!p.tomb_work, turns = Math.min(p.tomb_turns ?? 0, TOMB_TURNS);
  if (!working && turns === 0) return null;
  return { working, turns, target: TOMB_TURNS, left: Math.max(0, TOMB_TURNS - turns) };
}

/** The persistent state, short enough for the top bar and a race chip: "Royal Tomb · 6 of 15 turns". */
export const tombShort = (st: TombStatus): string => `Royal Tomb · ${st.turns} of ${st.target} turns`;
/** The race chip's count: "6/15". */
export const tombChip = (st: TombStatus): string => `${st.turns}/${st.target}`;

/** The public countdown as one line, for another empire's row and card (third person). */
export function tombPublicLine(st: TombStatus): string {
  return st.working
    ? `Building its Royal Tomb: ${st.turns} of ${st.target} turns. Its cities do not build or grow.`
    : `Royal Tomb paused at ${st.turns} of ${st.target} turns.`;
}

/** The city the tomb would stand in now, named, for the confirm ("it will stand in Thebes"). */
export function tombSiteName(view: PlayerView): string | null {
  const id = view.actions?.tomb?.site;
  return id === null || id === undefined ? null : view.cities.find((c) => c.id === id)?.name ?? null;
}

/** Whether the viewer's empire is building its tomb now: every one of its cities is stopped. */
export function tombWorking(view: Pick<PlayerView, 'actions'>): boolean {
  return !!view.actions?.tomb?.working;
}

/** The Royal Tomb order queued this turn, if any: true builds, false pauses. */
export function pendingTomb(orders: readonly Order[]): boolean | null {
  const o = [...orders].reverse().find((x) => x.type === 'Action' && x.action.action === 'Tomb');
  return o && o.type === 'Action' && o.action.action === 'Tomb' ? o.action.build : null;
}

/** Whether the tomb work will be on at this turn's end, counting a Build or Pause order queued now: no city needs a build then. */
export function tombOnAfterOrders(view: Pick<PlayerView, 'actions'>, orders: readonly Order[]): boolean {
  return pendingTomb(orders) ?? tombWorking(view);
}

/** The city panel's and the overview's note on a stopped city. The work takes its new Food and Production,
 *  but stored Food still grows it and a build already paid for still finishes (`rules::cities`). */
export const tombCityNote = (growing: boolean, completing = false): string => completing
  ? (growing
    ? 'Working on the Royal Tomb: this city stores no new progress; its paid-for build still finishes.'
    : 'Working on the Royal Tomb: this city does not grow; its paid-for build still finishes.')
  : `Working on the Royal Tomb: this city does not build${growing ? '' : ' or grow'}.`;

/** Core tomb blockers mapped to a short phrase for a button's side; an unmapped one shows as the core wrote it. */
export function tombBlockerPhrase(blocker: string): string {
  if (blocker.startsWith('The Royal Tomb already stands in')) return blocker.replace('The Royal Tomb already stands in', 'It stands in');
  if (blocker === 'The Royal Tomb needs a city') return 'You need a city first.';
  return blocker;
}

/** What keeps a city's surplus Food from growing it (the tomb, the Inca's Tribute, Egypt's build): the growth slot's
 *  word, its reason (`why`) and that reason in a few words (`short`, for a card). Null when nothing takes it. */
export function foodTakenBy(city: string, by: { tomb: boolean; tribute: boolean; build: boolean }): { word: string; why: string; short: string } | null {
  if (by.tomb) return { word: 'Paused', why: tombCityNote(false), short: 'the Royal Tomb takes its Food' };
  if (by.tribute) return { word: 'Tribute', why: `Until the Tribute is paid, ${city} doesn't grow. Any surplus Food goes to the Tribute.`, short: 'the Tribute takes its Food' };
  if (by.build) return { word: 'Food builds instead', why: `While ${city} is building, its surplus Food goes into the build and the city doesn't grow. Choose Grow to grow the city.`, short: 'choose Grow to grow it' };
  return null;
}

// ---- Rome's Colonia Victrix: the founders and the sites ----

/** Whether this unit of yours founds the Colonia Victrix on a site that counts (a melee veteran at the level, while none stands). */
export function isColoniaFounder(view: Pick<PlayerView, 'actions'>, unit: UnitId): boolean {
  return !!view.actions?.colonia?.founders.includes(unit);
}

/** Whether this unit of yours is at full health, which founding a city takes. */
export function atFullHealth(view: Pick<PlayerView, 'units'>, unit: UnitId | null): boolean {
  return view.units.some((u) => u.id === unit && u.hp >= 100);
}

/** What a site that counts is, in one line (the settle legend's key and the no-site note). */
export const COLONIA_SITE_RULE = `A site counts if it is within ${tiles(COLONIA_REACH)} of a rival's land.`;
/** The legend line for the gilt ring. */
export const coloniaRingKey = (view: PlayerView | null): string => `Gilt ring: founds your Colonia Victrix${goalVpIn(view, 'Rome') ? ` (+${goalVpIn(view, 'Rome')} VP)` : ''}`;
/** The founding button on a site that counts. */
export const coloniaFoundLabel = (view: PlayerView): string => `Found Colonia Victrix${goalVpIn(view, 'Rome') ? ` · +${goalVpIn(view, 'Rome')} VP` : ''}`;
/** The hover's lead on a site that counts. */
export const coloniaSiteLead = (view: PlayerView | null): string => `Founding here makes your Colonia Victrix${goalVpIn(view, 'Rome') ? `: +${goalVpIn(view, 'Rome')} VP while you hold it` : ''}.`;
