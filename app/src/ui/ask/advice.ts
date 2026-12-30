// "Why do you suggest that?": what the advisor's card says, with the facts behind it, so the player can ask on from there.
import { itemDescription, itemName, techName } from '../../data';
import { placeName } from '../../empires';
import { hexEq } from '../../hex';
import { isIndustryMode } from '../../industry';
import { counted } from '../../plural';
import { reservedSettlements, settlementScores, settlementSite } from '../../settlement';
import { qualityLines, siteVerdict } from '../../map/settleAdvice';
import type { Hex, Order, PlayerView, SettlementSite, UnitView } from '../../types';
import type { Suggestion } from '../advisorModel';
import { benefitLine, techCardUnlocks } from '../techCardUnlocks';

const factionOf = (v: PlayerView) => v.players.find((p) => p.id === v.me)?.faction;
const sentence = (text: string) => !text || /[.!?]$/.test(text) ? text : text + '.';

/** The reply line on the advisor's card and the question it asks: about this very suggestion. */
export function adviceQuestion(v: PlayerView | undefined, s: Suggestion): string {
  const { about } = s, city = about && 'item' in about ? v?.cities.find((c) => c.id === about.city) : undefined;
  if (!v || !about) return 'Ask about this';
  if ('site' in about) return suggestedSite(v, v.units.find((u) => u.id === about.site.unit), about.site.pos) === null ? 'Why move there?' : 'Why settle here?';
  if ('tech' in about) return `Why research ${techName(about.tech, isIndustryMode(v))}?`;
  if (about.item.kind === 'Project') return `Why this build in ${city?.name}?`;
  return `Why build ${itemName(about.item, factionOf(v))} in ${city?.name}?`;
}

/** The site the map scores there: null where no city can stand, since a Settler may also be sent home or to a ruin; undefined without the engine. */
export function suggestedSite(v: PlayerView, unit: UnitView | undefined, pos: Hex): SettlementSite | null | undefined {
  try { return unit && settlementSite(v, unit, pos, []); } catch { return undefined; }
}

/** Whether the map marks it as the Best spot for this Settler. */
export const isBestSite = (v: PlayerView, unit: UnitView, pos: Hex) => settlementScores(v, unit, []).some((s) => s.rank === 1 && hexEq(s.pos, pos));

/** Why this site, from the numbers the Settle lens shades the map with, and how the other good ones compare. */
function siteLines(v: PlayerView, orders: Order[], id: number, pos: Hex): string[] {
  const unit = v.units.find((u) => u.id === id);
  if (!unit) return [];
  const reserved = reservedSettlements(v, id, orders), faction = factionOf(v);
  const scores = settlementScores(v, unit, reserved);
  const describe = (at: Hex) => {
    const site = settlementSite(v, unit, at, reserved), turns = scores.find((s) => hexEq(s.pos, at))?.travel_turns;
    return site && { site, turns, band: site.band.toLowerCase(), land: qualityLines(site)[0]?.text ?? '' };
  };
  const here = describe(pos);
  if (!here) return [];
  const { head, rest } = siteVerdict(here.site, faction);
  const text = [
    `This is ${/^[AE]/.test(head) ? 'an' : 'a'} ${head.charAt(0).toLowerCase()}${head.slice(1)}${here.turns ? `, ${counted(here.turns, 'turn')} away` : ''}: ${rest} ${sentence(here.land)}`.trimEnd(),
  ];
  // The best of the others: the map marks its top three, and the plan may have picked any of them, or none.
  const other = scores.filter((s) => s.rank !== null && !hexEq(s.pos, pos)).sort((a, b) => a.rank! - b.rank!)[0];
  const there = other && describe(other.pos), place = other && placeName(v, other.pos, Infinity);
  if (there) text.push(`${other.rank === 1 ? 'The map marks another spot as best' : 'The next best spot is'}${place ? `${other.rank === 1 ? ',' : ''} ${place}` : other.rank === 1 ? '' : ' nearby'}. It is ${/^[ae]/.test(there.band) ? 'an' : 'a'} ${there.band} spot${there.turns ? `, ${counted(there.turns, 'turn')} away` : ''}. ${sentence(there.land)}`);
  if (other?.rank === 1) text.push('I also keep away from enemies and rival borders, so my pick can differ.');
  text.push('The best spot can change as you explore and move.');
  return text;
}

function lines(v: PlayerView, orders: Order[], s: Suggestion): string[] {
  const { about } = s, own = [s.why, s.detail].filter((t): t is string => !!t);
  if (!about) return own;
  if ('site' in about) {
    // The card stands without the engine; so does its answer.
    try { const text = siteLines(v, orders, about.site.unit, about.site.pos); if (text.length) return text; } catch { /* below */ }
    return own;
  }
  const industry = isIndustryMode(v), faction = factionOf(v);
  if ('tech' in about) {
    const unlocks = faction ? techCardUnlocks(v.research, about.tech, faction, industry).filter((u) => !u.locked) : [];
    const things = unlocks.filter((u) => u.kind !== 'Effect').map((u) => u.label);
    return [...own, ...(things.length ? [`It unlocks ${things.join(', ')}.`] : []), ...unlocks.filter((u) => u.kind === 'Effect').map((u) => sentence(benefitLine(u)))];
  }
  const option = v.cities.find((c) => c.id === about.city)?.detail?.options.find((o) => JSON.stringify(o.item) === JSON.stringify(about.item));
  // The card's reason already gives the yield that opens a building's description.
  const card = sentence(itemDescription(about.item, faction, industry)), what = / adds \d/.test(s.why) ? card.replace(/^\+\d+ [A-Z][a-z]+\. ?/, '') : card;
  return [...own, ...(what ? [what] : []),
    ...(option && about.item.kind !== 'Project' && !option.resource_blocker && option.turns > 0 && option.turns < 100 ? [`It takes ${counted(option.turns, 'turn')} to build.`] : [])];
}

const worked = new WeakMap<Suggestion, string[]>();
/** Worked out once for each suggestion, from the view it was made for: a chat reads the same after the turn ends. */
export function adviceLines(v: PlayerView, orders: Order[], s: Suggestion): string[] {
  let text = worked.get(s);
  if (!text) worked.set(s, text = lines(v, orders, s));
  return text;
}
