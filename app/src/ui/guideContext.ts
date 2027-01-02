import { isNoGoldPlayer } from '../data';
import { isIndustryMode } from '../industry';
import { useGame, type State } from '../store';
import type { Faction, PlayerView, RuleSwitches, TechId, TechUnlock } from '../types';

export interface GuideRulesContext {
  /** True only while an active game is on screen (leaving a game keeps `views` for Resume). */
  inGame: boolean;
  view: PlayerView | undefined;
  industry: boolean;
  faction: Faction | undefined;
  ruleSwitches: RuleSwitches | undefined;
  known: readonly TechId[];
  unlocks: readonly TechUnlock[] | undefined;
  noGold: boolean;
}

const EMPTY_KNOWN: readonly TechId[] = [];

/** Single source of truth for which game's rules the Guide, Reference catalog, and search show. */
export function guideContext(s: Pick<State, 'screen' | 'views' | 'seat'> = useGame.getState()): GuideRulesContext {
  const view = s.screen === 'game' ? s.views?.[s.seat] : undefined;
  if (!view) {
    return { inGame: false, view: undefined, industry: true, faction: undefined, ruleSwitches: undefined, known: EMPTY_KNOWN, unlocks: undefined, noGold: false };
  }
  const faction = view.players?.find((p) => p.id === view.me)?.faction;
  return {
    inGame: true,
    view,
    industry: isIndustryMode(view),
    faction,
    ruleSwitches: view.rule_experiments,
    known: view.research?.known ?? EMPTY_KNOWN,
    unlocks: view.research?.unlocks,
    noGold: view.players ? isNoGoldPlayer(view) : false,
  };
}

/** Reactive hook for Guide views; re-renders only when the active game view or screen changes. */
export function useGuideContext(): GuideRulesContext {
  const screen = useGame((s) => s.screen);
  const view = useGame((s) => (s.screen === 'game' ? s.views?.[s.seat] : undefined));
  if (screen !== 'game' || !view) {
    return { inGame: false, view: undefined, industry: true, faction: undefined, ruleSwitches: undefined, known: EMPTY_KNOWN, unlocks: undefined, noGold: false };
  }
  const faction = view.players?.find((p) => p.id === view.me)?.faction;
  return {
    inGame: true,
    view,
    industry: isIndustryMode(view),
    faction,
    ruleSwitches: view.rule_experiments,
    known: view.research?.known ?? EMPTY_KNOWN,
    unlocks: view.research?.unlocks,
    noGold: view.players ? isNoGoldPlayer(view) : false,
  };
}
