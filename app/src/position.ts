// How a team's strength weighs its conquest points: core `position.rs`, which decides. The table needs the forecast while
// the player picks cities, so the same sums are here; `crates/core/tests/fixtures/position-cases.json` holds both to the same answers.
import type { PlayerId, Position, Standing, TeamId } from './types';

const LEAST = 25, MOST = 150;
/** Conquest points are kept in hundredths. */
export const pointsText = (points: number): string => String(points / 100);
export const weighed = (points: number, weight: number): number => Math.trunc((points * weight) / 100);

/** `rows` once each city has moved from its owner to the next, or is gone (`null`). An empire without a city is out of the game. */
export function standingsAfter(rows: readonly Standing[], moves: readonly { from: PlayerId; to: PlayerId | null }[]): Standing[] {
  const losers = new Set(moves.map((m) => m.from));
  return rows
    .map((r) => ({ ...r, cities: r.cities + moves.filter((m) => m.to === r.player).length - moves.filter((m) => m.from === r.player).length }))
    .filter((r) => r.cities > 0 || !losers.has(r.player));
}

/** Where `team` stands among `rows`: each measure in percent of the average team's. */
export function positionOf(rows: readonly Standing[], team: TeamId): Position {
  const teams = new Set(rows.map((r) => r.team)).size;
  const percent = (key: 'power' | 'army' | 'cities') => {
    const sum = (of: readonly Standing[]) => of.reduce((n, r) => n + Math.max(0, r[key]), 0);
    const all = sum(rows);
    return all === 0 ? 100 : Math.floor((100 * teams * sum(rows.filter((r) => r.team === team))) / all);
  };
  const power = percent('power'), army = percent('army'), cities = percent('cities');
  const average = Math.floor((power + army + cities) / 3);
  const weight = Math.min(MOST, Math.max(LEAST, 100 + Math.max(0, average - 100) - 2 * Math.max(0, 100 - average)));
  return { power, army, cities, average, weight };
}

/** Why conquests count more or less for you: "You are well ahead of the empires you know, so this counts 1.40 times." Empty at 100%. */
export function weightReason(p: Position, what = 'this counts'): string {
  const w = p.weight;
  if (w === 100) return '';
  const place = w > 120 ? 'well ahead of' : w > 100 ? 'ahead of' : w >= 80 ? 'behind' : 'far behind';
  return `You are ${place} the empires you know, so ${what} ${w < 100 ? 'only ' : ''}${(w / 100).toFixed(2)} times.`;
}
/** The three comparisons behind it. */
export const positionParts = (p: Position): string => `Compared with the average of the empires you know: Power ${p.power}%, army ${p.army}%, cities ${p.cities}%.`;
