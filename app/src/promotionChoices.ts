// Which veteran promotions wait to be chosen, and what a chooser says about one. Shared by the desktop promotion card
// (ui/PromotionModal.tsx) and the phone's promotion tray (mobile/trays/PromotionTray.tsx), so they never disagree.
import { pendingPromoteOrder } from './orders';
import { MAX_UNIT_NAME_CHARS, MAX_VETERAN_TIERS } from './promotion';
import type { Order, PlayerView, UnitKind, VeteranPerk } from './types';

/** A unit or a based aircraft with a promotion ready. */
export interface Promotable {
  id: number; owner: number; kind: UnitKind; military: boolean; air: boolean;
  promotions?: VeteranPerk[]; promotion_choices?: [VeteranPerk, VeteranPerk] | null; name?: string | null;
  /** Set on a unit held in a captured city (occupation lock): it takes its perk, but no other turn's action. */
  occupation_lock?: number | null;
}

/** Own land units, then based aircraft (their own air ladder), each in id order: the order of This turn (`turnFlow.ts`),
 * so the prompt it names first is the one a chooser shows first. A unit whose perk is already queued is not listed. */
export function readyPromotions(view: PlayerView, orders: Order[]): Promotable[] {
  const ready = (u: { owner: number; id: number; promotion_choices?: [VeteranPerk, VeteranPerk] | null }) =>
    u.owner === view.me && u.promotion_choices != null && !pendingPromoteOrder(orders, u.id);
  const byId = (a: { id: number }, b: { id: number }) => a.id - b.id;
  return [
    ...view.units.filter(ready).sort(byId).map((u): Promotable => ({ ...u, air: false })),
    ...(view.aircraft ?? []).filter(ready).sort(byId).map((a): Promotable => ({ ...a, military: true, air: true })),
  ];
}

/** Which promotion this is: 1 for the first perk, up to `MAX_VETERAN_TIERS`. */
export function promotionTier(unit: Pick<Promotable, 'promotions'>): number {
  return (unit.promotions?.length ?? 0) + 1;
}

/** The last veteran perk also earns an unnamed unit its name, drawn from its battle record when the turn ends
 * (core `battle_record::earned_name`); the naming ceremony announces it next turn. */
export function promotionNamesUnit(unit: Pick<Promotable, 'promotions' | 'name'>): boolean {
  return !unit.name && promotionTier(unit) === MAX_VETERAN_TIERS;
}

/** Whether a chooser stands open for the turn: it opens by itself until put off this turn, and a Promote button reopens it. */
export function promotionOffered(asked: boolean, dismissedTurn: number | undefined, turn: number): boolean {
  return asked || dismissedTurn !== turn;
}

/** The quiet line under a phone chooser's title, one line at 320 px: it costs nothing, and what the perk then does
 * (the native app's `promotion_note` reads the same). */
export function promotionNote(unit: Pick<Promotable, 'promotions' | 'name' | 'air' | 'occupation_lock'>): string {
  const free = unit.occupation_lock != null ? 'Free' : `Free: it still ${unit.air ? 'flies' : 'acts'}`;
  if (promotionNamesUnit(unit)) return `${free}, and earns a name.`;
  return `${free}. Kept when it upgrades.`;
}

/** A veteran's new name as the player typed it, with spaces trimmed and runs of spaces closed up (plain text only). */
export function cleanUnitName(raw: string): string {
  return raw.trim().replace(/\s+/g, ' ');
}

/** Characters in a name's longest word: a narrow heading sizes itself so that word stays on one line. */
export function longestWord(name: string): number {
  return Math.max(1, ...name.split(/\s+/).map((w) => Array.from(w).length));
}

/** Whether a cleaned name is one a veteran can take: not empty and at most `MAX_UNIT_NAME_CHARS` characters
 * (counted as the player sees them, so an accented letter or an emoji counts once). */
export function unitNameFits(name: string): boolean {
  const n = Array.from(name).length;
  return n > 0 && n <= MAX_UNIT_NAME_CHARS;
}

/** Whether a draft may grow to `next` while typing: deleting is always allowed, adding only while the clean name fits. */
export function unitNameDraftOk(draft: string, next: string): boolean {
  return next.length < draft.length || Array.from(cleanUnitName(next)).length <= MAX_UNIT_NAME_CHARS;
}
