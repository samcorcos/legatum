// The victory race as data: every way to score, its rule, who holds it, and the public numbers
// behind it, from the viewer's PlayerView alone (nothing fogged leaks). The race panel's tokens, the
// token cards and the score ledger all read this, so a source is worded and owned the
// same way everywhere. Rules, names and icons come from data.ts; nothing here is a rule.
//
// No suggestions: this model has no routes, no "fastest", no ranked next points. It says what is
// held, by whom, and what each empire's public number is.
import type { Faction, PlayerId, PlayerView } from './types';
import { missionText } from './missions/catalog';
import { cityOf, HELD_FROM, MISSION_ICON, viewOf } from './missions/model';
import { decadenceRules, type DecadenceRules } from './data';
import { empireOfPlayer, livingPlayers, unmetTeam } from './empires';
import { empireHolds } from './resources';
import { playerColor, playerInk } from './theme';
import { buildTracks, teamHold, type TeamHold } from './vp';
import { tombStatus, type TombStatus } from './goalCities';
import { shownAiLevel } from './aiLevel';

/** How every score screen names an empire this seat has not met. */
export const UNMET_NAME = 'Unknown empire';

type SourceKind = 'capital' | 'mission';
/** From the viewer's side: mine (or my team's), a rival's, or nobody's yet. */
type Own = 'mine' | 'theirs' | 'open';

export interface Fact {
  id: PlayerId;
  /** A number to draw a bar from; null when it is not public. */
  value: number | null;
  label: string;
}

export interface Source {
  id: string;
  kind: SourceKind;
  name: string;
  icon: string;
  vp: number;
  /** The rule, plainly: what it takes. */
  rule: string;
  /** Short terms: "Kept for good". */
  terms: string;
  /** A live source can be lost (a rival capital, a late mission): its token is outlined, not solid. */
  live: boolean;
  owners: PlayerId[];
  own: Own;
  /** Public facts behind it, per empire. */
  facts: Fact[];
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
  /** A rival this seat has not met: screens show only its VP, never its name, crest, Gold or AI level (`unmetTeam`). Its `name` is already "Unknown empire". */
  unmet: boolean;
  /** This seat or its team-mate. */
  isMine: boolean;
  /** Egypt's Royal Tomb work (public): under way or paused, with its count; null when none is counted. */
  tomb?: TombStatus | null;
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
}

export interface Token { source: Source; owner: VpEmpire }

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
  /** Some member's original capital still stands in the team's hands: the team can still win by holding the last capital. */
  capitalStands: boolean;
  /** It has fought a rival. Until then it cannot win. */
  fought: boolean;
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
  capitalSources: Source[];
  /** Every mission that scores now. */
  missions: Source[];
  /** The viewer's era and optional decadence setting. */
  raceRules: { era: number; decadence: number; rules: DecadenceRules };
  /** Teams holding their VP target, soonest win first: the countdown every surface shows. */
  holds: VpRow[];
}

/**
 * Unmet rival teams with no VP say nothing apart: two or more that share a target and whether they have fought fold into one line where the first
 * of them ranks (Rivals). `keep` leaves a row out of any fold (one at War with you).
 */
export function unmetFolds(rows: VpRow[], keep: (row: VpRow) => boolean = () => false): (row: VpRow) => VpRow[] | null {
  const groups = new Map<string, VpRow[]>();
  const key = (row: VpRow) => `${row.target}:${row.fought}`;
  for (const row of rows) {
    if (!row.unmet || row.vp !== 0 || row.isMine || keep(row)) continue;
    groups.set(key(row), [...(groups.get(key(row)) ?? []), row]);
  }
  return (row) => { const group = groups.get(key(row)); return group && group.length > 1 && group.includes(row) ? group : null; };
}

export function buildVpModel(view: PlayerView, { neutral = false }: { neutral?: boolean } = {}): VpModel {
  const me = view.me;
  const alive = livingPlayers(view);
  const team = new Set(neutral ? [] : view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const own = (owners: PlayerId[]): Own => (owners.some((o) => team.has(o)) ? 'mine' : owners.length ? 'theirs' : 'open');
  // An empire this seat has not met is named only as unknown, everywhere the model names it.
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team ?? -1;
  const hidden = (id: PlayerId) => unmetTeam(view, teamOf(id));

  const mePublic = view.players.find((p) => p.id === me);
  const capitalSources: Source[] = alive.flatMap((p) => (p.capitals_taken ?? []).map(([id, name]) => ({
    id: `capital-${p.id}-${id}`, kind: 'capital' as const, name, icon: 'city', vp: 1,
    rule: `${hidden(p.id) ? `${UNMET_NAME} holds` : empireHolds([empireOfPlayer(view, p.id)])} the original capital ${name}: 1 VP while holding it`,
    terms: 'Held · follows the city', live: true,
    owners: [p.id], own: own([p.id]), facts: [{ id: p.id, value: 1, label: name }],
  })));

  const isMe = (id: PlayerId) => !neutral && id === me;
  const nameOfId = (id: PlayerId) => (isMe(id) ? 'You' : hidden(id) ? UNMET_NAME : empireOfPlayer(view, id));
  const missions: Source[] = alive.flatMap((p) => p.vp_sources.flatMap(([src, vp]): Source[] => {
    if (src.kind !== 'Mission') return [];
    // An empire not met keeps its people hidden, so its missions have no name either.
    const text = hidden(p.id) ? null : missionText(p.faction, src.chapter, src.route);
    const city = hidden(p.id) ? null : cityOf(view, viewOf(view, p.id, src));
    const held = src.chapter >= HELD_FROM;
    return [{ id: `mission-${p.id}-${src.chapter}-${src.route}`, kind: 'mission', name: text?.name ?? 'A mission', icon: MISSION_ICON, vp,
      rule: text ? `${text.name}${city ? `, in ${city}` : ''}` : 'A mission of its own tree', terms: held ? 'Held · lost with its city' : 'Kept for good',
      live: held, owners: [p.id], own: own([p.id]), facts: [{ id: p.id, value: 1, label: city ?? '' }] }];
  }));

  const empires: VpEmpire[] = alive.map((p) => {
    const mine = [...capitalSources, ...missions].filter((s) => s.owners.includes(p.id));
    return {
      id: p.id, team: p.team, name: nameOfId(p.id), faction: p.faction, aiLevel: shownAiLevel(p, alive), color: playerColor(p.id), ink: playerInk(p.id),
      isMe: isMe(p.id), unmet: hidden(p.id), isMine: team.has(p.id), power: p.power ?? 0, lead: p.lead_percent ?? 0, decadence: p.decadence_percent ?? 0, gold: p.gold ?? 0, capitalStands: p.capital_stands ?? true, tomb: p.faction === 'Egypt' ? tombStatus(p) : null, held: [...mine.filter((s) => !s.live), ...mine.filter((s) => s.live)],
    };
  });

  // When `buildTracks(..., { aliveOnly: true })` retains an eliminated `isMine` row (e.g. Seat 0 fallen
  // in AI-vs-AI God view, or an eliminated human still watching), construct a minimal `VpEmpire` so
  // `row.members` is never empty and downstream components (`LeaderRibbon`, `RivalsTable`, `ScoreLedger`) never crash.
  const fallenRowMember = (id: PlayerId): VpEmpire | undefined => {
    const p = view.players.find((x) => x.id === id);
    if (!p) return undefined;
    return {
      id: p.id, team: p.team, name: nameOfId(p.id), faction: p.faction,
      aiLevel: shownAiLevel(p, view.players), color: playerColor(p.id), ink: playerInk(p.id),
      isMe: isMe(p.id), unmet: hidden(p.id), isMine: team.has(p.id),
      power: 0, lead: 0, decadence: 0, gold: 0, capitalStands: p.capital_stands ?? false, held: [],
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
        tokens: members.flatMap((e) => e.held.map((source): Token => ({ source, owner: e }))),
        capitalStands: members.some((e) => e.capitalStands),
        fought: t.fought,
        hold: (() => { const st = view.standings.find((x) => x.team === t.team); return st ? teamHold(st) : null; })(),
      };
    })
    .filter((r) => r.members.length > 0);

  return { me, turn: view.turn, rows, empires, capitalSources, missions,
    capitals: view.players.map((p) => ({ owner: p.id, names: (p.capitals_taken ?? []).map(([, name]) => name) })),
    gold: view.economy.gold, raceRules: { era: mePublic?.era ?? 1, decadence: mePublic?.decadence_percent ?? 0, rules: decadenceRules(view.rule_experiments) },
    holds: rows.filter((r) => r.hold).sort((a, b) => a.hold!.left - b.hold!.left || Number(b.isMine) - Number(a.isMine)) };
}
