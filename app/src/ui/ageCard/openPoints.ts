// The one call for VP on offer (issue 2107): the leading source's Pay plate, or its faction act's dialog.
import { goalDecisionText } from '../../goalDecision';
import type { PointSource } from '../../pointsAvailable';
import { useGame } from '../../store';
import { useAgePay } from './payDialog';

export function openPoints(lead: PointSource): void {
  if (lead.kind === 'age') { useAgePay.getState().open(lead.card.era); return; }
  const t = goalDecisionText(lead.action, lead.vp);
  useGame.getState().openDecision({ kind: 'goal', action: lead.action, title: t.title, line: t.line, label: `${t.title}: ${t.line}` });
}
