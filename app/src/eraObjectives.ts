// World Age cards as the era-up takeover, the score check and the report read them: each Age's one public card with the
// viewer's own live progress, and "how you win" (the VP sources that make up the target). Everything is read from the
// viewer's PlayerView (`eras`, `objective_progress`) and the VP model; nothing here is a rule. The sidebar card and the
// Pay plate read `ageCards.ts`.
import type { VpModel } from './vpModel';
import { AGE_CARD_VP_TOTAL, TWO_VP_AGE, ageCards, cardVp, priceWords, type AgeCard } from './ageCards';
import { factionObjectiveText } from './data';
import type { Faction, ObjectiveFamily, PlayerView } from './types';

/** One objective of an era, with your progress on it. */
export interface ObjectiveLine {
  slot: number;
  family: ObjectiveFamily;
  /** The core's rule text at today's price, such as "Tribute: pay 320 Gold". */
  text: string;
  current: number;
  target: number;
  /** `current` capped at the target, for a bar. */
  shown: number;
  /** A price you can pay now, or a capture card whose captures are made (that one scores when the turn ends). */
  met: boolean;
  remaining: number;
  /** You scored the era with this objective. */
  scoredHere: boolean;
  kind: string;
  /** The rule behind the text, as the engine serializes it. */
  objective?: { kind: string };
  /** What the card is worth: 1 VP, or 2 VP for the later Ages. */
  vp: number;
  scoredBy: number[];
}

/** `open`: begun, unscored. `scored`: you took its VP. `preview`: no Age has begun yet. */
type EraState = 'open' | 'scored' | 'preview';

export interface EraObjectives {
  /** 1-based, as the core numbers them (2 = Classical). */
  era: number;
  name: string;
  state: EraState;
  lines: ObjectiveLine[];
  /** The slots you have met but not scored yet, nearest first. */
  closest: ObjectiveLine | null;
}

export const FAMILY_LABEL: Record<ObjectiveFamily, string> = { Pay: 'Pay', Fight: 'Fight' };

/** The Age's card with your progress, or null when the Age has not begun. */
export function eraObjectivesFor(view: PlayerView, era: number): EraObjectives | null {
  const ev = view.eras?.find((x) => x.era === era);
  if (!ev) return null;
  const progress = view.objective_progress ?? [];
  const mine = ev.scored_by.find((x) => x.player === view.me);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const lines: ObjectiveLine[] = ev.objectives.map((o) => {
    const p = progress.find((x) => x.era === era && x.slot === o.slot);
    const target = p?.target ?? o.target;
    const current = p?.current ?? 0;
    return {
      slot: o.slot, family: o.family, text: factionObjectiveText(o.text, faction), current, target, shown: Math.min(current, target), met: p?.ready ?? (target > 0 && current >= target),
      remaining: Math.max(0, target - current), scoredHere: mine?.slot === o.slot,
      kind: o.objective.kind,
      objective: o.objective,
      vp: o.vp ?? cardVp(era),
      scoredBy: ev.scored_by.filter((s) => s.slot === o.slot).map((s) => s.player),
    };
  });
  // An Age is open to every empire from the turn it begins.
  const state: EraState = mine ? 'scored' : 'open';
  const open = state === 'open' ? lines.filter((l) => l.target > 0 && l.current > 0) : [];
  const closest = open.sort((a, b) => b.shown / b.target - a.shown / a.target || a.target - b.target)[0] ?? null;
  return { era, name: ev.name, state, lines, closest };
}

/** The sources of VP that make up the target, and your team's count in each. */
export interface HowYouWin {
  /** Your faction and its ink on parchment, for the goal's crest. */
  faction: Faction;
  ink: string;
  vp: number;
  target: number;
  /** Teammates counted in the maxima (a team of two has twice the goals, world wonders and eras to take). */
  members: number;
  parts: { key: 'eras' | 'goal' | 'work'; label: string; title: string; have: number; max: number | null }[];
}

export function howYouWin(model: VpModel): HowYouWin | null {
  const row = model.rows.find((r) => r.isMine);
  if (!row) return null;
  const members = row.members.length;
  const sum = (kind: 'era' | 'goal' | 'work') => row.tokens.filter((t) => t.source.kind === kind).reduce((a, t) => a + t.source.vp, 0);
  const goalVp = Math.max(0, ...row.members.map((m) => m.goal.vp));
  const eraMax = AGE_CARD_VP_TOTAL * members;
  const me = row.members.find((m) => m.isMe) ?? row.members[0];
  // An eliminated empire has no member left to show.
  if (!me) return null;
  return {
    faction: me.faction, ink: me.ink, vp: row.vp, target: row.target, members,
    parts: [
      { key: 'eras', label: 'Ages', title: `World Ages: each Age has one card. Pay its price for 1 VP, or 2 VP from the ${TWO_VP_AGE} on, kept for good (${eraMax} VP available${members > 1 ? ' to your team' : ''})`, have: sum('era'), max: eraMax },
      { key: 'goal', label: 'Faction', title: `Your faction goal: ${goalVp} VP${members > 1 ? ' for each of you' : ''}`, have: sum('goal'), max: goalVp * members },
      { key: 'work', label: 'World wonder', title: 'Each held world wonder gives 2 VP. Each empire may complete one; conquest can hold more.', have: sum('work'), max: null },
    ],
  };
}

/**
 * The cards whose price you can pay as of this turn and could not a turn ago (or that are new this turn and payable at
 * once), for the report. Only the first turn, so the line never repeats.
 */
export function newlyPayable(before: PlayerView | null, after: PlayerView): AgeCard[] {
  const was = before ? ageCards(before) : [];
  return ageCards(after).filter((c) => c.status === 'ready' && was.find((w) => w.era === c.era)?.status !== 'ready');
}

/** "450 Gold for 1 VP": a card's price and its worth, for a report line. */
export const priceForVp = (c: AgeCard): string => `${c.price ? priceWords(c.price) : 'its price'} for ${c.vp} VP`;
