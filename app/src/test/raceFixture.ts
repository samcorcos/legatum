// A real view with a staged race for UI tests and screenshots. Render-only: your Age, and a rival in the third Age.
import type { PlayerView } from '../types';

export interface RaceOptions {
  /** Your era (1-based). The first rival is in era 3, so the World Age is the later of the two. */
  era?: number;
}

export function withRace(base: PlayerView, o: RaceOptions = {}): PlayerView {
  const view = structuredClone(base);
  const era = o.era ?? 2;
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  view.world_age = Math.max(era, 3);
  view.players = view.players.map((p) => {
    const pe = p.id === view.me ? era : p.id === rival.id ? 3 : 1;
    return { ...p, era: pe, economy: 40, army: 40, advancement: pe * 1000 + 3, power: 100, lead_percent: 0 };
  });
  return view;
}
