// The turn's Losses card (#2097 Part 1, "never silent"): whenever your own units are destroyed, one card sums up what
// you lost this turn and to whom ("Lost 2 Tanks and Kazan to Celtic air strikes"), lists each loss (a tap shows it on
// the map) and stays until you close it or the next turn resolves. The wording and the tier live here, apart from the
// other moments, so they are easy to change. Design: docs/design/decisions/2026-12/16-losses-are-never-silent.md.
import { cityChangedHands, cityReturn } from '../cityChanges';
import type { Event, Hex, PlayerId, PlayerView, UnitKind } from '../types';
import { attackerUnit } from '../types';
import { FACTION_ADJECTIVE, itemName, pluralUnit } from '../data';
import { empireOfPlayer, placeName, twinHeadName, unmetTeam, UNKNOWN_EMPIRE } from '../empires';
import { isBarbarian } from '../barbarians';
import { withThe } from '../resources';
import type { Tier } from './moments';

/** The Losses card's weight: a loss must never be missed, so it is a major card and is never folded into "+N more". */
export const LOSSES_TIER: Tier = 'major';
export const LOSSES_KICKER = 'Losses';
/** The longest title, in words (design review, 2026-12-16): a longer one names only the empire that did it, then nobody. */
const MAX_WORDS = 15;
/** Entries listed on the card; the rest are in the turn report. */
export const LOSSES_SHOWN = 6;

/** One loss on the card: what it was and where (the card's entries are buttons that show it on the map). */
export interface LossEntry { text: string; at: Hex }

/** The Losses card's content, before the moment fields every card has. */
export interface LossesCard {
  title: string;
  at: Hex;
  entries: LossEntry[];
  /** The first loss's event: the card's place in the turn. */
  eventIndex: number;
  /** City-loss events the card tells too: their own plain cards are folded into it. */
  cities: number[];
}

type Battle = Extract<Event, { type: 'Battle' }>;
/** Who did it, from the viewer's side: one name ("a Celtic Tank") and many ("Celtic Tanks"), or "a Tank from the Celts · AI 2" when two empires play the Celts. */
interface Killer { key: string; owner: PlayerId; one: string; many: string }

const article = (s: string) => (/^[aeiou]/i.test(s) ? `an ${s}` : `a ${s}`);
const listed = (parts: string[]) => parts.length <= 1 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
const count = (n: number, one: string, many: string) => (n === 1 ? article(one) : `${n} ${many}`);

/** Names from the viewer's side: who an empire is, a unit's name, and who struck in a battle (never an unmet empire). */
function namer(viewer: PlayerId, before: PlayerView | null, after: PlayerView) {
  const team = new Set(after.players.filter((p) => p.team === after.team).map((p) => p.id));
  const faction = (id: PlayerId) => after.players.find((p) => p.id === id)?.faction;
  const met = (id: PlayerId) => !isBarbarian(id) && !unmetTeam(after, after.players.find((p) => p.id === id)?.team ?? -1);
  const adjective = (id: PlayerId) => isBarbarian(id) ? 'Barbarian' : met(id) && faction(id) ? FACTION_ADJECTIVE[faction(id)!] : null;
  const empire = (id: PlayerId) => isBarbarian(id) ? 'Barbarians' : met(id) ? withThe(empireOfPlayer(after, id)) : UNKNOWN_EMPIRE;
  const unitKind = (id: number | null): UnitKind | null => id == null ? null
    : (after.units.find((u) => u.id === id) ?? before?.units.find((u) => u.id === id))?.kind as UnitKind ?? null;
  const cities = new Map([...(before?.cities ?? []), ...after.cities].map((c) => [c.id, c]));
  const unitName = (kind: UnitKind, owner: PlayerId) => itemName({ kind: 'Unit', unit: kind }, faction(owner));

  /** Who the other side of a battle was, for whoever `lost` in it; `struck`: that side made the attack (a city's shot has no unit to name). */
  const killerOf = (b: Battle, lost: number, struck = attackerUnit(b.attacker) === lost): Killer | null => {
    const theirs = struck
      ? { owner: b.defender.owner, kind: b.defender.kind === 'Unit' ? b.defender.unit_kind : null, city: b.defender.kind === 'City', air: false }
      : { owner: b.attacker_owner, kind: unitKind(attackerUnit(b.attacker)), city: typeof b.attacker === 'object', air: !!b.air_strike };
    const adj = adjective(theirs.owner);
    const twin = met(theirs.owner) ? twinHeadName(after, theirs.owner) : null;
    const of = (what: string) => (twin ? `${what} from ${twin}` : adj ? `${adj} ${what}` : what);
    if (theirs.air) {
      // An aircraft is never on the map: say whose strike it was, and nothing about an empire you have not met.
      return adj ? { key: `air:${theirs.owner}`, owner: theirs.owner, one: article(of('air strike')), many: of('air strikes') }
        : { key: 'air:?', owner: theirs.owner, one: 'an air strike', many: 'air strikes' };
    }
    // A city's own shot is "city fire": Walls is the building, not what fired (plain-language review, 2026-12-16).
    if (theirs.city) return { key: `city:${theirs.owner}`, owner: theirs.owner, one: of('city fire'), many: of('city fire') };
    if (!met(theirs.owner) && !isBarbarian(theirs.owner)) return { key: 'unknown', owner: theirs.owner, one: UNKNOWN_EMPIRE, many: UNKNOWN_EMPIRE };
    if (!theirs.kind) return { key: `empire:${theirs.owner}`, owner: theirs.owner, one: empire(theirs.owner), many: empire(theirs.owner) };
    const name = unitName(theirs.kind, theirs.owner);
    return { key: `unit:${theirs.owner}:${theirs.kind}`, owner: theirs.owner, one: article(of(name)), many: of(pluralUnit(name)) };
  };
  return { team, empire, cities, unitName, killerOf, own: (k: UnitKind) => unitName(k, viewer) };
}

/** "2 Tanks and a Howitzer", or "5 units" past two kinds. */
function unitsPhrase(kinds: UnitKind[], name: (k: UnitKind) => string): string[] {
  const counts = new Map<UnitKind, number>();
  for (const k of kinds) counts.set(k, (counts.get(k) ?? 0) + 1);
  return counts.size <= 2 ? [...counts].map(([k, n]) => count(n, name(k), pluralUnit(name(k)))) : [`${kinds.length} units`];
}

/**
 * The playback strip's words for one engagement of the viewer's team (#2097 Part 2): what you lost first and to whom
 * ("Lost 2 Tanks to Celtic air strikes", "Lost a Spearman in your attack on Kazan"), else "Hit by Celtic air strikes"
 * or "Your attack on a Celtic Rifleman", or "Bern fires at a Celtic Rifleman" for a city's own shot.
 */
export function fightLabel(events: readonly Event[], viewer: PlayerId, before: PlayerView | null, after: PlayerView): string {
  const { team, empire, cities, killerOf, own } = namer(viewer, before, after);
  const battles = events.filter((e): e is Battle => e.type === 'Battle');
  const lost = events.flatMap((e) => (e.type === 'UnitDestroyed' && team.has(e.owner) ? [e.unit_kind] : []));
  const lostCities = events.flatMap((e) => ((cityChangedHands(e, events) || e.type === 'CityRazed') && team.has(e.from) && !team.has(e.type === 'CityRazed' ? e.by : (cityReturn(e, events) ?? e).to) ? [cities.get(e.city)?.name ?? 'a city'] : []));
  const lostPart = [...(lost.length ? unitsPhrase(lost, own) : []), ...lostCities];
  // What you lost leads, so a strip cut short still says it (UI re-review of #2119).
  const lostText = lostPart.length ? `Lost ${listed(lostPart)}` : '';
  const incoming = battles.filter((b) => team.has(b.defender.owner) && !team.has(b.attacker_owner));
  if (incoming.length) {
    const killers = incoming.map((b) => killerOf(b, b.defender.kind === 'Unit' ? b.defender.unit : -1)).filter((k): k is Killer => !!k);
    const keys = new Set(killers.map((k) => k.key)), owners = new Set(killers.map((k) => k.owner));
    const k0 = killers[0];
    const by = !k0 ? 'several empires' : keys.size === 1 ? (killers.length > 1 ? k0.many : k0.one) : owners.size === 1 ? empire(k0.owner) : 'several empires';
    return lostText ? `${lostText} to ${by}` : `Hit by ${by}`;
  }
  const out = battles.filter((b) => team.has(b.attacker_owner) && !team.has(b.defender.owner));
  // Your city takes no harm from its own shot: what you lost, you lost in an attack.
  const b = lostText ? out.find((x) => attackerUnit(x.attacker) != null) : out[0];
  if (b) {
    const ally = b.attacker_owner !== viewer;
    const target = b.defender.kind === 'City' ? cities.get(b.defender.city)?.name ?? 'a city' : killerOf(b, -1, true)?.one;
    if (typeof b.attacker === 'object') {
      const city = cities.get(b.attacker.city)?.name;
      const who = ally ? `Your ally’s city${city ? ` ${city}` : ''}` : city ?? 'Your city';
      return `${who} fires at ${target ?? 'an enemy'}`;
    }
    const what = `${ally ? 'your ally’s attack' : 'your attack'}${target ? ` on ${target}` : ''}`;
    return lostText ? `${lostText} in ${what}` : what.charAt(0).toUpperCase() + what.slice(1);
  }
  return lostText || 'Your fight';
}

/**
 * The Losses card for the viewer's turn, or null when none of the viewer's own units was destroyed. Cities lost the
 * same turn are named on it too. Never names an empire the viewer has not met, and says "an air strike" when the
 * aircraft's empire is unknown.
 */
export function lossesCard(events: readonly Event[], viewer: PlayerId, before: PlayerView | null, after: PlayerView): LossesCard | null {
  const { team, empire, cities, killerOf, own } = namer(viewer, before, after);

  const units: { kind: UnitKind; at: Hex; index: number; killer: Killer | null }[] = [];
  const lostCities: { city: number; at: Hex; index: number; killer: Killer | null; how: string }[] = [];
  events.forEach((e, i) => {
    if (e.type === 'UnitDestroyed' && e.owner === viewer) {
      let killer: Killer | null = null;
      for (let j = i - 1; j >= 0; j--) {
        const b = events[j]!;
        if (b.type === 'Battle' && ((b.defender.kind === 'Unit' && b.defender.unit === e.unit) || attackerUnit(b.attacker) === e.unit)) { killer = killerOf(b, e.unit); break; }
      }
      units.push({ kind: e.unit_kind, at: e.at, index: i, killer });
    } else if (cityChangedHands(e, events) && (e.from === viewer || (e.type === 'CityLiberated' && team.has(e.from)))) {
      const returned = cityReturn(e, events);
      if (team.has(returned?.to ?? e.to)) return;
      const at = returned?.at ?? cities.get(e.city)?.pos;
      if (at) lostCities.push({ city: e.city, at, index: i, killer: returned ? null : { key: `empire:${e.to}`, owner: e.to, one: empire(e.to), many: empire(e.to) }, how: returned ? `returned to ${empire(returned.to)}` : `taken by ${empire(e.to)}` });
    } else if (e.type === 'CityRazed' && e.from === viewer && !team.has(e.by) && !e.ordered) {
      const how = e.bombed ? 'bombarded to ruins' : isBarbarian(e.by) ? (events.some((x) => x.type === 'CapitalFell' && x.cities.includes(e.city)) ? 'lost with the capital' : 'burned by Barbarians') : `sacked by ${empire(e.by)}`;
      lostCities.push({ city: e.city, at: cities.get(e.city)?.pos ?? e.at, index: i, killer: { key: `empire:${e.by}`, owner: e.by, one: empire(e.by), many: empire(e.by) }, how });
    }
  });
  if (!units.length) return null;

  // What was lost: "2 Tanks and a Howitzer", or "5 units" past two kinds; then the city, or "2 cities".
  const unitPart = unitsPhrase(units.map((u) => u.kind), own);
  const cityName = (id: number) => cities.get(id)?.name ?? 'a city';
  const cityPart = lostCities.length === 1 ? [cityName(lostCities[0]!.city)] : lostCities.length ? [`${lostCities.length} cities`] : [];
  const what = `Lost ${listed([...unitPart, ...cityPart])}`;
  // To whom: one attacker ("to Celtic air strikes"), else one empire ("to the Celts"); several empires go unsaid.
  // A city taken by the same empire does not change who did it ("Lost 2 Tanks and Kazan to Celtic air strikes").
  const known = [...units, ...lostCities].flatMap((l) => (l.killer ? [l.killer] : []));
  const killers = units.flatMap((u) => (u.killer ? [u.killer] : []));
  const keys = new Set(killers.map((k) => k.key));
  const owners = new Set(known.map((k) => k.owner));
  let by = '';
  // Only when every loss has a known cause: a unit lost with no battle seen is never pinned on someone.
  if (known.length < units.length + lostCities.length) by = '';
  else if (keys.size === 1 && owners.size === 1 && killers[0]) by = killers.length > 1 ? killers[0].many : killers[0].one;
  else if (owners.size === 1 && known[0]) by = empire(known[0].owner);
  // Too long, it says only whose they were before it drops that too. So does the longer name of an empire that shares its
  // people once two things are lost: two short lines hold "to Germany · AI 2", not "to air strikes from the Germans · AI 2".
  const shared = owners.size === 1 && known[0] && twinHeadName(after, known[0].owner) !== null && unitPart.length + cityPart.length > 1;
  const candidates = by ? [...(shared ? [] : [by]), ...(owners.size === 1 && known[0] ? [empire(known[0].owner)] : [])] : [];
  const title = candidates.map((who) => `${what} to ${who}`).find((s) => s.split(/\s+/).length <= MAX_WORDS) ?? what;

  const where = (at: Hex) => placeName(after, at);
  const entries: LossEntry[] = [
    ...units.map((u) => ({ index: u.index, text: [own(u.kind), where(u.at)].filter(Boolean).join(', '), at: u.at })),
    ...lostCities.map((c) => ({ index: c.index, text: `${cityName(c.city)}, ${c.how}`, at: c.at })),
  ].sort((a, b) => a.index - b.index).map(({ text, at }) => ({ text, at }));
  const first = Math.min(...units.map((u) => u.index), ...lostCities.map((c) => c.index));
  return { title, at: entries[0]!.at, entries, eventIndex: first, cities: lostCities.map((c) => c.index) };
}
