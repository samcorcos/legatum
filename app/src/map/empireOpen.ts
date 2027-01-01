// Ways into the Trade and Diplomacy sections of the Empire view from anywhere on the page.
import { empireOpenIn } from '../empireUnlock';
import type { TradeItem } from '../quickTrade';
import { isGodView, useGame } from '../store';
import type { TeamId } from '../types';
import { closeTips } from '../ui/Tip';
import { openSection, useEmpirePanel } from './empirePanelShown';

/** Closes what would lie over the panel: the pinned breakdown the link stood in, and any window. */
const CLEAR = { diplomacyOpen: false, citiesOpen: false, vpExpanded: false, reportOpen: false, techOpen: false };

/** Whether the panel is on the screen with these sections: in God view it has neither. A game gone back to before the view opened has
 *  none, even in the moment before the map has put it away (`empireUnlock.ts`). */
const open = () => { const s = useGame.getState(); return useEmpirePanel.getState().shown && empireOpenIn(s) && !isGodView(s); };

/** Opens a material, or Food, in the Trade section. False while the panel is not on the screen: the World market window opens then. */
export function showGood(kind: TradeItem, side?: 'buy' | 'sell'): boolean {
  if (!open()) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, marketDraft: { kind, ...(side ? { side } : {}) } });
  openSection('Trade');
  return true;
}
/** Opens the list of materials. False while the panel is not on the screen. */
export function showTrade(): boolean {
  if (!open()) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, marketDraft: null });
  openSection('Trade');
  return true;
}
/** Opens an empire in the Diplomacy section, or the list of them. False while the panel is not on the screen. */
export function showEmpire(team: TeamId | null): boolean {
  if (!open()) return false;
  closeTips();
  useGame.getState().set({ ...CLEAR, diplomacyTeam: team });
  openSection('Diplomacy');
  return true;
}
