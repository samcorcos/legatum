// Ways into the Trade and Diplomacy sections from anywhere on the page: opens the full-screen workspace (`empirePanelShown.ts`) without moving the camera.
import type { TradeItem } from '../quickTrade';
import { useGame } from '../store';
import type { TeamId } from '../types';
import { openPanel, useEmpirePanel } from './empirePanelShown';

/** A material, or Food, in the Trade section. */
export function showGood(kind: TradeItem, side?: 'buy' | 'sell') {
  openPanel('Trade');
  useGame.getState().set({ marketDraft: { kind, ...(side ? { side } : {}) } });
}
/** The list of materials. `side`: the one a material opens on from there. */
export function showTrade(side?: 'buy' | 'sell') {
  openPanel('Trade');
  useGame.getState().set({ marketDraft: null });
  useEmpirePanel.setState({ side });
}
/** An empire in the Diplomacy section, or the list of them. */
export function showEmpire(team: TeamId | null, _stay = false) {
  openPanel('Diplomacy');
  useGame.getState().set({ diplomacyTeam: team });
}
/** The Relations tab of the Diplomacy section: active Wars, Alliances and the full table. */
export function showRelations() {
  showEmpire(null);
  useEmpirePanel.setState({ relations: true });
}
