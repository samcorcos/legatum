// The questions this player asked, kept on this device under the game's id until its record is uploaded
// (gameUpload.ts): what many players ask at the same point is what the game should teach better there (#4575).
// They are never part of a save or an exported game.
import { localGet, localSet, safeRemoveItem } from './storage';

/** One question. Picked from the list: its `id`, and for the advisor's own advice what kind (`about`). Typed, only from
 *  a player who agreed to that: its `text`, what became of it, and the `reply` they read, so we can see whether Claude's answers make sense. */
export type Asked = { turn: number; ts: string } & (
  | { id: string; about?: string }
  | { text: string; answer: 'claude' | 'unknown' | 'failed' | 'card'; reply?: string });
type NoTime<T> = T extends unknown ? Omit<T, 'ts'> : never;

const STORED_AS = 'legatum.asked.v1';
const MAX_GAMES = 10;
export const MAX_ASKED = 200;

function games(): [string, Asked[]][] {
  try {
    const kept = JSON.parse(localGet(STORED_AS) ?? '[]') as [string, Asked[]][];
    return Array.isArray(kept) ? kept.filter((g) => Array.isArray(g) && typeof g[0] === 'string' && Array.isArray(g[1])) : [];
  } catch { return []; }
}

export const askedIn = (game: string): Asked[] => games().find(([id]) => id === game)?.[1] ?? [];

export function noteAsked(game: string | null, asked: NoTime<Asked>) {
  if (!game) return;
  const before = askedIn(game);
  if (before.length >= MAX_ASKED) return;
  localSet(STORED_AS, JSON.stringify([...games().filter(([id]) => id !== game), [game, [...before, { ...asked, ts: new Date().toISOString() }]]].slice(-MAX_GAMES)));
}

/** The player took their yes back: their own words, and the replies to them, leave this device, and so the next upload of each game. */
export function forgetTyped() {
  const kept = games().map(([id, list]) => [id, list.filter((a) => !('text' in a))]);
  // Storage that refuses the shorter list still lets the whole of it go.
  if (!localSet(STORED_AS, JSON.stringify(kept)).ok) safeRemoveItem('local', STORED_AS);
}
