// World Age cards as the player reads them. Everything here echoes the core's rule (`objectives::Objective`); the app adds no rule.
import type { PlayerView } from './types';

export type CardRule = { kind: string; [field: string]: unknown };

/** One plain line on what a card asks of you: the benefit is always 1 VP, kept for good. */
export function cardHint(kind: string | undefined): string {
  switch (kind) {
    case 'Veterans': return 'Counts promotions your units earn in battle from now on; ones they already have do not count';
    case 'HumbleTheMighty': return 'Counts captures you make from now on; capitals and wonder cities do not count';
    case 'Breach': return 'Captures count after the Age begins. Capitals and wonder cities do not count.';
    default: return '';
  }
}

/** A card's short name for compact places: "Veterans", "Humble the mighty", "Breach", "Dominion". */
export const cardName = (text: string): string => text.split(':')[0];

/** A card's name and its plain ask, for places where the ask is not on screen nearby: "Dominion, hold 4 cities". */
export const cardNameAndAsk = (text: string): string => (text.includes(':') ? `${cardName(text)}, ${text.slice(text.indexOf(':') + 1).trim()}` : text);

/** The meter of a card: current holdings or deeds since the Age began, in words. */
export function cardMeter(objective: CardRule, current: number, target: number): { value: number; target: number; label: string } | null {
  switch (objective.kind) {
    case 'Veterans': return { value: current, target, label: `Promotions earned since the Age began: ${Math.min(current, target)} of ${target}` };
    case 'Breach': return { value: current, target, label: `Walled cities captured since the Age began: ${Math.min(current, target)} of ${target}` };
    case 'HumbleTheMighty': return { value: current, target, label: `Humble the mighty captures since the Age began: ${Math.min(current, target)} of ${target}` };
    case 'Population': return { value: current, target, label: `Population: ${Math.min(current, target)} of ${target}` };
    case 'Cities': return { value: current, target, label: `Cities: ${Math.min(current, target)} of ${target}` };
    case 'Territory': return { value: current, target, label: `Tiles of territory: ${Math.min(current, target)} of ${target}` };
    case 'Buildings': return { value: current, target, label: `Cities with a ${buildingLabel(objective.building)}: ${Math.min(current, target)} of ${target}` };
    default: return null;
  }
}

/** "ResearchLab" -> "Research Lab": the core's building id as words. */
const buildingLabel = (id: unknown): string => String(id ?? 'building').replace(/([a-z])([A-Z])/g, '$1 $2');

/** The turn and card with which you scored an Age (null if you have not). */
export function scoredCard(view: PlayerView, era: number): { turn: number; slot: number } | null {
  const s = view.eras?.find((e) => e.era === era)?.scored_by.find((x) => x.player === view.me);
  return s ? { turn: s.turn, slot: s.slot } : null;
}
