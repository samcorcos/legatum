// The victory race as data: every way to score, its rule, who holds it, and the public numbers
// behind it, from the viewer's PlayerView alone (nothing fogged leaks). The race panel's tokens, the
// token cards and the objective-cards sheet all read this, so a source is worded and owned the
// same way everywhere. Rules, names and icons come from data.ts; nothing here is a rule.
//
// No suggestions: this model has no routes, no "fastest", no ranked next points. It says what is
// held, by whom, and what each empire's public number is.
import type { Faction, Hex, ObjectiveFamily, PlayerId, PlayerView } from './types';
import { hexAt } from './hex';
import { missionText } from './missions/catalog';
import { cityOf, HELD_FROM, MISSION_ICON, missionsOn, viewOf } from './missions/model';
import {
  BUILDING_NAME, FACTION_GOAL, FACTION_INFO, GREAT_WORK_ICON, GREAT_WORK_NAME, GREAT_WORK_RULE, GREAT_WORK_VP,
  factionGoalRule, factionGoalTerms, factionGoalVp, decadenceRules, factionObjectiveText, isGreatWork, type DecadenceRules,
} from './data';
import { roman } from './brand/roman';
import { cappedGoalLabel } from './ui/goalText';
import { empireOfPlayer, livingPlayers, unmetTeam } from './empires';
import { upperFirst, verbFor } from './plural';
import { empireHolds, listEmpires } from './resources';

import { playerColor, playerInk } from './theme';
import { buildTracks, teamHold, type TeamHold } from './vp';
import { sakokuLine, sakokuStatus, type SakokuStatus } from './sakoku';
import { goalCities, GOAL_CITY_TITLE, goalCityKindOf, tombPublicLine, tombStatus, type TombStatus } from './goalCities';
import { shownAiLevel } from './aiLevel';
import { ageEffects, cardName, cardVp, type AgeEffect } from './ageCards';

/** How every score screen names an empire this seat has not met. */
export const UNMET_NAME = 'Unknown empire';

type SourceKind = 'work' | 'goal' | 'era' | 'capital' | 'mission';
/** From the viewer's side: mine (or my team's), a rival's, or nobody's yet. */
type Own = 'mine' | 'theirs' | 'open';

export interface Fact {
  id: PlayerId;
  /** A number to draw a bar from; null when it is not public. */
  value: number | null;
  label: string;
}

export interface Progress { value: number; target: number; label: string }

/** An Age's public card: who has scored the Age with it, and the viewer's own progress. */
export interface EraObjective {
  slot: number;
  family: ObjectiveFamily;
  text: string;
  target: number;
  kind?: string;
  /** The rule behind the text, as the engine serializes it. */
  objective?: { kind: string };
  /** The card's short name ("Tribute") and what it is worth. */
  name: string;
  vp: number;
  /** Empires that scored the era with this objective (public). */
  scorers: PlayerId[];
  /** The viewer's own progress (only for eras entered, plus the next one). */
  mine?: { current: number; target: number; ready?: boolean | null };
}

/** An era as a way to score: its World Age card, who has entered it, and the viewer's standing in it. */
interface EraInfo {
  era: number;
  /** The era's name from the core ("Consolidation"). */
  eraName: string;
  entered: PlayerId[];
  objectives: EraObjective[];
  /** The viewer has entered the era (can score it). */
  myEntered: boolean;
  /** Living empires that scored it, whichever card they used (a save may name a card no longer drawn). */
  scored: PlayerId[];
  /** The viewer has scored it: `scored` includes the viewer. */
  myScored: boolean;
}

export interface Source {
  id: string;
  kind: SourceKind;
  name: string;
  icon: string;
  vp: number;
  /** The rule, plainly: what it takes. */
  rule: string;
  /** Short terms: "Kept for good · once each". */
  terms: string;
  /** A live source can be lost (a held world wonder; a live faction goal): its token is outlined, not solid. */
  live: boolean;
  owners: PlayerId[];
  own: Own;
  /** Faction goals: the one empire that can earn it. */
  only?: PlayerId;
  faction?: Faction;
  /** Public facts behind it, per empire. */
  facts: Fact[];
  unit: string;
  /** Where the facts stop being public. */
  privacy?: string;
  /** Your own progress where only you can see it. */
  progress?: Progress;
  /** A held goal (Mongols's Yam Relay Station, India's Imperial Diwan): whoever holds the item scores it, so `owners` are the holders, not the faction. */
  held?: boolean;
  /** Held goals: who holds the item now, and where it stands when the viewer can place it (public facts only). */
  holdNote?: string;
  heldAt?: Hex;
  /** Faction goals: every condition the core checks, where the card's rule leaves out fine print. */
  detail?: string;
  /** Eras: the objectives and who has scored them. */
  era?: EraInfo;
}

export interface VpEmpire {
  id: PlayerId;
  team: number;
  name: string;
  faction: Faction;
  /** The actual AI level from the game setup; null for human seats. */
  aiLevel: string | null;
  /** The player colour, for fills and tints. */
  color: string;
  /** A shade of it that holds on parchment, for outlines, bands and bars. */
  ink: string;
  /** This seat. */
  isMe: boolean;
  /** A rival this seat has not met: screens show only its VP, never its name, crest, goal, Gold or AI level (`unmetTeam`). Its `name` is already "Unknown empire". */
  unmet: boolean;
  /** This seat or its team-mate. */
  isMine: boolean;
  /** Sakoku: this empire has closed the country (public), with its countdown. */
  sakoku?: SakokuStatus | null;
  /** Egypt's Royal Tomb work (public): under way or paused, with its count; null when none is counted. */
  tomb?: TombStatus | null;
  /** What a paid Age card costs this empire now (public): a Levy, a Treatise being paid. */
  effects?: AgeEffect[];
  /** Its current Gold, public to every player. */
  gold: number;
  /** Its original capital still stands in its team's hands (public); the last team that holds one wins. */
  capitalStands: boolean;
  /** Public Power and its lead over the average empire, used when decadence is active. */
  power: number;
  lead: number;
  /** The percent cut from yields when decadence is active. */
  decadence: number;
  /** The sources it holds, in token order (kept ones first, then live ones). */
  held: Source[];
  goal: Source;
}

/** `of`: for a faction goal, the empire it belongs to (a held goal sits in its holder's row but wears this crest). */
export interface Token { source: Source; owner: VpEmpire; of?: VpEmpire }

export interface VpRow {
  team: number;
  label: string;
  members: VpEmpire[];
  vp: number;
  target: number;
  rank: number;
  isMine: boolean;
  /** A rival team this seat has not met: its `label` is already "Unknown" and screens hide everything but its VP. */
  unmet: boolean;
  /** Everything the row's empires hold, member by member. */
  tokens: Token[];
  /** Goals not done yet: their crests close the row, dashed. */
  pendingGoals: Token[];
  /** Some member's original capital still stands in the team's hands: the team can still win by holding the last capital. */
  capitalStands: boolean;
  /** The countdown to this team winning, while it holds its target. */
  hold: TeamHold | null;
}

export interface VpModel {
  /** Public held points: the rival original capitals each empire holds now. */
  capitals: { owner: PlayerId; names: string[] }[];
  gold?: number;
  me: PlayerId;
  turn: number;
  rows: VpRow[];
  empires: VpEmpire[];
  works: Source[];
  capitalSources: Source[];
  /** Mission trees (Beta): every mission that scores now. A missions game has these in place of `eras` and `goals`. */
  missions: Source[];
  missionsOn: boolean;
  /** Every era after the first (VP v2), in order. */
  eras: Source[];
  goals: Source[];
  /** The viewer's era and optional decadence setting. */
  raceRules: { era: number; decadence: number; rules: DecadenceRules };
  /** Every way to score, in the order the arrow keys flip through it: works, capitals, eras, goals in race order. */
  all: Source[];
  /** Works and eras nobody holds. */
  open: Source[];
  /** Teams holding their VP target, soonest win first: the countdown every surface shows. */
  holds: VpRow[];
  byId: Map<string, Source>;
}

const goalId = (id: PlayerId) => `goal-${id}`;
const eraId = (era: number) => `era-${era}`;
/** An era's medallion: the advancement symbol. */
const ERA_ICON = 'milestone-six-techs';

/** An era shows in the race once some empire has entered or scored it; a future era nobody has reached is only on the objectives sheet. */
const eraInRace = (s: Source) => s.owners.length > 0 || (s.era?.entered.length ?? 0) > 0;

/**
 * Unmet rival teams with no VP say nothing apart: two or more that share a target fold into one line where the first
 * of them ranks (Rivals, the phone's score ledger). `keep` leaves a row out of any fold (one at War with you).
 */
export function unmetFolds(rows: VpRow[], keep: (row: VpRow) => boolean = () => false): (row: VpRow) => VpRow[] | null {
  const groups = new Map<number, VpRow[]>();
  for (const row of rows) {
    if (!row.unmet || row.vp !== 0 || row.isMine || keep(row)) continue;
    groups.set(row.target, [...(groups.get(row.target) ?? []), row]);
  }
  return (row) => { const group = groups.get(row.target); return group && group.length > 1 && group.includes(row) ? group : null; };
}

export function buildVpModel(view: PlayerView, { neutral = false }: { neutral?: boolean } = {}): VpModel {
  const me = view.me;
  const alive = livingPlayers(view);
  const isAlive = (id: PlayerId) => alive.some((p) => p.id === id);
  const team = new Set(neutral ? [] : view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const own = (owners: PlayerId[]): Own => (owners.some((o) => team.has(o)) ? 'mine' : owners.length ? 'theirs' : 'open');
  // An empire this seat has not met is named only as unknown, everywhere the model names it.
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team ?? -1;
  const hidden = (id: PlayerId) => unmetTeam(view, teamOf(id));

  const mePublic = view.players.find((p) => p.id === me);
  const workOwners = alive.map((p) => ({ player: p, works: p.vp_sources.flatMap(([src]) => src.kind === 'GreatWork' ? [src.of] : []).sort((a, b) => a - b) }));
  const owners = alive.filter((p) => p.vp_sources.some(([src]) => src.kind === 'GreatWork')).map((p) => p.id);
  // A world wonder under construction is public to the builder's team and to empires that have met it.
  const workFacts: Fact[] = alive.map((p) => {
    const w = view.great_works?.find((g) => g.player === p.id);
    const primaryOf = workOwners.find((entry) => entry.player.id === p.id)?.works[0];
    const heldSite = view.tiles.find((t) => t.landmark && t.landmark.of === primaryOf && t.owner === p.id);
    if (heldSite?.landmark) return { id: p.id, value: 1, label: BUILDING_NAME[heldSite.landmark.building] };
    const heldWork = view.great_works?.find((g) => g.player === primaryOf);
    if (heldWork?.completed) return { id: p.id, value: 1, label: BUILDING_NAME[heldWork.completed] };
    if (w?.completed && owners.includes(p.id)) return { id: p.id, value: 1, label: BUILDING_NAME[w.completed] };
    if (w?.building && (team.has(p.id) || view.diplomacy.met?.includes(p.team))) return { id: p.id, value: 1, label: BUILDING_NAME[w.building] };
    return { id: p.id, value: 0, label: '' };
  });
  const baseWork: Source = {
    id: 'GreatWork', kind: 'work', name: GREAT_WORK_NAME, icon: GREAT_WORK_ICON, vp: GREAT_WORK_VP,
    rule: GREAT_WORK_RULE, terms: 'Held · builder only (capture denies)',
    live: true, held: true, owners, own: own(owners), facts: workFacts, unit: 'Production',
  };
  // Extra works (kept for defensive compatibility if multiple GreatWork sources appear).
  const extraWorks: Source[] = workOwners.flatMap(({ player, works }) => works.slice(1).map((of): Source => {
    const building = view.great_works?.find((w) => w.player === of)?.completed
      ?? view.tiles.find((t) => t.landmark?.of === of && isGreatWork(t.landmark.building))?.landmark?.building;
    const owners = [player.id];
    return { id: `GreatWork-${of}`, kind: 'work', name: building ? BUILDING_NAME[building] : 'Captured world wonder',
      icon: GREAT_WORK_ICON, vp: GREAT_WORK_VP, rule: GREAT_WORK_RULE,
      terms: 'Held · builder only (capture denies)', live: true, held: true, owners, own: own(owners),
      facts: [{ id: player.id, value: 1, label: building ? BUILDING_NAME[building] : 'World wonder' }], unit: 'Production' };
  }));
  // In a missions game a world wonder is a mission's work and scores nothing by itself.
  const missionsGame = missionsOn(view);
  const works = missionsGame ? [] : [baseWork, ...extraWorks];
  const capitalSources: Source[] = alive.flatMap((p) => (p.capitals_taken ?? []).map(([id, name]) => ({
    id: `capital-${p.id}-${id}`, kind: 'capital' as const, name, icon: 'city', vp: 1,
    rule: `${hidden(p.id) ? `${UNMET_NAME} holds` : empireHolds([empireOfPlayer(view, p.id)])} the original capital ${name}: 1 VP while holding it`,
    terms: 'Held · follows the city', live: true, held: true,
    owners: [p.id], own: own([p.id]), facts: [{ id: p.id, value: 1, label: name }], unit: '',
  })));

  // VP v2 eras: the public objectives drawn at game start. An era is a way to score for every empire that enters it.
  const myEra = mePublic?.era ?? 1;
  const progress = view.objective_progress ?? [];
  const eras: Source[] = (missionsGame ? [] : view.eras ?? []).map((ev) => {
    const scored = ev.scored_by.filter((x) => isAlive(x.player));
    const owners = [...new Set(scored.map((x) => x.player))];
    const objectives: EraObjective[] = ev.objectives.map((o) => {
      const pr = progress.find((x) => x.era === ev.era && x.slot === o.slot);
      return { slot: o.slot, family: o.family, kind: o.objective.kind, name: o.name || cardName(o.text), vp: o.vp ?? cardVp(ev.era), text: factionObjectiveText(o.text, neutral ? undefined : mePublic?.faction), target: o.target, scorers: scored.filter((x) => x.slot === o.slot).map((x) => x.player), objective: o.objective, mine: !neutral && pr ? { current: pr.current, target: pr.target, ready: pr.ready } : undefined };
    });
    const info: EraInfo = {
      era: ev.era, eraName: ev.name, entered: ev.entered_by.filter(isAlive), objectives,
      myEntered: !neutral, scored: owners, myScored: !neutral && owners.includes(me),
    };
    const worth = objectives[0]?.vp ?? cardVp(ev.era);
    return {
      id: eraId(ev.era), kind: 'era', name: `Age ${roman(ev.era)}: ${ev.name}`, icon: ERA_ICON, vp: worth, rule: `Pay this Age’s card whenever you like; ${worth} VP, kept for good`,
      terms: 'Kept for good · once per Age · the price rises with each new Age', live: false, owners, own: own(owners),
      facts: alive.map((p) => ({ id: p.id, value: owners.includes(p.id) ? 2 : ev.entered_by.includes(p.id) ? 1 : 0, label: owners.includes(p.id) ? 'Scored' : 'Open' })),
      unit: '', era: info,
    };
  });

  const isMe = (id: PlayerId) => !neutral && id === me;
  const nameOfId = (id: PlayerId) => (isMe(id) ? 'You' : hidden(id) ? UNMET_NAME : empireOfPlayer(view, id));
  // A held goal whose faction has fallen still scores for its holder: its card stays, in the holder's row.
  const fallen = view.players.filter((p) => !p.alive && FACTION_GOAL[p.faction].held
    && alive.some((h) => h.vp_sources.some(([src]) => src.kind === 'FactionGoal' && src.of === p.id)));
  const goals: Source[] = [...alive, ...fallen].map((p) => {
    const g = FACTION_GOAL[p.faction];
    const held = !!g.held;
    // A held goal scores for whoever holds the item: the empires whose public VP sources name this goal.
    const owners = held
      ? alive.filter((h) => h.vp_sources.some(([src]) => src.kind === 'FactionGoal' && src.of === p.id)).map((h) => h.id)
      : p.faction_goal_done ? [p.id] : [];
    const s: Source = {
      id: goalId(p.id), kind: 'goal', name: g.name, icon: g.icon, vp: factionGoalVp(p.faction),
      rule: factionGoalRule(p.faction), detail: g.detail(),
      terms: p.faction === 'Rome' ? 'Only Rome can found it' : p.faction === 'Egypt' ? 'Only Egypt can build it'
        : `${FACTION_INFO[p.faction].name} only · ${held ? 'Held goal' : factionGoalTerms(p.faction)}`,
      live: g.live || held, owners, own: own(owners), only: p.id, faction: p.faction, facts: [], unit: '', held: held || undefined,
    };
    if (held) {
      const where = heldPlace(view, p.id, p.faction);
      s.holdNote = heldHoldNote(view, p.faction, owners, where, nameOfId);
      if (where) s.heldAt = where.pos;
    }
    const closed = sakokuStatus(p);
    if (isMe(p.id)) s.progress = ownGoalProgress(view);
    else if (p.goal_rule === 'Tomb' && !owners.length) {
      // The work is public: whether it is on and its count are everyone's facts (core `PlayerPublic.tomb_work`, `tomb_turns`).
      const st = tombStatus(p);
      s.facts = [{ id: p.id, value: st?.turns ?? 0, label: st ? tombPublicLine(st) : 'No work on the Royal Tomb yet' }];
    } else if (p.goal_rule === 'Sakoku') {
      // The vow is public: the closed state, the countdown and whether the VP holds are everyone's facts.
      s.facts = [{ id: p.id, value: closed?.turns ?? 0, label: closed ? sakokuLine(closed) : 'Country open' }];
      s.privacy = 'Lost if it reopens the country';
    } else if (!held && !p.faction_goal_done) {
      if (g.publicCount) s.facts = [{ id: p.id, value: p.cities, label: `${p.cities} of ${g.publicCount.target} ${g.publicCount.unit} (public count)` }];
      s.privacy = g.live ? 'Whether it holds is private; it is lost the turn it stops holding' : 'Progress is private until it is done';
    }
    return s;
  });

  const missions: Source[] = !missionsGame ? [] : alive.flatMap((p) => p.vp_sources.flatMap(([src, vp]): Source[] => {
    if (src.kind !== 'Mission') return [];
    // An empire not met keeps its people hidden, so its missions have no name either.
    const text = hidden(p.id) ? null : missionText(p.faction, src.chapter, src.route);
    const city = hidden(p.id) ? null : cityOf(view, viewOf(view, p.id, src));
    const held = src.chapter >= HELD_FROM;
    return [{ id: `mission-${p.id}-${src.chapter}-${src.route}`, kind: 'mission', name: text?.name ?? 'A mission', icon: MISSION_ICON, vp,
      rule: text ? `${text.name}${city ? `, in ${city}` : ''}` : 'A mission of its own tree', terms: held ? 'Held · lost with its city' : 'Kept for good',
      live: held, held: held || undefined, owners: [p.id], own: own([p.id]), facts: [{ id: p.id, value: 1, label: city ?? '' }], unit: '' }];
  }));

  const byId = new Map<string, Source>([...works, ...capitalSources, ...missions, ...eras, ...goals].map((s) => [s.id, s]));
  const nameOf = nameOfId;
  const empires: VpEmpire[] = alive.map((p) => {
    const goal = byId.get(goalId(p.id))!;
    // A held goal sits with its holder, not its faction: any goal the empire's colours score for counts as its own token.
    const scoring = missionsGame ? missions : goals;
    const kept = [...works, ...capitalSources, ...eras, ...scoring].filter((s) => s.owners.includes(p.id) && !s.live);
    const live = [...works, ...capitalSources, ...scoring].filter((s) => s.owners.includes(p.id) && s.live);
    return {
      id: p.id, team: p.team, name: nameOf(p.id), faction: p.faction, aiLevel: shownAiLevel(p, [...alive, ...fallen]), color: playerColor(p.id), ink: playerInk(p.id),
      isMe: isMe(p.id), unmet: hidden(p.id), isMine: team.has(p.id), power: p.power ?? 0, lead: p.lead_percent ?? 0, decadence: p.decadence_percent ?? 0, gold: p.gold ?? 0, capitalStands: p.capital_stands ?? true, sakoku: sakokuStatus(p), tomb: p.goal_rule === 'Tomb' ? tombStatus(p) : null, effects: hidden(p.id) ? [] : ageEffects(p, nameOf(p.id), isMe(p.id)), held: [...kept, ...live], goal,
    };
  });

  const fallenEmpire = (id: PlayerId | undefined): VpEmpire | undefined => {
    const p = fallen.find((x) => x.id === id);
    if (!p) return undefined;
    const goal = byId.get(goalId(p.id))!;
    return { id: p.id, team: p.team, name: nameOf(p.id), faction: p.faction, aiLevel: shownAiLevel(p, [...alive, ...fallen]), color: playerColor(p.id), ink: playerInk(p.id), isMe: isMe(p.id), unmet: hidden(p.id), isMine: team.has(p.id), power: 0, lead: 0, decadence: 0, gold: 0, capitalStands: p.capital_stands ?? true, held: [], goal };
  };

  // When `buildTracks(..., { aliveOnly: true })` retains an eliminated `isMine` row (e.g. Seat 0 fallen
  // in AI-vs-AI God view, or an eliminated human still watching), construct a minimal `VpEmpire` so
  // `row.members` is never empty and downstream components (`LeaderRibbon`, `RivalsTable`, `ScoreLedger`) never crash.
  const fallenRowMember = (id: PlayerId): VpEmpire | undefined => {
    const existing = fallenEmpire(id);
    if (existing) return existing;
    const p = view.players.find((x) => x.id === id);
    if (!p) return undefined;
    const g = FACTION_GOAL[p.faction];
    const goal: Source = {
      id: goalId(p.id), kind: 'goal', name: g.name, icon: g.icon, vp: factionGoalVp(p.faction),
      rule: factionGoalRule(p.faction), detail: g.detail(), terms: '', live: false, owners: [], own: 'theirs',
      only: p.id, faction: p.faction, facts: [], unit: '',
    };
    return {
      id: p.id, team: p.team, name: nameOf(p.id), faction: p.faction,
      aiLevel: shownAiLevel(p, view.players), color: playerColor(p.id), ink: playerInk(p.id),
      isMe: isMe(p.id), unmet: hidden(p.id), isMine: team.has(p.id),
      power: 0, lead: 0, decadence: 0, gold: 0, capitalStands: p.capital_stands ?? false, held: [], goal,
    };
  };

  const rows: VpRow[] = buildTracks(view, { aliveOnly: true, neutral })
    .map((t) => {
      const liveMembers = t.members.map((m) => empires.find((e) => e.id === m.id)).filter((e): e is VpEmpire => !!e);
      const members = liveMembers.length
        ? liveMembers
        : t.members.map((m) => fallenRowMember(m.id)).filter((e): e is VpEmpire => !!e);
      return {
        team: t.team, label: t.isMine ? (t.members.length > 1 ? 'Your team' : 'You') : unmetTeam(view, t.team) ? 'Unknown' : t.label, members, unmet: unmetTeam(view, t.team), vp: t.vp, target: t.target, rank: t.rank, isMine: t.isMine,
        tokens: members.flatMap((e) => e.held.map((source): Token => ({ source, owner: e, of: source.kind === 'goal' ? empires.find((x) => x.id === source.only) ?? fallenEmpire(source.only) : undefined }))),
        pendingGoals: missionsGame ? [] : members.filter((e) => e.goal.own === 'open').map((e) => ({ source: e.goal, owner: e })),
        capitalStands: members.some((e) => e.capitalStands),
        hold: (() => { const st = view.standings.find((x) => x.team === t.team); return st ? teamHold(st) : null; })(),
      };
    })
    .filter((r) => r.members.length > 0);

  const ordered = missionsGame ? missions : rows.flatMap((r) => r.members.map((e) => e.goal));
  const raceEras = eras.filter(eraInRace);
  const all = [...works, ...capitalSources, ...raceEras, ...ordered];
  const open = [...works, ...raceEras].filter((s) => s.own === 'open');
  return { me, turn: view.turn, rows, empires, works, eras, capitalSources, missions, missionsOn: missionsGame,
    capitals: view.players.map((p) => ({ owner: p.id, names: (p.capitals_taken ?? []).map(([, name]) => name) })),
    gold: view.economy.gold, raceRules: { era: myEra, decadence: mePublic?.decadence_percent ?? 0, rules: decadenceRules(view.rule_experiments) },
    goals: missionsGame ? [] : goals, all, open, byId,
    holds: rows.filter((r) => r.hold).sort((a, b) => a.hold!.left - b.hold!.left || Number(b.isMine) - Number(a.isMine)) };
}

/** Only you can see your own goal's progress: the core's `faction_goal`, for every faction. Nothing here derives it. */
function ownGoalProgress(view: PlayerView): Progress | undefined {
  const g = view.faction_goal;
  return g ? { value: g.value, target: g.target, label: cappedGoalLabel(g.label) } : undefined;
}

/** Where a held goal's item stands, when the viewer can place it: the Station's city while it is on the viewer's map, or its own tile on unclaimed land the viewer has explored (`seen` says whether it is in sight now). Public facts only. */
export function heldPlace(view: PlayerView, of: PlayerId, faction: Faction): { pos: Hex; seen: boolean; city?: string } | undefined {
  if (faction === 'Mongols') {
    const hall = view.courier_halls?.find((h) => h.of === of);
    const city = hall && view.cities.find((c) => c.id === hall.city);
    if (city) return { pos: city.pos, seen: city.visible, city: city.name };
    // No city holds it, but its tile still stands and nobody owns it.
    const i = hall ? -1 : view.tiles.findIndex((t) => t.explored && t.owner == null && t.landmark?.building === 'YamRelayStation' && t.landmark.of === of);
    return i < 0 ? undefined : { pos: hexAt(i, view.width), seen: !!view.tiles[i]?.visible };
  }
  if (faction === 'India') {
    const diwan = view.imperial_diwans?.find((d) => d.of === of);
    const city = diwan && view.cities.find((c) => c.id === diwan.city);
    return city ? { pos: city.pos, seen: city.visible, city: city.name } : undefined;
  }
  const kind = goalCityKindOf(faction);
  if (kind) {
    // Rome's Colonia and Egypt's tomb are public with their tile and name, through fog and on unexplored land.
    const g = goalCities(view).find((x) => x.kind === kind && x.of === of);
    const city = g && view.cities.find((c) => c.id === g.city);
    return g ? { pos: g.at, seen: !!city?.visible, city: g.name } : undefined;
  }
  return undefined;
}

/** Who holds a held goal's item and, when the viewer can place it, where: public facts only (the holders come from every empire's public VP sources). */
function heldHoldNote(view: PlayerView, faction: Faction, holders: PlayerId[], at: ReturnType<typeof heldPlace>, name: (id: PlayerId) => string): string {
  const list = listEmpires(holders.map(name)), names = upperFirst(list);
  const verb = holders.length > 1 || holders.includes(view.me) ? 'hold' : verbFor(list, 'hold');
  if (faction === 'Mongols') {
    if (!holders.length) return at ? 'The Yam Relay Station stands on unclaimed land' : 'Nobody holds the Yam Relay Station';
    return `${names} ${verb} the Yam Relay Station${at?.city ? ` in ${at.city}` : ''}${at ? (at.seen ? ' · in view' : ' · last seen') : ''}`;
  }
  if (faction === 'India') {
    if (!holders.length) return 'Nobody holds the Imperial Diwan yet';
    return `${names} ${verb} the Imperial Diwan${at?.city ? ` in ${at.city}` : ''}`;
  }
  const kind = goalCityKindOf(faction);
  if (kind) {
    const title = GOAL_CITY_TITLE[kind];
    if (!holders.length) return `No ${title} stands.`;
    return `${names} ${verb} the ${title}${at?.city ? ` in ${at.city}` : ''}.`;
  }
  return holders.length ? `${names} ${verb} it` : 'Nobody holds it now';
}
