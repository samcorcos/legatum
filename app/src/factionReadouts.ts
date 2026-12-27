// A faction's own number that stays in sight beside the treasury: Egypt's Royal Tomb count while the work is on, and
// Switzerland's Reserve. The desktop readouts (ui/FactionGoalProgress.tsx) and the phone's supply-rail plaques
// (mobile/shell/Readouts.tsx) both draw from here, so the two never say different things.
import { factionGoalRule } from './data';
import { goalVpIn } from './missions/model';
import { tombChip, tombShort, type TombStatus } from './goalCities';
import type { PlayerView } from './types';

const number = (n: number) => n.toLocaleString('en-US');

/** What the tomb work stops, in one rule line (the slip's body). */
export const TOMB_RULE = 'None of your cities builds or grows while the work is on. Gold and Science still come in.';
/** Where it is paused, and that pausing keeps the count. */
export const TOMB_PAUSE = 'Pause it from the Victory race. The count is kept.';

export interface TombReadout {
  status: TombStatus;
  /** "6/15", the plaque's figure. */
  chip: string;
  /** "Royal Tomb · 6 of 15 turns", the slip's title. */
  title: string;
  /** How far along, 0 to 100. */
  percent: number;
}

/** Egypt's tomb while the work is on; null otherwise (paused, done, or another people). */
export function tombReadout(view: PlayerView): TombReadout | null {
  const t = view.actions?.tomb;
  if (!t?.working) return null;
  const status: TombStatus = { working: true, turns: t.turns, target: t.target, left: Math.max(0, t.target - t.turns) };
  return { status, chip: tombChip(status), title: tombShort(status), percent: Math.round(100 * status.turns / Math.max(1, status.target)) };
}

export interface HoardReadout {
  value: number;
  target: number;
  /** "Reserve 1,234 / 2,000". */
  label: string;
  /** The Reserve is full: it scores now. */
  held: boolean;
  /** "Keep 2,000 Gold in your treasury", the slip's rule. */
  rule: string;
  vp: number;
}

/** Switzerland's Reserve; null for every other people. `gold` overrides the core's count (the treasury left after this turn's purchases). */
export function hoardReadout(view: PlayerView, gold?: number): HoardReadout | null {
  const p = view.faction_goal;
  const me = view.players.find((x) => x.id === view.me);
  if (!p || me?.faction !== 'Switzerland') return null;
  const value = gold ?? p.value;
  return { value, target: p.target, label: `Reserve ${number(value)} / ${number(p.target)}`, held: value >= p.target, rule: factionGoalRule('Switzerland'), vp: goalVpIn(view, 'Switzerland') };
}
