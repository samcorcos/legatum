// The star that marks an original capital for the whole game, even after it is captured.
// It follows the scoring rule (core `City::original_capital`), not the current capital (`is_capital`),
// which moves to a replacement city that scores nothing. One place decides the mark and its words.
import { empireIfMet, empireOfPlayer, unmetPlayer } from './empires';
import { playerInk } from './theme';
import type { CityView, PlayerId, PlayerView } from './types';

export interface CapitalMark {
  /** The empire that founded the city: whose ink the star wears. */
  founder: PlayerId;
  ink: string;
  /** You founded it. */
  own: boolean;
  /** A teammate founded it. */
  teammate: boolean;
  /**
   * Who holds its 1 VP now (core `scoring::capitals_held`, the view's `capitals_taken`): `you` when you hold
   * the city, `teammate` when a teammate does, otherwise null. The point is held, not kept: it moves with the city.
   */
  scored: 'you' | 'teammate' | null;
  /** You or a teammate hold it now, so you cannot capture it until a rival takes it. */
  heldByTeam: boolean;
  /** Limited wars: an army occupies it, so nobody scores it until Peace gives it an owner. */
  occupied?: true;
}

type MarkView = Pick<PlayerView, 'me' | 'team' | 'players'>;
const NOBODY = -1;

/** The view for words that say "you" or "your" to someone who only watches: they own nothing, so every empire goes by its name.
 * Whose contacts count is lost with the seat, so a Byzantine capital the watched empire has not met is left out here (#4553). */
export const unseated = (view: PlayerView): PlayerView => ({
  ...view, me: NOBODY, team: NOBODY,
  ...(view.byzantine_capitals && { byzantine_capitals: view.byzantine_capitals.filter((f) => !unmetPlayer(view, f.player)) }),
});

/** Whether a view was made by `unseated`: its reader only watches. */
export const isUnseated = (view: { me?: PlayerId }): boolean => view.me === NOBODY;

type MarkCity = Pick<CityView, 'id' | 'owner' | 'original_capital' | 'original_capital_of' | 'occupied_from'>;

/** The mark for a city, or null when it is not an original capital (a replacement capital gets none). */
export function capitalMark(view: MarkView, city: MarkCity): CapitalMark | null {
  if (!city.original_capital) return null;
  const founder = city.original_capital_of ?? city.owner;
  const founderTeam = view.players.find((p) => p.id === founder)?.team;
  const own = founder === view.me;
  const teammate = !own && founderTeam === view.team;
  const took = (p: { capitals_taken?: [number, string][] }) => !!p.capitals_taken?.some(([id]) => id === city.id);
  const me = view.players.find((p) => p.id === view.me);
  const scored = me && took(me) ? 'you' : view.players.some((p) => p.team === view.team && took(p)) ? 'teammate' : null;
  const heldByTeam = view.players.find((p) => p.id === city.owner)?.team === view.team;
  return { founder, ink: playerInk(founder), own, teammate, scored, heldByTeam, ...(city.occupied_from != null && { occupied: true as const }) };
}

/** "Switzerland's", "Mongols'". */
const possessive = (name: string) => (name.endsWith('s') ? `${name}'` : `${name}'s`);

type NameView = Pick<PlayerView, 'players'> & Partial<Pick<PlayerView, 'team' | 'diplomacy'>>;

/** The empire's name, or "an unknown empire" before this seat has met it. Someone who only watches knows them all. */
const founderName = (view: NameView & { me?: PlayerId }, id: PlayerId): string =>
  isUnseated(view) || !view.diplomacy ? empireOfPlayer(view, id) : empireIfMet(view as PlayerView, id);

const unmetFounder = (view: NameView & { me?: PlayerId }, id: PlayerId): boolean =>
  !isUnseated(view) && !!view.diplomacy && unmetPlayer(view as PlayerView, id);

/** The one plain line every surface prints for a mark. */
export function capitalLine(view: NameView & { me?: PlayerId }, mark: CapitalMark): string {
  if (mark.occupied) return `${mark.own ? 'Your' : possessive(founderName(view, mark.founder).replace(/^an /, 'An '))} original capital. A captor that keeps it at Peace scores 1 VP.`;
  if (mark.own) return 'Your original capital. A rival that keeps it at Peace scores 1 VP.';
  const empire = founderName(view, mark.founder).replace(/^an /, 'An ');
  if (mark.teammate) return `Your teammate's original capital (${empire}). A rival that keeps it at Peace scores 1 VP.`;
  if (isUnseated(view)) return `${possessive(empire)} original capital. A rival that keeps it at Peace scores 1 VP.`;
  if (mark.scored === 'you') return `${possessive(empire)} original capital. You score 1 VP while you hold it.`;
  if (mark.scored === 'teammate') return `${possessive(empire)} original capital. Your teammate scores 1 VP while holding it.`;
  // True of Byzantium's capital too, which is yours without a Peace: before contact the line must not differ (#4553).
  if (unmetFounder(view, mark.founder)) return `${possessive(empire)} original capital. It scores 1 VP once it is yours.`;
  return `${possessive(empire)} original capital. Keep it at Peace to score 1 VP.`;
}

/** What the map draws: a filled star in the founder's ink, outlined while you hold its point. */
export interface CapitalStar { ink: string; scored: boolean }

export function capitalStar(view: MarkView, city: MarkCity): CapitalStar | null {
  const mark = capitalMark(view, city);
  return mark && { ink: mark.ink, scored: mark.scored === 'you' };
}

/** Whether a city is a current capital that is not an original one: no star, and capturing it scores nothing. */
export function isReplacementCapital(city: Pick<CityView, 'visible' | 'is_capital' | 'original_capital'>): boolean {
  return city.visible && city.is_capital && !city.original_capital;
}

/** The founder's original capital, if the viewer knows where it is (it may be held by anyone). */
function originalOf(view: Pick<PlayerView, 'cities'>, owner: PlayerId) {
  return view.cities.find((c) => c.original_capital && c.original_capital_of === owner);
}

/** Kicker hover for a replacement capital; null for any other city. */
export function replacementKickerLine(view: Pick<PlayerView, 'cities'>, city: CityView): string | null {
  if (!isReplacementCapital(city)) return null;
  const original = originalOf(view, city.owner);
  return `Capital since ${original ? `${original.name} fell` : 'the original capital was lost'}. Capturing it scores no VP.`;
}

/** Tile-card line for a replacement capital; null for any other city. */
export function replacementTileLine(view: Pick<PlayerView, 'cities' | 'me'> & NameView, city: CityView): string | null {
  if (!isReplacementCapital(city)) return null;
  const original = originalOf(view, city.owner);
  if (!original) return 'Capturing it scores no VP: it is not an original capital.';
  const whose = city.owner === view.me ? 'your' : possessive(founderName(view, city.owner));
  return `Capturing it scores no VP: ${whose} original capital is ${original.name}.`;
}
