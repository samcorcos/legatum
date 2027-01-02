// Empire identity for diplomacy: who an empire is (faction, seat, map color) and where the
// viewer knows it to be. Everything here reads only the viewer's PlayerView, so nothing fogged leaks:
// cities are the visible and remembered ones, units only those in sight this turn.
import { factionName, isGreatWork, itemName } from './data';
import { distance, hexToPixel } from './hex';
import type { Faction, Hex, Order, PlayerPublic, PlayerView, TeamId } from './types';

export function empireMembers(view: PlayerView, team: TeamId): PlayerPublic[] {
  return view.players.filter((p) => p.team === team);
}

/** Empires still in the game. Eliminated ones belong only to history (reports, event log, final standings). */
export function livingPlayers(view: Pick<PlayerView, 'players'>): PlayerPublic[] {
  return view.players.filter((p) => p.alive);
}

/** Whether any member of the team is still in the game. */
export function isTeamAlive(view: Pick<PlayerView, 'players'>, team: TeamId): boolean {
  return view.players.some((p) => p.team === team && p.alive);
}

type Named = Pick<PlayerPublic, 'id' | 'name' | 'faction' | 'team' | 'unmet'>;

/** A view for naming empires. Without the reader's team and contacts, everyone in it counts as met. */
type NamingView = Pick<PlayerView, 'players'> & Partial<Pick<PlayerView, 'team' | 'diplomacy' | 'finished'>>;

/**
 * The players whose people this reader may know: the only ones a name is told apart from. "India · AI 3" beside one India
 * you have met would say that a second plays (#4553). Someone who only watches (`capitalMark.ts::unseated`) and a finished
 * game know everyone.
 */
export function knownPlayers(view: NamingView): PlayerPublic[] {
  const { team, diplomacy } = view;
  if (team === undefined || !diplomacy?.met || view.finished || !view.players.some((p) => p.team === team)) return view.players;
  return view.players.filter((p) => !unmetTeam({ team, diplomacy }, p.team));
}

/** The seat name that tells an empire from another team's of the same people ("AI 2"), or null when nobody else in `everyone` plays
 * it, or `p` isn't in it. */
function twinSeat(p: Named, everyone: Named[]): string | null {
  const twin = everyone.some((o) => o.id === p.id) && everyone.some((o) => o.id !== p.id && o.team !== p.team && o.faction === p.faction);
  return twin && p.name !== factionName(p.faction) ? p.name : null;
}

const twinSuffix = (p: Named, everyone: Named[]): string => {
  const seat = twinSeat(p, everyone);
  return seat ? ` · ${seat}` : '';
};

/**
 * The one way an empire is named in text: its faction ("Switzerland"), plus " · name" only when
 * another team in `everyone` plays the same faction. Pass `knownPlayers(view)`, never `view.players`.
 * A two-empire team: "India & Byzantium".
 */
export function empireNameOf(members: Named[], everyone: Named[] = members): string {
  return members.map((p) => (p.unmet ? UNKNOWN_EMPIRE : `${factionName(p.faction)}${twinSuffix(p, everyone)}`)).join(' & ');
}

export function empireTitle(view: PlayerView, team: TeamId): string {
  return empireNameOf(empireMembers(view, team), knownPlayers(view)) || `Team ${team}`;
}

/**
 * A rival team this seat has not met: every screen hides who it is and shows only its VP (the race stays public).
 * A War, Alliance, or active Peace truce names the empire even before map contact. A War you have only queued names nobody: it
 * can still be cancelled (`Relation.queued`, #4553). A save from before first contact has no record and treats every empire as met.
 */
export function unmetTeam(view: Pick<PlayerView, 'team' | 'diplomacy'>, team: TeamId): boolean {
  if (team === view.team) return false;
  const met = view.diplomacy?.met;
  if (!met || met.includes(team)) return false;
  return !view.diplomacy.relations.some(
    (r) =>
      !r.queued &&
      (r.state === 'War' || r.state === 'Alliance' || r.guarantee_until > 0) &&
      (r.a === team || r.b === team) &&
      (r.a === view.team || r.b === view.team),
  );
}

/** How a sentence names an empire this seat has not met, as in Civ: no people, crest or portrait. */
export const UNKNOWN_EMPIRE = 'an unknown empire';

/** `unmetTeam` for one player. */
export function unmetPlayer(view: Pick<PlayerView, 'team' | 'diplomacy' | 'players'>, id: number): boolean {
  const p = view.players.find((x) => x.id === id);
  return !!p && unmetTeam(view, p.team);
}

/** True while the seat has met no empire of this people, though one plays (or may play: an online guest is not told). */
export function unmetFaction(view: Pick<PlayerView, 'team' | 'diplomacy' | 'players'>, faction: Faction): boolean {
  const theirs = view.players.filter((p) => !p.unmet && p.faction === faction);
  // An online guest is not told which peoples the empires it has not met play.
  if (!theirs.length) return view.players.some((p) => p.unmet);
  return theirs.length > 0 && theirs.every((p) => unmetTeam(view, p.team));
}

/** The players whose people and colours the map hides: not met yet, while the game goes on. */
export function unmetSeats(view: Pick<PlayerView, 'team' | 'diplomacy' | 'players' | 'finished'>): ReadonlySet<number> {
  return new Set(view.finished ? [] : view.players.filter((p) => unmetTeam(view, p.team)).map((p) => p.id));
}

/** Teams you have queued a valid War declaration on this turn. The order is no contact: use it to mark the War, never to name the empire (#4553). */
export function declaredWarTeams(orders?: readonly Order[], errors?: readonly { index: number }[]): TeamId[] {
  if (!orders?.length || errors?.some((e) => e.index < 0)) return [];
  const out: TeamId[] = [];
  for (let i = 0; i < orders.length; i++) {
    const o = orders[i];
    if (o.type === 'DeclareWar' && !errors?.some((e) => e.index === i) && !out.includes(o.against)) out.push(o.against);
  }
  return out;
}

/**
 * `view` with queued War declarations counted as contact, for the unique landmarks alone: they show once you queue War on their
 * empire (user, 2026-12-27, `28-landmarks-of-unmet-empires-stay-hidden.md`). Pass it to `hideUnmetLandmarks` (as `known`) and
 * `knownBounds`. Names, colours, people and figures read the plain view: a War you can still cancel reveals none of them (#4553).
 */
export function withDeclaredWars<V extends Pick<PlayerView, 'team' | 'diplomacy'>>(view: V, orders?: readonly Order[], errors?: readonly { index: number }[]): V {
  const met = view.diplomacy?.met;
  if (!met) return view;
  const added = declaredWarTeams(orders, errors).filter((t) => !met.includes(t));
  if (!added.length) return view;
  return { ...view, diplomacy: { ...view.diplomacy!, met: [...met, ...added] } };
}

/**
 * `view` without the marks that only one people can have and that you have not met: the Walls of Constantinople (drawn as
 * ordinary Walls), the Yam Relay Station (its building site too), the Colonia Victrix, the Royal Tomb and the missions of
 * its tree, whose names and colours are its own. The map, the tile card and a city's mission lines read this, so
 * none of them names an empire before contact (#2805). A mark your team holds stays. `known` is the view that counts
 * queued War declarations as contact (`withDeclaredWars`). The same view gives the same answer, and itself when it hides
 * nothing: the turn's playback on the 3D map compares views. The view that watches the whole map counts everyone as met.
 */
export function hideUnmetLandmarks(view: PlayerView, known: PlayerView = view): PlayerView {
  if (known !== view) return withoutLandmarks(view, known);
  let out = shownViews.get(view);
  if (!out) shownViews.set(view, out = withoutLandmarks(view, view));
  return out;
}
const shownViews = new WeakMap<PlayerView, PlayerView>();
function withoutLandmarks(view: PlayerView, known: PlayerView): PlayerView {
  const unmet = unmetSeats(known);
  if (!unmet.size) return view;
  const mine = (id: number | null) => view.players.some((p) => p.id === id && p.team === view.team);
  const hides = (of: number, holder: number | null) => unmet.has(of) && !mine(holder);
  const keep = <T extends { of: number; holder: number }>(list?: T[]) => list?.filter((g) => !hides(g.of, g.holder));
  const site = (c: PlayerView['cities'][number]) => !!c.construction && !isGreatWork(c.construction.building);
  const marked = (c: PlayerView['cities'][number]) => unmet.has(c.owner) && !!(c.constantinople_walls || c.constantinople_walls_stage || site(c));
  const station = (t: PlayerView['tiles'][number]) => !!t.landmark && !isGreatWork(t.landmark.building) && hides(t.landmark.of, t.owner);
  const goals = [view.courier_halls, view.colonias, view.royal_tombs, view.tomb_sites];
  if (!view.cities.some(marked) && !view.tiles.some(station) && !goals.some((list) => list?.some((g) => hides(g.of, g.holder))) && !view.missions?.some((m) => unmet.has(m.player))) return view;
  return {
    ...view,
    missions: view.missions?.filter((m) => !unmet.has(m.player)),
    cities: view.cities.some(marked) ? view.cities.map((c) => (marked(c) ? {
      ...c, constantinople_walls: false, constantinople_walls_stage: 0, walls_building: c.walls_building || !!c.constantinople_walls_stage,
      construction: site(c) ? null : c.construction,
    } : c)) : view.cities,
    // The same array when nothing is hidden: the terrain cache and the minimap compare it.
    tiles: view.tiles.some(station) ? view.tiles.map((t) => (station(t) ? { ...t, landmark: null } : t)) : view.tiles,
    courier_halls: keep(view.courier_halls), colonias: keep(view.colonias), royal_tombs: keep(view.royal_tombs), tomb_sites: keep(view.tomb_sites),
  };
}

/** A player's people, or undefined when this seat has not met it: for names only one people uses ("Legionary" gives Rome away). */
export function factionIfMet(view: Pick<PlayerView, 'team' | 'diplomacy' | 'players'>, id: number): Faction | undefined {
  return unmetPlayer(view, id) ? undefined : view.players.find((p) => p.id === id)?.faction;
}

/** `empireOfPlayer` in a sentence, or "an unknown empire" when this seat has not met it. */
export function empireIfMet(view: Pick<PlayerView, 'team' | 'diplomacy' | 'players'>, id: number): string {
  return unmetPlayer(view, id) ? UNKNOWN_EMPIRE : empireOfPlayer(view, id);
}

/** An empire's title ("India & Byzantium"), or "Unknown empire" when this seat has not met it. */
export function titleIfMet(view: PlayerView, team: TeamId): string {
  return unmetTeam(view, team) ? 'Unknown empire' : empireTitle(view, team);
}

/** An empire's name inside a sentence, or "an unknown empire": the map's Peace hint, on the way to the War plate (#2805). */
export function nameIfMet(view: PlayerView, team: TeamId): string {
  return unmetTeam(view, team) ? UNKNOWN_EMPIRE : empireTitle(view, team);
}

/** What a screen calls an empire it may not have met: "the Swiss", or "an unknown empire". The engine sends null for one it won't name. */
export function headNameIfMet(view: PlayerView, team: TeamId | null): string {
  return team === null || unmetTeam(view, team) ? UNKNOWN_EMPIRE : empireHeadName(view, team);
}

/** `headNameIfMet` for a list: the empires not met go last and are counted once, "the Swiss, 2 unknown empires". `you` is what
 * the viewer's own team is called. */
export function headNamesIfMet(view: PlayerView, teams: readonly TeamId[], you?: string): string[] {
  const met = teams.filter((t) => !unmetTeam(view, t)), hidden = teams.length - met.length;
  return [...met.map((t) => (you && t === view.team ? you : empireHeadName(view, t))), ...(hidden ? [hidden === 1 ? UNKNOWN_EMPIRE : `${hidden} unknown empires`] : [])];
}

/** "none for now: one of you is at War with the Romans": why an Alliance with `team` would cost no upkeep this turn, or null. */
export function upkeepWaiver(view: PlayerView, team: TeamId | null): string | null {
  const waiver = view.diplomacy?.upkeep_waivers?.find(([partner]) => partner === team);
  return waiver ? `none for now: one of you is at War with ${headNameIfMet(view, waiver[1])}` : null;
}
/** A waived upkeep, with its later price: "No upkeep for now: one of you is at War with the Romans. Later, you pay 3 Gold a turn." Never a cost now. */
export const waivedUpkeep = (upkeep: number, waiver: string): string => `${waiver.replace(/^none/, 'No upkeep')}. Later, you pay ${upkeep} Gold a turn.`;
/** An Alliance's upkeep with its waiver: "3 Gold a turn (none for now: one of you is at War with the Romans)". */
export const upkeepPrice = (upkeep: number, waiver?: string | null): string => `${upkeep} Gold a turn${waiver ? ` (${waiver})` : ''}`;

/** "Sparta's" and "Mongols'". */
export const possessiveOf = (name: string) => (name.endsWith('s') ? `${name}'` : `${name}'s`);

/** One player's empire in text ("Switzerland", or "Switzerland · AI 7" when two teams share the faction). */
export function empireOfPlayer(view: NamingView, id: number): string {
  const p = view.players.find((x) => x.id === id);
  return p ? empireNameOf([p], knownPlayers(view)) : `Empire ${id + 1}`;
}

const COMPASS = ['E', 'NE', 'N', 'NW', 'W', 'SW', 'S', 'SE'] as const;

/** 8-point compass bearing from `from` to `to` on the pointy-top map (north is up). */
export function bearing(from: Hex, to: Hex): (typeof COMPASS)[number] {
  const a = hexToPixel(from, 1), b = hexToPixel(to, 1);
  const angle = Math.atan2(a.y - b.y, b.x - a.x);
  return COMPASS[((Math.round(angle / (Math.PI / 4)) % 8) + 8) % 8];
}

/**
 * A tile named by the nearest city the viewer knows, instead of raw coordinates:
 * "Brasslock", "1 tile NE of Brasslock", or null when no known city is within `range`.
 */
export function placeName(view: Pick<PlayerView, 'cities'>, hex: Hex, range = 6): string | null {
  let best: { name: string; pos: Hex; tiles: number } | null = null;
  for (const c of view.cities) {
    const tiles = distance(c.pos, hex);
    if (tiles <= range && (!best || tiles < best.tiles)) best = { name: c.name, pos: c.pos, tiles };
  }
  if (!best) return null;
  return best.tiles === 0 ? best.name : `${best.tiles} tile${best.tiles === 1 ? '' : 's'} ${bearing(best.pos, hex)} of ${best.name}`;
}

export interface EmpireLocation {
  /** Where "Show on map" centers. */
  at: Hex;
  kind: 'city' | 'unit';
  /** Their city's name, or their unit's name ("Spearman"). */
  name: string;
  /** Hex distance to the nearest place of ours. */
  tiles: number;
  direction: (typeof COMPASS)[number];
  /** Our city (or "your Settler") it is measured from; null when we have nothing on the map. */
  from: string | null;
}

/** Nearest known city of `team` (else nearest unit in sight), measured from our nearest city (else unit). */
export function empireLocation(view: PlayerView, team: TeamId): EmpireLocation | null {
  const owners = new Set(empireMembers(view, team).map((p) => p.id));
  const ours = new Set(empireMembers(view, view.team).map((p) => p.id));
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const theirCities = view.cities.filter((c) => owners.has(c.owner));
  const theirs = theirCities.length
    ? theirCities.map((c) => ({ at: c.pos, kind: 'city' as const, name: c.name }))
    : view.units.filter((u) => owners.has(u.owner)).map((u) => ({ at: u.pos, kind: 'unit' as const, name: itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner)) }));
  if (!theirs.length) return null;
  const ourCities = view.cities.filter((c) => ours.has(c.owner));
  const anchors = ourCities.length
    ? ourCities.map((c) => ({ at: c.pos, name: c.name }))
    : view.units.filter((u) => ours.has(u.owner)).map((u) => ({ at: u.pos, name: `your ${itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner))}` }));
  if (!anchors.length) return { ...theirs[0], tiles: 0, direction: 'N', from: null };
  let best: EmpireLocation | null = null;
  for (const t of theirs) {
    for (const a of anchors) {
      const tiles = distance(a.at, t.at);
      if (!best || tiles < best.tiles) best = { ...t, tiles, direction: bearing(a.at, t.at), from: a.name };
    }
  }
  return best;
}

/** One line: "Nearest city Harmonia ~16 tiles E of Astra". */
export function describeLocation(loc: EmpireLocation | null, met = false): string {
  if (!loc) return met ? 'Location unknown: no city or unit in sight' : 'Location unknown: not met yet';
  const where = loc.from === null ? '' : ` about ${loc.tiles} tile${loc.tiles === 1 ? '' : 's'} ${loc.direction} of ${loc.from}`;
  return loc.kind === 'city' ? `Nearest city ${loc.name}${where}` : `City not seen yet; their ${loc.name}${where}`;
}

/** Their units in sight within `radius` of our units or cities: what a no-attack treaty protects. */
export function unitsNearOurs(view: PlayerView, team: TeamId, radius = 3) {
  const owners = new Set(empireMembers(view, team).map((p) => p.id));
  const ours = new Set(empireMembers(view, view.team).map((p) => p.id));
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const anchors = [
    ...view.cities.filter((c) => ours.has(c.owner)).map((c) => ({ at: c.pos, name: c.name })),
    ...view.units.filter((u) => ours.has(u.owner)).map((u) => ({ at: u.pos, name: `your ${itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner))}` })),
  ];
  const near: { unit: string; at: Hex; tiles: number; near: string }[] = [];
  for (const u of view.units.filter((u) => owners.has(u.owner))) {
    let closest: { tiles: number; name: string } | null = null;
    for (const a of anchors) {
      const tiles = distance(a.at, u.pos);
      if (tiles <= radius && (!closest || tiles < closest.tiles)) closest = { tiles, name: a.name };
    }
    if (closest) near.push({ unit: itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner)), at: u.pos, tiles: closest.tiles, near: closest.name });
  }
  return near.sort((a, b) => a.tiles - b.tiles);
}

export const PEOPLE_NAME: Record<Faction, string> = {
  Switzerland: 'Swiss', Mongols: 'Mongols', Sparta: 'Spartans', Germany: 'Germans',
  Aztecs: 'Aztecs', India: 'Indians', Byzantium: 'Byzantines', Celts: 'Celts', Athens: 'Athenians', Egypt: 'Egyptians', Rome: 'Romans', Russia: 'Russians', Inca: 'Inca', Mali: 'Malians',
};

/** A people's plural name in a headline, such as "the Swiss and the Indians"; "the Swiss · AI 2" when another team plays them too. */
export function empireHeadName(view: PlayerView, team: TeamId): string {
  const known = knownPlayers(view);
  const names = empireMembers(view, team).map((p) => (p.unmet ? UNKNOWN_EMPIRE : `the ${PEOPLE_NAME[p.faction]}${twinSuffix(p, known)}`));
  return names.length ? names.join(' and ') : `Team ${team}`;
}

/** "the Swiss · AI 2" when another team plays this player's people too, where "Swiss" alone would not say which; else null. */
export function twinHeadName(view: NamingView, id: number): string | null {
  const p = view.players.find((x) => x.id === id);
  const suffix = p && twinSuffix(p, knownPlayers(view));
  return suffix ? `the ${PEOPLE_NAME[p.faction]}${suffix}` : null;
}
