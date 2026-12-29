import { nameIfMet, unmetTeam } from './empires';
import { hexEq } from './hex';
import { missionText } from './missions/catalog';
import type { CityView, Hex, PlayerView, TeamStanding } from './types';
import { teamHold } from './vp';

export const lossToReset = ({ vp, target }: Pick<TeamStanding, 'vp' | 'target'>) => vp - target + 1;

interface Stake { name: string; vp: number; at?: Hex }

/** Only scored points can be lost. A public score does not imply a known location. */
export function holdSources(view: PlayerView, team: number) {
  if (unmetTeam(view, team)) return null;
  const stakes: Stake[] = [];
  let secured = 0;
  for (const p of view.players) {
    // team_vp includes earned points from eliminated teammates.
    if (p.team !== team) continue;
    for (const [source, vp] of p.vp_sources) {
      switch (source.kind) {
        case 'CapitalTaken': {
          const city = view.cities.find((c) => c.id === source.capital && c.owner === p.id);
          stakes.push({ name: city?.name ?? 'Captured capital', vp, at: city?.pos });
          break;
        }
        case 'Mission': {
          const mission = view.missions?.find((m) => m.player === p.id && m.chapter === source.chapter && m.route === source.route && m.status === 'scored');
          const text = missionText(p.faction, source.chapter, source.route);
          if (!mission || !text) return null;
          if (!text.held) { secured += vp; break; }
          const city = view.cities.find((c) => c.id === mission.city && c.owner === p.id);
          const name = mission.city_name ?? city?.name;
          stakes.push({ name: name ? `${text.name} · ${name}` : text.name, vp, at: city?.pos });
          break;
        }
      }
    }
  }
  return { secured, stakes };
}

/** Both countdowns must account for the full public score before promising a permanent hold. */
export function holdBreakdown(view: PlayerView, row: Pick<TeamStanding, 'team' | 'vp' | 'target'>) {
  const sources = holdSources(view, row.team);
  const exposed = sources?.stakes.reduce((n, s) => n + s.vp, 0) ?? 0;
  const known = sources && sources.secured + exposed === row.vp;
  return { sources, exposed, known, permanent: known && sources.secured >= row.target };
}

/** A conditional swing, before simultaneous scoring, based only on known city-bound points. */
export function captureHoldLine(view: PlayerView, city: CityView, compact = false): string | null {
  if (view.finished || view.continued_after_victory) return null;
  const standing = view.standings.find((s) => s.members.includes(city.owner));
  if (!standing || standing.team === view.team || !teamHold(standing)) return null;
  const loss = holdSources(view, standing.team)?.stakes.reduce((n, s) => n + (s.at && hexEq(s.at, city.pos) ? s.vp : 0), 0);
  if (!loss) return null;
  // The VP come before the name: "Rome · Rival 1 VP" ran the two together (#2696).
  // Two lines at most: a third cuts the hover card off at 1000x600 (e2e/strike-card-height.spec.ts).
  const effect = loss >= lossToReset(standing) ? 'Their countdown resets unless they score this turn.' : 'Their countdown continues.';
  if (compact) return `Capture costs them ${loss} VP (${standing.vp - loss} of ${standing.target}). ${effect}`;
  return `Capture takes ${loss} VP from ${nameIfMet(view, standing.team)}, leaving ${standing.vp - loss} of ${standing.target}. ${effect}`;
}
