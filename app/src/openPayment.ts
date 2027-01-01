import { feel } from './feel';
import type { ShortPayment } from './peacePayments';
import { showEmpire } from './map/empireOpen';
import { useGame } from './store';
import { openResourceChip } from './ui/ResourceReason';

/** The empire that is paid reads the peace terms; the one that pays sees its stock of the resource. Gold has no stock to open. */
export function openShortPayment(p: ShortPayment) {
  if (p.paying && p.good !== 'Gold') openResourceChip(p.good);
  else if (!showEmpire(p.team ?? null)) useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'inbox', diplomacyTeam: p.team ?? null, reportOpen: false, techOpen: false });
  feel.select();
}
