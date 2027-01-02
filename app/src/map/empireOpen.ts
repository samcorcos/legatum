// Ways into the Trade and Diplomacy sections from anywhere on the page: in the Empire view, or in the panel beside the map (`empirePanelShown.ts`).
import type { TradeItem } from '../quickTrade';
import { useGame } from '../store';
import type { TeamId } from '../types';
import { openPanel, openSection, useEmpirePanel } from './empirePanelShown';

/** A material, or Food, in the Trade section. `opts.quiet`: open without moving keyboard focus (proactive advisor Trade tip). */
export function showGood(kind: TradeItem, side?: 'buy' | 'sell', amount?: number, opts?: { quiet?: boolean }) {
  openPanel('Trade', opts);
  useGame.getState().set({ marketDraft: { kind, ...(side ? { side } : {}), ...(amount !== undefined ? { amount } : {}), ...(opts?.quiet ? { quiet: true } : {}) } });
}
/** The list of materials. `side`: the one a material opens on from there. */
export function showTrade(side?: 'buy' | 'sell') {
  openPanel('Trade');
  useGame.getState().set({ marketDraft: null });
  useEmpirePanel.setState({ side });
}
/** An empire in the Diplomacy section, or the list of them. `stay`: switch inside an already-open panel without zooming out. */
export function showEmpire(team: TeamId | null, stay = false) {
  if (stay && useEmpirePanel.getState().beside) openSection('Diplomacy'); else openPanel('Diplomacy');
  useGame.getState().set({ diplomacyTeam: team });
}
/** The Relations tab of the Diplomacy section: active Wars, Alliances and the full table. */
export function showRelations() {
  showEmpire(null);
  useEmpirePanel.setState({ relations: true });
}
