// The travelling scholars of the 3D map (#4757): who brings the technology under research, and by which roads.
import { techName } from './data';
import { empireOfPlayer } from './empires';
import { tileIndex } from './hex';
import { listEmpires } from './resources';
import type { Hex, PlayerView } from './types';

/** The last era, 0-based, whose goods go by horse. His donkey cart would look wrong among the lorries of later ones. */
const LAST_ERA = 4;

export const scholarsOf = (view: PlayerView) => (view.scholars ?? []).filter((s) => s.era <= LAST_ERA);

/** "Knowledge of Writing from the Mongols: 20% cheaper." for a hex on a scholar's road, or null. */
export function scholarLine(view: PlayerView, hex: Hex): string | null {
  const tile = tileIndex(hex, view.width, view.height), tech = view.research?.current;
  const here = scholarsOf(view).filter((s) => s.path.includes(tile));
  if (!tech || !here.length) return null;
  const from = [...new Set(here.map((s) => s.from))], all = view.research.catalog.find((o) => o.tech === tech)?.cheaper_from?.length ?? from.length;
  const line = `Knowledge of ${techName(tech)} from ${listEmpires(from.map((p) => empireOfPlayer(view, p)))}`;
  return all > from.length ? `${line}. ${all} empires together make it ${here[0].percent}% cheaper.` : `${line}: ${here[0].percent}% cheaper.`;
}
