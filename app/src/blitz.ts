// A test switch for a short game (issue 2188), not a game mode: `?blitz=1` in the page address makes the solo lobby
// start a 40-turn game on a Small map with three extra Settlers and research at a third of the price. It is read once
// per page load, is not stored, and nothing in the lobby offers it. A game started without it is unchanged, and a
// saved game keeps the setup it was started with.
import type { GameSetup } from './types';

export const BLITZ = { turnLimit: 40, mapSize: 'Small', startSettlers: 3, techCostPercent: 33 } as const;

let on: boolean | null = null;
export function blitzOn(): boolean {
  return on ??= typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('blitz') === '1';
}

export function blitzSetup(setup: GameSetup): GameSetup {
  return { ...setup, turn_limit: BLITZ.turnLimit,
    rule_experiments: { ...setup.rule_experiments, start_settlers: BLITZ.startSettlers, tech_cost_percent: BLITZ.techCostPercent } };
}
