// A great deed's one-time action as the sidebar shows it: which action the viewer's faction has, whether it can be
// ordered, the row that offers it and the confirm that orders it. Drawn in ui/GoalActions.tsx (the
// sidebar's row and GoalActionDialog).
// No markup and no store here: every number comes from the view, the wording of the deed from `GREAT_DEED`.
import { greatDeedOpen, missionsLaid } from './missions/model';
import { GREAT_DEED, greatDeed, itemName } from './data';
import { empireIfMet } from './empires';
import { pendingAction, pendingRetire, retireEntry, setAction } from './goalActions';
import { tombBlockerPhrase } from './goalCities';
import { isOccupied } from './limitedWars';
import { clearUnitOrder } from './orders';
import { empireHolds } from './resources';
import type { GoalCityView, Hex, Order, PlayerView, UnitId } from './types';

export type GoalKind = 'Broadcast' | 'CallTheWild' | 'Tomb';
/** What the confirm weighs (the store's `goalDialog`). */
type GoalDialog = 'Broadcast' | 'CallTheWild' | 'RetireVeteran' | 'Tomb' | 'TombPause';

/** Which of the viewer's goal actions exists (the faction's) and whether it can be ordered, with its mission begun this turn too. */
export function goalActionState(standing: PlayerView, orders: readonly Order[]): { kind: GoalKind; blocker: string | null; ordered: boolean } | null {
  const view = missionsLaid(standing, orders);
  if (!greatDeedOpen(view)) return null;
  const broadcast = view.actions?.broadcast, wild = view.actions?.wild, tomb = view.actions?.tomb;
  const kind: GoalKind | null = broadcast ? 'Broadcast' : wild ? 'CallTheWild' : tomb ? 'Tomb' : null;
  if (!kind) return null;
  const blocker = (broadcast ?? wild ?? tomb)?.blocker ?? null;
  return { kind, blocker, ordered: !!pendingAction(orders, kind) };
}

/** The confirm an action opens: the Royal Tomb is one action, built and paused. */
export const goalDialogFor = (view: PlayerView, kind: GoalKind): Exclude<GoalDialog, 'RetireVeteran'> =>
  kind === 'Tomb' ? (view.actions?.tomb?.working ? 'TombPause' : 'Tomb') : kind;

/** Whether the confirm still has something to order (the view moved on: the action was taken, or the veteran is gone). */
export function goalDialogAvailable(view: PlayerView, dialog: GoalDialog, unit: UnitId | null): boolean {
  if (view.finished) return false;
  const a = view.actions;
  switch (dialog) {
    case 'Broadcast': return !!a?.broadcast;
    case 'CallTheWild': return !!a?.wild;
    case 'RetireVeteran': return unit !== null && !!retireEntry(view, unit);
    case 'Tomb': return !!a?.tomb && !a.tomb.working;
    case 'TombPause': return !!a?.tomb?.working;
  }
}

/** Why the confirm's button is off, from the core (null when it can be ordered). */
export function goalDialogBlocker(view: PlayerView, dialog: GoalDialog, unit: UnitId | null): string | null {
  const a = view.actions;
  switch (dialog) {
    case 'Broadcast': return a?.broadcast?.blocker ?? null;
    case 'CallTheWild': return a?.wild?.blocker ?? null;
    case 'Tomb': case 'TombPause': return a?.tomb?.blocker ?? null;
    case 'RetireVeteran': return (unit !== null ? retireEntry(view, unit)?.blocker : null) ?? null;
  }
}

/** The confirm's question. */
export function goalDialogHeading(view: PlayerView, dialog: GoalDialog): string {
  const resume = dialog === 'Tomb' && (view.actions?.tomb?.turns ?? 0) > 0;
  switch (dialog) {
    case 'Tomb': return resume ? 'Resume the Royal Tomb?' : 'Build the Royal Tomb?';
    case 'TombPause': return 'Pause the Royal Tomb?';
    case 'Broadcast': return 'Share the Learning?';
    case 'CallTheWild': return 'Raise the Warbands?';
    case 'RetireVeteran': return 'Retire this veteran?';
  }
}

/** The confirm's button: what it orders. */
export function goalDialogButton(view: PlayerView, dialog: GoalDialog): string {
  switch (dialog) {
    case 'Tomb': return (view.actions?.tomb?.turns ?? 0) > 0 ? 'Resume the Royal Tomb' : 'Build the Royal Tomb';
    case 'TombPause': return 'Pause the Royal Tomb';
    case 'RetireVeteran': return GREAT_DEED.Sparta.unitAction;
    case 'Broadcast': return GREAT_DEED.Athens.action;
    case 'CallTheWild': return GREAT_DEED.Celts.action;
  }
}

/** What confirming orders, and the line the decision notice shows for it (`answerDecision`). */
export function goalDialogOrder(view: PlayerView, dialog: GoalDialog, unit: UnitId | null): { message: string; edit: (orders: Order[]) => Order[] } | null {
  if (dialog === 'RetireVeteran') {
    if (unit === null) return null;
    const retiree = view.units.find((u) => u.id === unit);
    const faction = view.players.find((p) => p.id === view.me)?.faction;
    const name = retiree ? itemName({ kind: 'Unit', unit: retiree.kind }, faction) : 'veteran';
    return { message: `${name} is ordered to retire: it happens when the turn ends`, edit: (o) => setAction(clearUnitOrder(o, unit), { action: 'RetireVeteran', unit }) };
  }
  if (dialog === 'Tomb' || dialog === 'TombPause') {
    return { message: dialog === 'Tomb' ? 'Work on the Royal Tomb is ordered: it starts when the turn ends' : 'The pause is ordered: your cities build and grow again when the turn ends',
      edit: (o) => setAction(o, { action: 'Tomb', build: dialog === 'Tomb' }) };
  }
  const message = dialog === 'Broadcast' ? 'Share the Learning is ordered: it goes out when the turn ends' : 'Raise the Warbands is ordered: camps rise when the turn ends';
  return { message, edit: (o) => setAction(o, { action: dialog }) };
}

/** Egypt's standing tomb: whether it counts, and who has it. One in a city your army only occupies waits for a Peace. */
export function standingTomb(view: PlayerView, tomb: GoalCityView): { held: boolean; line: string } {
  if (tomb.holder !== view.me) return { held: false, line: `${empireHolds([empireIfMet(view, tomb.holder)])} it in ${tomb.name}. Retake the city.` };
  const occupied = view.cities.some((c) => c.id === tomb.city && isOccupied(c));
  return { held: !occupied, line: occupied ? `${tomb.name} is occupied: keep it in a Peace first.` : `It stands in ${tomb.name}` };
}

/** The row that offers the action: what it is, whether it can be taken, and its progress. */
export type GoalRow =
  | { type: 'action'; kind: GoalKind; dialog: Exclude<GoalDialog, 'RetireVeteran'>; icon: string; goalName: string; label: string; ordered: boolean; why: string | null; progress: string | null }
  | { type: 'standing'; icon: string; goalName: string; held: boolean; line: string; at: Hex }
  | { type: 'retire'; icon: string; goalName: string; unit: UnitId | null; again: boolean; retired: number; target: number; why: string | null };

export function goalRow(standing: PlayerView, orders: readonly Order[]): GoalRow | null {
  const view = missionsLaid(standing, orders);
  const me = view.players.find((p) => p.id === view.me);
  const goal = me && greatDeed(me.faction);
  if (!goal || view.finished || !me.alive || !greatDeedOpen(view)) return null;
  const st = goalActionState(view, orders);
  if (!st) {
    const r = view.actions?.retire;
    if (!r) return null;
    const free = r.veterans.filter((v) => !v.blocker && !pendingRetire(orders, v.unit));
    const ordered = r.veterans.filter((v) => pendingRetire(orders, v.unit)).length;
    const why = free.length ? null : r.veterans.some((v) => !v.blocker) ? 'Every ready veteran is already retiring with honour this turn.'
      : r.veterans[0]?.blocker ?? (r.shrines.length ? `Promote a veteran to level ${r.level} and move it to an Agoge city.` : 'Build an Agoge and promote a veteran.');
    return { type: 'retire', icon: goal.icon, goalName: goal.name, unit: free[0]?.unit ?? null, again: ordered > 0, retired: r.retired, target: r.target, why };
  }
  const tomb = view.actions?.tomb, wild = view.actions?.wild;
  const tombCity: GoalCityView | undefined = st.kind === 'Tomb' && tomb?.tomb != null ? (view.royal_tombs ?? []).find((g) => g.of === view.me) : undefined;
  if (tombCity) {
    return { type: 'standing', icon: goal.icon, goalName: goal.name, at: tombCity.at, ...standingTomb(view, tombCity) };
  }
  const why = st.blocker && !st.ordered ? (st.kind === 'Tomb' ? tombBlockerPhrase(st.blocker) : st.blocker) : null;
  const label = st.kind === 'Tomb' && tomb?.working ? 'Pause the Royal Tomb' : st.kind === 'Tomb' && (tomb?.turns ?? 0) > 0 ? 'Resume the Royal Tomb' : goal.action ?? '';
  const dialog = goalDialogFor(view, st.kind);
  const progress = st.kind === 'Tomb' ? view.faction_goal?.label ?? null
    : wild ? `${wild.with_camp} of ${wild.cities} ${wild.cities === 1 ? 'city has' : 'cities have'} a wild camp in ${wild.cities === 1 ? 'its' : 'their'} territory.` : null;
  return { type: 'action', kind: st.kind, dialog, icon: goal.icon, goalName: goal.name, label, ordered: st.ordered, why, progress };
}
