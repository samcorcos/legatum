// The turn's Losses card (#2097 Part 1, "never silent"): whenever your own units are destroyed, one card sums up what
// you lost this turn and to whom ("Lost 2 Tanks and Kazan to Celtic air strikes"), lists each loss (a tap shows it on
// the map) and stays until you close it or the next turn resolves. The wording and the tier live here, apart from the
// other moments, so they are easy to change. Design: docs/design/decisions/2026-12/16-losses-are-never-silent.md.
import type { Event, Hex, PlayerId, PlayerView, UnitKind } from '../types';
import { attackerUnit } from '../types';
import { FACTION_ADJECTIVE, itemName, pluralUnit } from '../data';
import { empireOfPlayer, placeName, unmetTeam, UNKNOWN_EMPIRE } from '../empires';
import { isBarbarian } from '../barbarians';
import type { Tier } from './moments';

/** The Losses card's weight: a loss must never be missed, so it is a major card and is never folded into "+N more". */
export const LOSSES_TIER: Tier = 'major';
export const LOSSES_KICKER = 'Losses';
/** The longest title, in words (design review, 2026-12-16): a longer one drops who did it, which the entries keep. */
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
/** Who did it, from the viewer's side: one name ("a Celtic Tank") and many ("Celtic Tanks"). */
interface Killer { key: string; owner: PlayerId; one: string; many: string }

const article = (s: string) => (/^[aeiou]/i.test(s) ? `an ${s}` : `a ${s}`);
const listed = (parts: string[]) => parts.length <= 1 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
const count = (n: number, one: string, many: string) => (n === 1 ? article(one) : `${n} ${many}`);

/**
 * The Losses card for the viewer's turn, or null when none of the viewer's own units was destroyed. Cities lost the
 * same turn are named on it too. Never names an empire the viewer has not met, and says "an air strike" when the
 * aircraft's empire is unknown.
 */
export function lossesCard(events: readonly Event[], viewer: PlayerId, before: PlayerView | null, after: PlayerView): LossesCard | null {
  const team = new Set(after.players.filter((p) => p.team === after.team).map((p) => p.id));
  const faction = (id: PlayerId) => after.players.find((p) => p.id === id)?.faction;
  const met = (id: PlayerId) => !isBarbarian(id) && !unmetTeam(after, after.players.find((p) => p.id === id)?.team ?? -1);
  const adjective = (id: PlayerId) => isBarbarian(id) ? 'Barbarian' : met(id) && faction(id) ? FACTION_ADJECTIVE[faction(id)!] : null;
  const empire = (id: PlayerId) => isBarbarian(id) ? 'Barbarians' : met(id) ? empireOfPlayer(after, id) : UNKNOWN_EMPIRE;
  const unitKind = (id: number | null): UnitKind | null => id == null ? null
    : (after.units.find((u) => u.id === id) ?? before?.units.find((u) => u.id === id))?.kind as UnitKind ?? null;
  const cities = new Map([...(before?.cities ?? []), ...after.cities].map((c) => [c.id, c]));
  const unitName = (kind: UnitKind, owner: PlayerId) => itemName({ kind: 'Unit', unit: kind }, faction(owner));

  const killerOf = (b: Battle, lost: number): Killer | null => {
    const theirs = attackerUnit(b.attacker) === lost
      ? { owner: b.defender.owner, kind: b.defender.kind === 'Unit' ? b.defender.unit_kind : null, city: b.defender.kind === 'City', air: false }
      : { owner: b.attacker_owner, kind: unitKind(attackerUnit(b.attacker)), city: typeof b.attacker === 'object', air: !!b.air_strike };
    const adj = adjective(theirs.owner);
    if (theirs.air) {
      // An aircraft is never on the map: say whose strike it was, and nothing about an empire you have not met.
      return adj ? { key: `air:${theirs.owner}`, owner: theirs.owner, one: article(`${adj} air strike`), many: `${adj} air strikes` }
        : { key: 'air:?', owner: theirs.owner, one: 'an air strike', many: 'air strikes' };
    }
    // A city's own shot is "city fire": Walls is the building, not what fired (plain-language review, 2026-12-16).
    if (theirs.city) return { key: `city:${theirs.owner}`, owner: theirs.owner, one: adj ? `${adj} city fire` : 'city fire', many: adj ? `${adj} city fire` : 'city fire' };
    if (!met(theirs.owner) && !isBarbarian(theirs.owner)) return { key: 'unknown', owner: theirs.owner, one: UNKNOWN_EMPIRE, many: UNKNOWN_EMPIRE };
    if (!theirs.kind) return { key: `empire:${theirs.owner}`, owner: theirs.owner, one: empire(theirs.owner), many: empire(theirs.owner) };
    const name = unitName(theirs.kind, theirs.owner);
    return { key: `unit:${theirs.owner}:${theirs.kind}`, owner: theirs.owner, one: article(adj ? `${adj} ${name}` : name), many: adj ? `${adj} ${pluralUnit(name)}` : pluralUnit(name) };
  };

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
    } else if (e.type === 'CityCaptured' && e.from === viewer && !team.has(e.to)) {
      const at = cities.get(e.city)?.pos;
      if (at) lostCities.push({ city: e.city, at, index: i, killer: { key: `empire:${e.to}`, owner: e.to, one: empire(e.to), many: empire(e.to) }, how: `taken by ${empire(e.to)}` });
    } else if (e.type === 'CityRazed' && e.from === viewer && !team.has(e.by) && !e.ordered) {
      const how = e.bombed ? 'bombarded to ruins' : isBarbarian(e.by) ? 'burned by Barbarians' : `sacked by ${empire(e.by)}`;
      lostCities.push({ city: e.city, at: cities.get(e.city)?.pos ?? e.at, index: i, killer: { key: `empire:${e.by}`, owner: e.by, one: empire(e.by), many: empire(e.by) }, how });
    }
  });
  if (!units.length) return null;

  // What was lost: "2 Tanks and a Howitzer", or "5 units" past two kinds; then the city, or "2 cities".
  const kinds = new Map<UnitKind, number>();
  for (const u of units) kinds.set(u.kind, (kinds.get(u.kind) ?? 0) + 1);
  const own = (k: UnitKind) => unitName(k, viewer);
  const unitPart = kinds.size <= 2 ? [...kinds].map(([k, n]) => count(n, own(k), pluralUnit(own(k)))) : [`${units.length} units`];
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
  const withBy = by ? `${what} to ${by}` : what;
  const title = withBy.split(/\s+/).length <= MAX_WORDS ? withBy : what;

  const where = (at: Hex) => placeName(after, at);
  const entries: LossEntry[] = [
    ...units.map((u) => ({ index: u.index, text: [own(u.kind), where(u.at)].filter(Boolean).join(', '), at: u.at })),
    ...lostCities.map((c) => ({ index: c.index, text: `${cityName(c.city)}, ${c.how}`, at: c.at })),
  ].sort((a, b) => a.index - b.index).map(({ text, at }) => ({ text, at }));
  const first = Math.min(...units.map((u) => u.index), ...lostCities.map((c) => c.index));
  return { title, at: entries[0]!.at, entries, eventIndex: first, cities: lostCities.map((c) => c.index) };
}
