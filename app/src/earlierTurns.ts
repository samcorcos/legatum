// "Load an earlier turn" (local games only): the rules both the desktop dialog (ui/EarlierTurnDialog.tsx) and the phone
// page (mobile/pages/EarlierTurnPage.tsx) follow. The turns this browser kept for one game, newest first, below the turn
// being left; choosing one opens it at its start, and the turns after it are discarded (store.ts rewindTo).
import { AUTOSAVE_SLOTS, listCampaignTurns, readAutosaveText, type AutosaveTurn } from './platform/autosaveStore';
import { endTurn } from './gameOutcome';
import { parseAutosave, useGame } from './store';
import type { PlayerView } from './types';

export { AUTOSAVE_SLOTS, type AutosaveTurn };

/** The kept turns of one game that are earlier than the one being left, newest first. */
export async function earlierTurns(campaign: string, current: number): Promise<AutosaveTurn[]> {
  return (await listCampaignTurns(campaign)).filter((t) => t.turn < current);
}

/** The turn being left, and where choosing one leads. A finished game names the turn it ended on, as its end plate does (the view has moved to the next). */
export const leavingTurn = (view: PlayerView | undefined, current: number): string =>
  view?.finished && !view.continued_after_victory ? `This game ended on turn ${endTurn(view)}. It opens at the start of the turn you choose.`
    : `You are on turn ${current}. The game opens at the start of the turn you choose.`;

/** Orders are given for the turn being left: going back loses them (every seat's, on a shared screen). */
export const ordersGiven = (s: { orders: readonly (readonly unknown[])[] }): boolean => s.orders.some((list) => list.length > 0);

/** Which turns are played again, and that what was done in them, and any orders given this turn (`orders`), is lost. */
export function earlierTurnForecast(pick: number, current: number, orders: boolean): string {
  const last = current - 1;
  if (pick === last) return orders ? `Turn ${pick} is played again. What you did in it, and your orders this turn, are lost.`
    : `Turn ${pick} is played again. What you did in it is lost.`;
  const turns = `Turns ${pick} ${last - pick === 1 ? 'and' : 'to'} ${last}`;
  return orders ? `${turns} are played again. What you did in them, and your orders this turn, are lost.`
    : `${turns} are played again. What you did in them is lost.`;
}

/** How long ago a turn was saved: "just now", "12 min ago", "3 hours ago", then the day ("16 Dec"). */
export function savedAgo(iso: string, now: Date = new Date()): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return '';
  const min = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (min < 1) return 'just now';
  if (min < 60) return `${min} min ago`;
  const hours = Math.floor(min / 60);
  if (hours < 24) return `${hours} ${hours === 1 ? 'hour' : 'hours'} ago`;
  return at.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}

/** What the list says when nothing earlier is kept. */
export const NO_EARLIER_TURN = `No earlier turn is saved yet. The game keeps the last ${AUTOSAVE_SLOTS} turns.`;

/**
 * Open a kept turn at its start. `problem` is the line to show when the save could not be read; a failed rewind
 * reports through the store's own error (no line here).
 */
export async function openEarlierTurn(campaign: string, pick: AutosaveTurn): Promise<{ ok: boolean; problem: string | null }> {
  const save = parseAutosave(await readAutosaveText(pick.id));
  if (!save) return { ok: false, problem: `Turn ${pick.turn} could not be opened. Choose another turn.` };
  await useGame.getState().rewindTo(campaign, save);
  return { ok: !useGame.getState().error, problem: null };
}
