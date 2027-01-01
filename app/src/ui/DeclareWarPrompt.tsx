import { useGame } from '../store';
import { cancelWarPrompt, declareWarAndAttack } from '../commands';
import { WarPlate } from '../negotiation/WarTables';
import { warPromptTerms } from '../warPlate';

/** The attack-triggered declaration keeps its planned attack when War can start this turn (`warPlate.ts::warPromptTerms`). */
export function DeclareWarPrompt() {
  const prompt = useGame((s) => s.warPrompt);
  const views = useGame((s) => s.views);
  const orders = useGame((s) => s.orders[s.seat]);
  if (!prompt || views?.[prompt.seat] !== prompt.view || prompt.view.finished) return null;
  const { attackText, confirmLabel, allies } = warPromptTerms(prompt, orders);
  return <WarPlate view={prompt.view} team={prompt.team} attackText={attackText} confirmLabel={confirmLabel} allies={allies}
    onClose={cancelWarPrompt} onConfirm={() => declareWarAndAttack(prompt.unit, prompt.target, prompt.team, !!prompt.ranged, !!prompt.air, allies)} />;
}
