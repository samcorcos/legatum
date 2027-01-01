// Ways into the Trade and Diplomacy sections of the Empire view from anywhere on the page.
import type { TradeItem } from '../quickTrade';
import { useGame } from '../store';
import type { TeamId } from '../types';
import { closeTips } from '../ui/Tip';
import { openSection, useEmpirePanel } from './empirePanelShown';

/** Closes what would lie over the panel: the pinned breakdown the link stood in, and any window. */
const CLEAR = { diplomacyOpen: false, citiesOpen: false, vpExpanded: false, reportOpen: false, techOpen: false };

/** Opens a material, or Food, in the Trade section. False while the panel is not on the screen: the World market window opens then. */
export function showGood(kind: TradeItem, side?: 'buy' | 'sell'): boolean {
  if (!useEmpirePanel.getState().shown) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, marketDraft: { kind, ...(side ? { side } : {}) } });
  openSection('Trade');
  return true;
}
/** Opens the list of materials. False while the panel is not on the screen. */
export function showTrade(): boolean {
  if (!useEmpirePanel.getState().shown) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, marketDraft: null });
  openSection('Trade');
  return true;
}
/** Opens an empire in the Diplomacy section, or the list of them. False while the panel is not on the screen. */
export function showEmpire(team: TeamId | null): boolean {
  if (!useEmpirePanel.getState().shown) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, diplomacyTeam: team });
  openSection('Diplomacy');
  return true;
}
