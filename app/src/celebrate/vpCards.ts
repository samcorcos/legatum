// The victory point takeover's card (`VpTakeover`): every point the viewer's team gains, from any source, is told
// full screen with how it was earned, the new count on the public track, and the next point within reach. A point
// gained without the player noticing is a point she cannot plan around, so this is never folded into "+N more".
import type { MissionText, PrizeText } from '../missions/catalog';
import type { Faction, PlayerId, PlayerView } from '../types';
import { cardStatus, priceLabel, scoresByItself, unpaidCards } from './ageCardText';
import { otherLines, scoreVpOf, trackFor, type TrackSpace } from './scoreCheckCards';

/** What a moment says about the point it scores; the takeover adds the count, the track and the next point. */
export interface VpGain {
  /** What scored: "Tribute", "Colosseum", "Athens". */
  name: string;
  /** How it was earned, in one plain sentence: "You paid 320 Gold." */
  how: string;
  /** Whether it can be lost: "Kept for good. Nobody can take it." or who can take it. */
  keep: string;
  /** Mission trees: the mission that scored; its card shows the painting and the history in place of the next point. */
  mission?: { faction: Faction; text: MissionText; prize?: PrizeText };
}

/** The next point within reach, as a small card on the takeover. */
export interface VpNext {
  /** "Medieval Age card", "Faction goal", "Rival capitals", "World wonders". */
  eyebrow: string;
  /** "1 VP", "2 VP each". */
  worth: string;
  /** "Tribute". */
  title: string;
  /** "Pay 450 Gold." */
  rule: string;
  /** "Ready to pay", "You have 120 of 450 Gold". */
  status: string;
  ready: boolean;
}

export interface VpCard extends VpGain {
  /** VP gained by this moment: 1, 2, or more when a capital falls with a wonder in it. */
  amount: number;
  /** The team's VP once this point is counted, and its target. */
  total: number;
  target: number;
  /** A score game (Blitz): the points one VP adds. */
  scoreVp?: number;
  /** A teammate scored it: the point counts for the team. */
  teammate: string | null;
  /** The public track, with the team's own pieces standing on `total`. */
  track: TrackSpace[];
  /** The viewer's team, whose pieces step along the track. */
  ours: PlayerId[];
  next: VpNext | null;
  /** Other ways still open, in one quiet line. */
  also: string | null;
  /** The team now holds its target: how the game ends from here. */
  hold: string | null;
}

export const KEPT = 'Kept for good. Nobody can take it.';
/** A point that follows a city: whoever holds the city has the points. */
export const heldWith = (place: string) => `Held, not kept. Whoever takes ${place} takes the points.`;
/** A rival's original capital, your own world wonder, or both in one city (more than 1 VP). It says only what you lose:
 *  a capital's founder scores nothing for taking it back, and a wonder's point is its builder's. */
export const ownHeldWith = (place: string, vp = 1) => `Held, not kept. Lose ${place} and you lose ${vp > 1 ? 'both points' : 'the point'}.`;

/** The next point within reach: an Age card ready to pay, else the unpaid card closest to its price, else another way to score. */
export function vpNext(view: PlayerView): { next: VpNext | null; also: string | null } {
  const cards = unpaidCards(view);
  const others = otherLines(view).filter((l) => l.open > 0);
  const card = cards[0];
  const next: VpNext | null = card
    ? { eyebrow: `${card.age} card`, worth: `${card.vp} VP`, title: card.name,
      rule: scoresByItself(card.kind) || !card.price ? card.rule : `Price: ${priceLabel(card.price)}.`, status: cardStatus(view, card), ready: card.ready }
    : others[0] ? { eyebrow: others[0].name, worth: others[0].terms, title: others[0].how, rule: others[0].detail, status: '', ready: false } : null;
  const rest = [
    ...cards.slice(1, 3).map((c) => `${c.name} (${c.age} card, ${c.vp} VP)`),
    ...others.slice(card ? 0 : 1).map((l) => `${l.name.toLowerCase()} (${l.terms})`),
  ];
  return { next, also: rest.length ? `Also open: ${rest.slice(0, 3).join(', ')}.` : null };
}

/** The takeover for one gain. `total` is the team's VP once this gain is counted (several gains in a turn count up). */
export function vpCardFor(view: PlayerView, gain: VpGain, amount: number, total: number, teammate: string | null): VpCard {
  const { track, target } = trackFor(view);
  const ours = view.players.filter((p) => p.team === view.team).map((p) => p.id);
  // The view is the end of the turn; an earlier gain of the same turn shows the team where that gain left it.
  const at = Math.max(0, Math.min(target, total));
  const pieces = track.flatMap((s) => s.pieces.filter((p) => ours.includes(p.id)));
  for (const s of track) s.pieces = s.pieces.filter((p) => !ours.includes(p.id));
  track[at]?.pieces.unshift(...pieces.map((p) => ({ ...p, vp: total })));
  const { next, also } = vpNext(view);
  const standing = view.standings?.find((s) => s.team === view.team);
  const left = standing?.victory_hold ? standing.victory_hold.turns_needed - standing.victory_hold.turns_held : null;
  const you = ours.length > 1 ? 'Your team holds' : 'You hold';
  const hold = total >= target ? (left !== null && left > 0
    ? `${you} ${target} VP. Keep it for ${left} more ${left === 1 ? 'turn' : 'turns'} to win.`
    : `${you} ${target} VP. Keep it to win.`) : null;
  if (gain.mission) return { ...gain, amount, total, target, scoreVp: scoreVpOf(view), teammate, track, ours, next: null, also: null, hold };
  return { ...gain, amount, total, target, scoreVp: scoreVpOf(view), teammate, track, ours, next, also, hold };
}
