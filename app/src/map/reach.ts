// Movement reach for the planning overlay. Orders are planned for the coming turn, when the unit
// has its full movement again, so reach starts from max_moves: the view's moves_left is what was
// left after last turn's resolution, and a unit that spent everything would otherwise show none.
import type { PlayerView, UnitView } from '../types';
import { atWar, borderSteps, canEnter, closedLandOwner, guardGivesWay, neutralBlocker, relationWith } from '../diplomacy';
import { distance, hexAt, hexEq, tileIndex } from '../hex';
import { isWaterTerrain, UNIT_STATS, unitTileMoveCost } from '../data';
import { peakAttackCost, hasUnbridgedRiver, ignoresRoughTerrain, standingBonus } from '../path';
import { neighborIndex } from './grid';

/** Tile indices the unit can enter this turn (its own tile excluded). */
/** `movesLeft`: start part-way through the turn (the end of a route being built) instead of at full moves; no start-of-turn road bonus then. */
export function reachTiles(view: PlayerView, u: Pick<UnitView, 'pos' | 'max_moves' | 'kind'> & { owner?: number; occupation_lock?: number | null }, movesLeft?: number, pending?: ReadonlyMap<number, string>): Set<number> {
  const W = view.width;
  const H = view.height;
  const start = tileIndex(u.pos, W, H);
  const out = new Set<number>();
  // A garrison held in a captured city cannot leave it until Peace.
  if (start < 0 || u.max_moves <= 0 || movesLeft === 0 || u.occupation_lock != null) return out;
  const leaving = !canEnter(view, u.kind, view.tiles[start].owner);
  const departing = (friend: UnitView) => {
    if (friend.owner !== view.me) return false;
    const order = pending?.get(friend.id);
    if (order) return order === 'move';
    if (friend.exit_path?.length && closedLandOwner(view, friend) != null) return true;
    return !friend.needs_orders && friend.goto && !hexEq(friend.goto, friend.pos)
      && canEnter(view, friend.kind, view.tiles[tileIndex(friend.pos, W, H)].owner);
  };
  const canStep = borderSteps(view, u.kind, u.pos);
  const ignoresRough = u.owner !== undefined && ignoresRoughTerrain(view, { kind: u.kind, owner: u.owner });
  const best = new Map<number, number>([[start, movesLeft ?? u.max_moves + standingBonus(view, u.pos, u.owner)]]);
  const q: number[] = [start];
  while (q.length) {
    const i = q.shift()!;
    const mv = best.get(i)!;
    if (mv <= 0) continue;
    for (let e = 0; e < 6; e++) {
      const nb = neighborIndex(i, e, W, H);
      if (nb < 0 || !canStep(hexAt(i, W), hexAt(nb, W))) continue;
      const t = view.tiles[nb];
      if (!t.explored || neutralBlocker(view, hexAt(nb, W))) continue;
      const at = hexAt(nb, W);
      const occupants = leaving ? (view.units ?? []).filter((o) => hexEq(o.pos, at) && !departing(o)) : [];
      if (leaving && (occupants.some((o) => atWar(view, o.owner))
        || (view.cities ?? []).some((c) => c.pos.q === at.q && c.pos.r === at.r && atWar(view, c.owner)))) continue;
      const baseCost = unitTileMoveCost(view, t.terrain, t.road, u.owner);
      if (baseCost === null) {
        const attack = peakAttackCost(view, u, hexAt(nb, W), hexAt(i, W));
        if (attack !== null && (mv === u.max_moves || mv >= attack)) out.add(nb);
        continue;
      }
      const terrainCost = ignoresRough && (t.terrain === 'Hills' || t.terrain === 'Forest') ? 1 : baseCost;
      const shore = isWaterTerrain(view.tiles[i].terrain) || isWaterTerrain(t.terrain);
      const river = shore ? 0 : (hasUnbridgedRiver(view, hexAt(i, W), hexAt(nb, W)) ? 1 : 0);
      const cost = (shore ? 1 : terrainCost) + river;
      // The core's rule: one step is always allowed at full moves; otherwise moves >= cost.
      if (!(mv === u.max_moves || mv >= cost)) continue;
      const left = Math.max(0, mv - cost);
      if ((best.get(nb) ?? -1) >= left) continue;
      const city = (view.cities ?? []).find((c) => c.pos.q === hexAt(nb, W).q && c.pos.r === hexAt(nb, W).r);
      const cityTeam = city && view.players.find((p) => p.id === city.owner)?.team;
      const foreignCity = city !== undefined && cityTeam !== view.team;
      if (foreignCity && !atWar(view, city.owner) && relationWith(view, cityTeam ?? -1)?.state !== 'Alliance') continue;
      best.set(nb, left);
      const mayStop = !foreignCity || canEnter(view, u.kind, t.owner, true);
      const alliedUnit = (view.units ?? []).some((other) => other.pos.q === hexAt(nb, W).q && other.pos.r === hexAt(nb, W).r
        && relationWith(view, view.players.find((p) => p.id === other.owner)?.team ?? -1)?.state === 'Alliance'
        && !(other.military && UNIT_STATS[u.kind].military && guardGivesWay(view, other.pos)));
      if (mayStop && !alliedUnit && !occupants.some((o) => o.military === UNIT_STATS[u.kind].military)) out.add(nb);
      q.push(nb);
    }
  }
  out.delete(start);
  // Beside your own side's city, an ally's guard that can't stand on this unit's tile won't change places with it (core `relief_blocker`).
  const here = view.tiles[start];
  for (const g of UNIT_STATS[u.kind].military ? view.units ?? [] : []) {
    if (g.military && distance(g.pos, u.pos) === 1 && relationWith(view, view.players.find((p) => p.id === g.owner)?.team ?? -1)?.state === 'Alliance'
      && guardGivesWay(view, g.pos) && !isWaterTerrain(here.terrain) && unitTileMoveCost(view, here.terrain, here.road, g.owner) === null) out.delete(tileIndex(g.pos, W, H));
  }
  return out;
}
