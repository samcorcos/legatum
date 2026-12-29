// A real view with a staged race for UI tests and screenshots. Render-only: your Age and lead, and a rival in the third Age.
import { decadencePercent, decadenceRules } from '../data';
import type { PlayerView, RuleSwitches } from '../types';

export interface RaceOptions {
  /** Your era (1-based). The first rival is in era 3, so the World Age is the later of the two. */
  era?: number;
  /** Overreach: your lead over the average empire in percent (default 0: no decadence), and the first rival's. The rates derive from `data.ts` (and `rules`). */
  lead?: number;
  rivalLead?: number;
  /** Decadence settings a game changes (`view.rule_experiments`). */
  rules?: RuleSwitches;
}

export function withRace(base: PlayerView, o: RaceOptions = {}): PlayerView {
  const view = structuredClone(base);
  view.rule_experiments = { ...view.rule_experiments, ...((o.lead || o.rivalLead) ? { decadence_slope: 45 } : {}), ...o.rules };
  const era = o.era ?? 2;
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  view.world_age = Math.max(era, 3);
  view.players = view.players.map((p) => {
    const pe = p.id === view.me ? era : p.id === rival.id ? 3 : 1;
    const lead = p.id === view.me ? o.lead ?? 0 : p.id === rival.id ? o.rivalLead ?? 0 : 0;
    const rules = decadenceRules(view.rule_experiments);
    return {
      ...p, era: pe, economy: 40, army: 40, advancement: pe * 1000 + 3, power: 100 + lead, lead_percent: lead,
      decadence_percent: decadencePercent(lead, rules),
    };
  });
  return view;
}
