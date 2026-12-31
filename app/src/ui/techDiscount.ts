// Who makes a technology cheaper: only empires an open trade road joins to you (core `economy::tech_teachers`).
import { TECH_DIFFUSION_EDUCATION, TECH_DIFFUSION_MAX, TECH_DIFFUSION_PER_EMPIRE } from '../data';
import { empireOfPlayer } from '../empires';
import { pluralName, upperFirst } from '../plural';
import { listEmpires } from '../resources';
import type { PlayerView, TechOption } from '../types';

/**
 * "Athens and Rome know it: 20% cheaper. 1 more empire knows it. An open trade road to it would make this cheaper still."
 * Names only the empires that already give a discount, which the price shows anyway. The others are the public count
 * (`known_by`): which of them know it stays unsaid. Null when nobody else knows it.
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
    const know = names.length > 1 || pluralName(who) ? 'know' : 'knows';
    lines.push(`${upperFirst(who)} ${know} it: ${percent}% cheaper.`);
  }
  if (rest > 0 && base < TECH_DIFFUSION_MAX) {
    const who = `${rest} ${from.length ? 'more' : 'other'} ${rest === 1 ? 'empire knows' : 'empires know'} it`;
    lines.push(`${who}. An open trade road to ${rest === 1 ? 'it' : 'one'} would make this ${from.length ? 'cheaper still' : 'cheaper'}.`);
  }
  return lines.length ? lines.join(' ') : null;
}
