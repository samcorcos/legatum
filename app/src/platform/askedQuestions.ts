// The questions this player asked, kept on this device under the game's id until its record is uploaded
// (gameUpload.ts): what many players ask at the same point is what the game should teach better there (#4575).
// They are never part of a save or an exported game. The player's yes or no to keeping typed ones is stored here too,
// so that an upload can check it as it is sent.
import { localGet, localSet, safeRemoveItem } from './storage';

/** One question. Picked from the list: its `id`, and for the advisor's own advice what kind (`about`). Typed, only from
 *  a player who agreed to that: its `text`, what became of it, and the `reply` that came back, so we can see whether Claude's answers make sense. */
export type Asked = { turn: number; ts: string } & (
  | { id: string; about?: string }
  | { text: string; answer: 'claude' | 'unknown' | 'failed' | 'card'; reply?: string });
type NoTime<T> = T extends unknown ? Omit<T, 'ts'> : never;

export const CHOICE = 'legatum.askClaude';
/** An `on` was a yes to solo games only, without the chat, and a `chat` was one to questions that nobody keeps: they no longer count, so those players are asked once more. */
export const YES = 'kept';
/** A no that this browser has not stored. It counts all the same while the page is open, until it is stored or the player says yes here. */
let refused = false;

/** The player's choice about Claude, which covers keeping what they type. Null until they have made one. */
export function savedChoice(): boolean | null {
  if (forgetUpTo) games();
  if (refused) {
    // Full storage may refuse the no but still let the old yes go.
    if (localSet(CHOICE, 'off').ok) refused = false; else safeRemoveItem('local', CHOICE);
    return false;
  }
  const kept = localGet(CHOICE);
  return kept === YES ? true : kept === 'off' ? false : null;
}

/** Whether the browser stored it. A no holds either way. A new yes covers no words from before it, so those must be gone first: an earlier visit may have left them. */
export function saveChoice(on: boolean): boolean {
  if (!on || !savedChoice()) forgetTyped();
  if (on && forgetUpTo) return false;
  refused = !on;
  if (on) localSet(CHOICE, YES);
  return savedChoice() === on && !noWaits();
}
/** Whether a no, or the removal of the words it takes back, is not stored yet. */
export const noWaits = () => refused || forgetUpTo !== '';

const STORED_AS = 'legatum.asked.v1';
const MAX_GAMES = 10;
export const MAX_ASKED = 200;
/** Typed questions up to this time are to go, and this browser has not let them yet. */
let forgetUpTo = '';

const isAsked = (a: unknown): a is Asked => {
  const q = a as Partial<Record<'turn' | 'ts' | 'id' | 'text', unknown>> | null;
  return !!q && typeof q === 'object' && typeof q.turn === 'number' && typeof q.ts === 'string' && (typeof q.id === 'string' || typeof q.text === 'string');
};

function stored(): [string, Asked[]][] {
  try {
    const kept = JSON.parse(localGet(STORED_AS) ?? '[]') as unknown;
    return Array.isArray(kept) ? kept.filter((g) => Array.isArray(g) && typeof g[0] === 'string' && Array.isArray(g[1])).map(([id, list]) => [id, list.filter(isAsked)]) : [];
  } catch { return []; }
}

function games(): [string, Asked[]][] {
  if (!forgetUpTo) return stored();
  const left = stored().map(([id, list]): [string, Asked[]] => [id, list.filter((a) => !('text' in a) || a.ts > forgetUpTo)]);
  // Storage that refuses the shorter list still lets the whole of it go.
  if (localSet(STORED_AS, JSON.stringify(left)).ok || safeRemoveItem('local', STORED_AS)) forgetUpTo = '';
  return left;
}

/** What may be uploaded for this game now: typed words only under a yes that still stands. */
export function askedIn(game: string): Asked[] {
  const list = games().find(([id]) => id === game)?.[1] ?? [];
  return savedChoice() ? list : list.filter((a) => !('text' in a));
}

export function noteAsked(game: string | null, asked: NoTime<Asked>) {
  if (!game) return;
  const before = askedIn(game);
  if (before.length >= MAX_ASKED) return;
  localSet(STORED_AS, JSON.stringify([...games().filter(([id]) => id !== game), [game, [...before, { ...asked, ts: new Date().toISOString() }]]].slice(-MAX_GAMES)));
}

/** The player took their yes back: their own words, and the replies to them, leave this device, and so the next upload of each game. */
export function forgetTyped() {
  forgetUpTo = new Date().toISOString();
  games();
}
