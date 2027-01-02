// "Why do you suggest that?": what the advisor's card says, with the facts behind it, so the player can ask on from there.
import { itemDescription, itemName, techName } from '../../data';
import { placeName } from '../../empires';
import { relationKindOf } from '../../diplomacy';
import { distance, hexEq, tileIndex } from '../../hex';
import { isIndustryMode } from '../../industry';
import { counted } from '../../plural';
import { reservedSettlements, settlementScores, settlementSite } from '../../settlement';
import { joinWords, qualityLines, siteVerdict } from '../../map/settleAdvice';
import type { Hex, Order, PlayerView, SettlementSite, UnitView } from '../../types';
import type { Suggestion } from '../advisorModel';
import { cityNow, pendingSpend } from '../productionPurchases';
import { techCardUnlocks } from '../techCardUnlocks';

const factionOf = (v: PlayerView) => v.players.find((p) => p.id === v.me)?.faction;
const sentence = (text: string) => !text || /[.!?]$/.test(text) ? text : text + '.';

function question(v: PlayerView, s: Suggestion): string {
  const { about } = s, city = about && 'item' in about ? v.cities.find((c) => c.id === about.city)?.name : undefined;
  if (!about || ('item' in about && !city)) return 'Ask about this';
  if ('site' in about) {
    const { unit: id, pos } = about.site, unit = v.units.find((u) => u.id === id);
    return unit && settlerErrand(v, unit, pos) || suggestedSite(v, unit, pos) === null ? 'Why move there?' : 'Why settle here?';
  }
  if ('tech' in about) return `Why research ${techName(about.tech, isIndustryMode(v))}?`;
  if (about.item.kind === 'Project' && about.item.project === 'Grow') return `Why grow ${city}?`;
  if (about.item.kind === 'Building' && about.item.building === 'UpgradeWalls') return `Why ${about.repair ? 'repair' : 'upgrade'} ${itemName({ kind: 'Building', building: 'Walls' }, factionOf(v))} in ${city}?`;
  return `Why ${about.repair ? 'repair' : 'build'} ${itemName(about.item, factionOf(v))} in ${city}?`;
}

/** The site the map scores there: null where no city can stand, since a Settler may also be sent home or to a ruin; undefined without the engine. */
export function suggestedSite(v: PlayerView, unit: UnitView | undefined, pos: Hex): SettlementSite | null | undefined {
  try { return unit && settlementSite(v, unit, pos, []); } catch { return undefined; }
}

/** Its place among the map's top three for this Settler, if it has one. */
export function siteRank(v: PlayerView, unit: UnitView, pos: Hex, orders: Order[]): number | null {
  try { return settlementScores(v, unit, reservedSettlements(v, unit.id, orders)).find((s) => hexEq(s.pos, pos))?.rank ?? null; } catch { return null; }
}

/** Why a Settler moves there when it may not be for a city: the plan also sends it home, to a ruin or out of danger, even onto a good site. */
export function settlerErrand(v: PlayerView, unit: UnitView, to: Hex): string | null {
  if (hexEq(unit.pos, to)) return null;
  const home = v.cities.find((c) => c.owner === v.me && hexEq(c.pos, to));
  if (home) return `Bring your Settler back to ${home.name}.`;
  if (v.tiles[tileIndex(to, v.width, v.height)]?.ruin) return 'Your Settler is heading to a ruin.';
  const close = v.units.some((u) => u.military && ['War', 'Peace'].includes(relationKindOf(v, u.owner)!) && distance(u.pos, unit.pos) <= u.max_moves + Math.max(2, u.range));
  return close ? 'A foreign military unit is near your Settler.' : null;
}

/** Whether his answer says more than his card: a routine step's one reason is the whole of it. */
export const saysMore = (s: Suggestion) => !!s.tip || !!s.about || !!s.detail;

/** Where the map goes to show what he means: midway along the tiles named with it, level with the lowest, so the panel along the foot covers none of them. */
export function framing(s: Suggestion, hex: Hex): Hex {
  const named = [hex, ...(s.keepClear ?? []).filter((h) => Math.abs(h.r - hex.r) <= 3)], r = Math.max(...named.map((h) => h.r)), across = named.map((h) => h.q + h.r / 2);
  return { q: Math.round((Math.min(...across) + Math.max(...across)) / 2 - r / 2), r };
}

/** Why this site, from the numbers the Settle lens shades the map with, and how the other good ones compare. */
function siteLines(v: PlayerView, orders: Order[], id: number, pos: Hex): string[] {
  const unit = v.units.find((u) => u.id === id);
  if (!unit) return [];
  const reserved = reservedSettlements(v, id, orders), faction = factionOf(v);
  const scores = settlementScores(v, unit, reserved);
  const describe = (at: Hex) => {
    const site = settlementSite(v, unit, at, reserved), turns = scores.find((s) => hexEq(s.pos, at))?.travel_turns;
    return site && { site, turns, band: site.band.toLowerCase(), land: qualityLines(site)[0]?.text ?? '', risk: qualityLines(site).find((l) => l.id === 'risk')?.text };
  };
  const here = describe(pos);
  if (!here) return [];
  const { head, rest } = siteVerdict(here.site, faction);
  const away = here.turns ? `, ${counted(here.turns, 'turn')} away` : '', best = scores.some((s) => s.rank === 1 && hexEq(s.pos, pos));
  const text = [
    // In the card's own words first: the best spot in reach can still be a poor one.
    `${best ? `This is the best spot for a city found so far${away}. The map rates it ${here.band}: ${rest}`
      : `This is ${/^[AE]/.test(head) ? 'an' : 'a'} ${head.charAt(0).toLowerCase()}${head.slice(1)}${away}. ${rest.charAt(0).toUpperCase()}${rest.slice(1)}`} ${sentence(here.land)}`.trimEnd(),
    ...(here.risk ? [sentence(here.risk)] : []),
  ];
  // The best of the others: the map marks its top three, and the plan may have picked any of them, or none.
  const other = scores.filter((s) => s.rank !== null && !hexEq(s.pos, pos)).sort((a, b) => a.rank! - b.rank!)[0];
  const there = other && describe(other.pos), place = other && placeName(v, other.pos, Infinity);
  if (there) text.push(`${other.rank === 1 ? 'The map marks another spot as best' : 'The next best spot is'}${place ? `${other.rank === 1 ? ',' : ''} ${place}` : other.rank === 1 ? '' : ' nearby'}. It is ${/^[ae]/.test(there.band) ? 'an' : 'a'} ${there.band} spot${there.turns ? `, ${counted(there.turns, 'turn')} away` : ''}. ${sentence(there.land)}`);
  // One paragraph, so that the longest answer still fits a 1000x600 window.
  text.push(`${other?.rank === 1 ? 'I look at more than the map’s mark, so my pick can differ. ' : ''}The best spot can change as you explore and move.`);
  return text;
}

function lines(v: PlayerView, orders: Order[], s: Suggestion): string[] {
  const { about } = s, own = [s.why, s.detail].filter((t): t is string => !!t);
  if (!about) return own;
  if ('site' in about) {
    // The card stands without the engine; so does its answer.
    const { unit: id, pos } = about.site, unit = v.units.find((u) => u.id === id), errand = unit && settlerErrand(v, unit, pos);
    // Moving for another reason, what the place is like for a city is beside the point.
    if (errand) return [errand, v.tiles[tileIndex(pos, v.width, v.height)]?.ruin ? 'The first unit to reach a ruin gets a reward.'
      : v.cities.some((c) => c.owner === v.me && hexEq(c.pos, pos)) ? 'A Settler can’t defend itself, so it is safer in your city.' : 'A Settler can’t defend itself, so keep it away from foreign military units.'];
    try { const text = siteLines(v, orders, id, pos); if (text.length) return text; } catch { /* below */ }
    return own;
  }
  const industry = isIndustryMode(v), faction = factionOf(v);
  if ('tech' in about) {
    const unlocks = faction ? techCardUnlocks(v.research, about.tech, faction, industry) : [];
    const things = unlocks.filter((u) => u.kind !== 'Effect').map((u) => u.label);
    return [...own, ...(things.length ? [`It unlocks ${joinWords(things)}.`] : []), ...unlocks.filter((u) => u.kind === 'Effect').map((u) => sentence(u.label))];
  }
  const city = v.cities.find((c) => c.id === about.city);
  const option = city && cityNow(v, city, pendingSpend(v, orders)).detail?.options.find((o) => JSON.stringify(o.item) === JSON.stringify(about.item));
  // The card's reason already gives the yield that opens a building's description, and often a sentence or two of the rest.
  const card = sentence(itemDescription(about.item, faction, industry)), said = own.join(' ').toLowerCase();
  const what = (/ adds \d/.test(s.why) ? card.replace(/^\+\d+ [A-Z][a-z]+\. ?/, '') : card).split(/(?<=[.!?])\s+/).filter((t) => !said.includes(t.toLowerCase())).join(' ');
  return [...own, ...(what ? [what] : []),
    ...(option && about.item.kind !== 'Project' && !option.resource_blocker && option.turns > 0 && option.turns < 100 ? [`It takes ${counted(option.turns, 'turn')}${about.repair ? '' : ' to build'}.`] : [])];
}

const asked = new WeakMap<Suggestion, string>();
/** The reply line on the advisor's card and the question it asks: about this very suggestion. Kept like its answer, since a chat can outlast the city it was about. */
export function adviceQuestion(v: PlayerView | undefined, s: Suggestion): string {
  if (!v) return 'Ask about this';
  let text = asked.get(s);
  if (!text) asked.set(s, text = question(v, s));
  return text;
}

const worked = new WeakMap<Suggestion, string[]>();
/** Worked out once for each suggestion, from the view it was made for: a chat reads the same after the turn ends. */
export function adviceLines(v: PlayerView, orders: Order[], s: Suggestion): string[] {
  let text = worked.get(s);
  if (!text) worked.set(s, text = lines(v, orders, s));
  return text;
}
