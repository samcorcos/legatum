import { feel } from './feel';
import type { ShortPayment } from './peacePayments';
import { useGame } from './store';
import { openResourceChip } from './ui/ResourceReason';

/** The empire that is paid reads the peace terms; the one that pays sees its stock of the resource. */
export function openShortPayment(p: ShortPayment) {
  if (p.paying) openResourceChip(p.resource);
  else useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'inbox', diplomacyTeam: p.team ?? null, reportOpen: false, techOpen: false });
  feel.select();
}
