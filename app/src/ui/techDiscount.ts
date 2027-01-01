// Who makes a technology cheaper: only empires an open trade road joins to you (core `economy::tech_teachers`).
import { TECH_DIFFUSION_EDUCATION, TECH_DIFFUSION_MAX, TECH_DIFFUSION_PER_EMPIRE } from '../data';
import { empireOfPlayer, unmetPlayer } from '../empires';
import { pluralName, upperFirst } from '../plural';
import { listEmpires } from '../resources';
import type { PlayerView, TechOption } from '../types';

/**
 * "Athens and Rome make this 40% cheaper. 1 more empire knows it: open a trade road with that empire to save more."
 * Names only the empires that already give a discount, which the price shows anyway. The others are the public count
 * (`known_by`): which of them know it stays unsaid. While any living empire is unmet,
 * the advice says to meet one first, without saying which of them knows it. Null when nobody else knows it.
 */
export function techDiscountText(view: PlayerView, option: TechOption): string | null {
  const from = option.cheaper_from ?? [];
  const rest = option.known_by - from.length;
  const base = Math.min(TECH_DIFFUSION_MAX, from.length * TECH_DIFFUSION_PER_EMPIRE);
  const lines: string[] = [];
  if (from.length) {
    const names = from.map((p) => empireOfPlayer(view, p));
    const percent = base + (view.research.known.includes('Education') ? TECH_DIFFUSION_EDUCATION : 0);
    const who = listEmpires(names);
    const make = names.length > 1 || pluralName(who) ? 'make' : 'makes';
    lines.push(`${upperFirst(who)} ${make} this ${percent}% cheaper.`);
  }
  if (rest > 0 && base < TECH_DIFFUSION_MAX) {
    const who = `${rest} ${from.length ? 'more' : 'other'} ${rest === 1 ? 'empire knows' : 'empires know'} it`;
    const one = rest === 1 ? 'that empire' : 'one of them';
    const unmet = view.players.some((p) => p.alive && unmetPlayer(view, p.id));
    const act = unmet ? `meet ${one} and open a trade road` : `open a trade road with ${one}`;
    lines.push(from.length ? `${who}: ${act} to save more.` : `${who}. ${upperFirst(act)} to make this cheaper.`);
  }
  return lines.length ? lines.join(' ') : null;
}
