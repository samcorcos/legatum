// Ways into the Trade and Diplomacy sections from anywhere on the page: in the Empire view, or in the panel beside the map (`empirePanelShown.ts`).
import type { TradeItem } from '../quickTrade';
import { useGame } from '../store';
import type { TeamId } from '../types';
import { openPanel, useEmpirePanel } from './empirePanelShown';

/** Each opens its section and returns true, or returns false where there is no such section: in God view, and in a page without the Empire view. The old window opens then. */

/** A material, or Food, in the Trade section. */
export function showGood(kind: TradeItem, side?: 'buy' | 'sell'): boolean {
  if (!openPanel('Trade')) return false;
  useGame.getState().set({ marketDraft: { kind, ...(side ? { side } : {}) } });
  return true;
}
/** The list of materials. `side`: the one a material opens on from there. */
export function showTrade(side?: 'buy' | 'sell'): boolean {
  if (!openPanel('Trade')) return false;
  useGame.getState().set({ marketDraft: null });
  useEmpirePanel.setState({ side });
  return true;
}
/** An empire in the Diplomacy section, or the list of them. */
export function showEmpire(team: TeamId | null): boolean {
  if (!openPanel('Diplomacy')) return false;
  useGame.getState().set({ diplomacyTeam: team });
  return true;
}
/** The wars and Alliances between all empires, at the foot of that list. */
export function showRelations(): boolean {
  if (!showEmpire(null)) return false;
  useEmpirePanel.setState({ relations: true });
  return true;
}
