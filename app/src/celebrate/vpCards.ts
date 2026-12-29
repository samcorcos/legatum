// The victory point takeover's card (`VpTakeover`): every point the viewer's team gains, from any source, is told
// full screen with how it was earned, the new count on the public track, and the next point within reach. A point
// gained without the player noticing is a point she cannot plan around, so this is never folded into "+N more".
import type { MissionText, PrizeText } from '../missions/catalog';
import type { Faction, PlayerId, PlayerView } from '../types';
import { UNMET_NAME, buildVpModel } from '../vpModel';
import { UNKNOWN_EMPIRE, empireOfPlayer, unmetTeam } from '../empires';
import { distance } from '../hex';
import { scoreVpOf } from '../score';
import { playerColor } from '../theme';

export interface TrackPiece { id: PlayerId; faction: Faction; color: string; name: string; isMine: boolean; /** Not met yet: a "?" piece, no crest. */ unmet: boolean; /** Its team's VP and that team's own target, for the piece's hover text. */ vp: number; target: number; /** "6/10", on the last crest of a group whose target isn't yours: the space's number isn't its VP. */ tag?: string }
export interface TrackSpace { vp: number; pieces: TrackPiece[] }

/** What a moment says about the point it scores; the takeover adds the count, the track and the next point. */
export interface VpGain {
  /** What scored: "Queen of Cities", "Athens". */
  name: string;
  /** How it was earned, in one plain sentence: "You took Athens." */
  how: string;
  /** Whether it can be lost: "Kept for good. Nobody can take it." or who can take it. */
  keep: string;
  /** Mission trees: the mission that scored; its card shows the painting and the history in place of the next point. */
  mission?: { faction: Faction; text: MissionText; prize?: PrizeText };
}

/** The next point within reach, as a small card on the takeover. */
export interface VpNext {
  /** "Rival capitals". */
  eyebrow: string;
  /** "1 VP each". */
  worth: string;
  /** "Take a rival’s original capital". */
  title: string;
  /** The nearest one known. */
  rule: string;
}

export interface VpCard extends VpGain {
  /** VP gained by this moment: usually 1. */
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
  /** The team now holds its target: how the game ends from here. */
  hold: string | null;
}

export const KEPT = 'Kept for good. Nobody can take it.';
/** A point that follows a city: whoever holds the city has the points. */
export const heldWith = (place: string) => `Held, not kept. Whoever takes ${place} takes the points.`;
/** A rival's original capital, your own world wonder, or both in one city (more than 1 VP). It says only what you lose:
 *  a capital's founder scores nothing for taking it back, and a wonder's point is its builder's. */
export const ownHeldWith = (place: string, vp = 1) => `Held, not kept. Lose ${place} and you lose ${vp > 1 ? 'both points' : 'the point'}.`;

/**
 * The public score track: spaces 0..target with your target. A target grows with the team's size, so a team with another
 * target stands at its share of it, as its rank goes: beside a pair's 20 spaces, a solo rival at 6 of 10 stands on 12, ahead of
 * the pair at 11, and is tagged "6/10". Only a team at its own target stands on the last space, Win.
 */
export function trackFor(view: PlayerView): { track: TrackSpace[]; target: number } {
  const model = buildVpModel(view);
  const mine = model.rows.find((r) => r.isMine);
  const target = mine?.target ?? model.rows[0]?.target ?? 10;
  const track: TrackSpace[] = Array.from({ length: target + 1 }, (_, vp) => ({ vp, pieces: [] }));
  for (const row of model.rows) {
    const space = track[row.vp >= row.target ? target : Math.max(0, Math.floor((row.vp * target) / row.target))];
    if (!space) continue;
    for (const m of row.members) space.pieces.push({ id: m.id, faction: m.faction, color: playerColor(m.id), name: m.unmet ? UNMET_NAME : empireOfPlayer(view, m.id), isMine: m.isMine, unmet: m.unmet, vp: row.vp, target: row.target });
  }
  for (const { pieces } of track) {
    // Your target's crests first, then each other score as one group with its tag. At 0 every target agrees.
    pieces.sort((a, b) => Number(a.target !== target) - Number(b.target !== target) || a.target - b.target || a.vp - b.vp);
    pieces.forEach((p, i) => {
      const next = pieces[i + 1];
      if (p.target !== target && p.vp > 0 && (next?.vp !== p.vp || next.target !== p.target)) p.tag = `${p.vp}/${p.target}`;
    });
  }
  return { track, target };
}

/** The next rival capital to take (1 VP while you hold it), with the nearest one known; null when none is left. */
export function vpNext(view: PlayerView): VpNext | null {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const held = new Set((view.players.find((p) => p.id === view.me)?.capitals_taken ?? []).map(([id]) => id));
  if (view.players.length - team.size <= held.size) return null;
  const mine = view.cities.filter((c) => c.owner === view.me);
  const near = view.cities
    .filter((c) => c.original_capital && c.original_capital_of != null && !team.has(c.original_capital_of) && !team.has(c.owner) && !held.has(c.id))
    .flatMap((city) => mine.map((m) => ({ city, from: m.name, d: distance(m.pos, city.pos) })))
    .sort((a, b) => a.d - b.d)[0];
  const owner = (id: PlayerId) => unmetTeam(view, view.players.find((p) => p.id === id)?.team ?? -1) ? UNKNOWN_EMPIRE : empireOfPlayer(view, id);
  return { eyebrow: 'Rival capitals', worth: '1 VP each', title: 'Take a rival’s original capital',
    rule: near ? `Nearest known: ${near.city.name} (${owner(near.city.original_capital_of!)}), ${near.d} ${near.d === 1 ? 'tile' : 'tiles'} from your city ${near.from}.`
      : 'No rival capital on your map yet: explore to find them.' };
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
  const standing = view.standings?.find((s) => s.team === view.team);
  const left = standing?.victory_hold ? standing.victory_hold.turns_needed - standing.victory_hold.turns_held : null;
  const you = ours.length > 1 ? 'Your team holds' : 'You hold';
  const hold = total >= target ? (left !== null && left > 0
    ? `${you} ${target} VP. Keep it for ${left} more ${left === 1 ? 'turn' : 'turns'} to win.`
    : `${you} ${target} VP. Keep it to win.`) : null;
  return { ...gain, amount, total, target, scoreVp: scoreVpOf(view), teammate, track, ours, next: gain.mission ? null : vpNext(view), hold };
}
